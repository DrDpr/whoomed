//! The Windows calls behind a reading. Neither needs admin rights.
use crate::groups::{with_windows, Known};
use std::{collections::HashMap, ffi::c_void, mem};

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn K32GetPerformanceInfo(info: *mut PerformanceInformation, size: u32) -> i32;
    fn GetPhysicallyInstalledSystemMemory(kb: *mut u64) -> i32;
    fn GetTickCount64() -> u64;
}

/// PERFORMANCE_INFORMATION. Everything but the counts at the end is in pages.
#[repr(C)]
#[derive(Default)]
struct PerformanceInformation {
    cb: u32,
    commit_total: usize,
    commit_limit: usize,
    commit_peak: usize,
    physical_total: usize,
    physical_available: usize,
    system_cache: usize,
    kernel_total: usize,
    kernel_paged: usize,
    kernel_nonpaged: usize,
    page_size: usize,
    handles: u32,
    processes: u32,
    threads: u32,
}

pub struct Totals {
    pub total: u64,
    pub free: u64,
    pub reserved: u64,
    pub reserve_limit: u64,
    pub nonpaged: u64,
    /// The part of Windows' other pool that is in RAM now.
    pub paged: u64,
}

/// The RAM that was bought, in MB. Windows gets a little less.
pub fn installed() -> Option<u64> {
    let mut kb = 0;
    // SAFETY: writes one number.
    (unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0).then_some(kb / 1024)
}

pub fn minutes_up() -> u64 {
    // SAFETY: takes nothing and only reads a clock.
    (unsafe { GetTickCount64() }) / 60_000
}

/// ResidentPagedPoolPage in SYSTEM_PERFORMANCE_INFORMATION, which grows with new Windows versions but keeps its order.
fn paged_pages() -> usize {
    let mut buf = [0u64; 128];
    // SAFETY: the length passed is the buffer's own.
    let ok = unsafe { NtQuerySystemInformation(2, buf.as_mut_ptr().cast(), 1024, &mut 0) } == 0;
    if ok { buf[21] as u32 as usize } else { 0 }
}

const MB: u64 = 1024 * 1024;

pub fn totals() -> Result<Totals, String> {
    let mut p = PerformanceInformation::default();
    let size = mem::size_of::<PerformanceInformation>() as u32;
    p.cb = size;
    // SAFETY: `p` is a valid, writable struct of the size passed.
    if unsafe { K32GetPerformanceInfo(&mut p, size) } == 0 {
        return Err("GetPerformanceInfo failed".into());
    }
    let mb = |pages: usize| pages as u64 * p.page_size as u64 / MB;
    Ok(Totals { total: mb(p.physical_total), free: mb(p.physical_available), reserved: mb(p.commit_total), reserve_limit: mb(p.commit_limit), nonpaged: mb(p.kernel_nonpaged), paged: mb(paged_pages()) })
}

/// One process. Sizes in bytes; `started` is a Windows file time (100 ns steps).
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    /// The file name without .exe.
    pub name: String,
    pub started: u64,
    pub ram: u64,
    pub reserved: u64,
    /// Bytes read, and bytes moved by calls that are neither reads nor writes. Network traffic is in here, and so is disk reading.
    pub io: u64,
    /// 0 is where services run; people get the ones after it.
    pub session: u32,
}

/// All processes with one image name, added up. Sizes in MB.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    pub n: u32,
    pub ram: u64,
    pub reserved: u64,
}

const TOO_SMALL: u32 = 0xC000_0004;

// SYSTEM_PROCESS_INFORMATION, 64-bit.
const NEXT: usize = 0;
const PRIVATE_WORKING_SET: usize = 8;
const CREATED: usize = 32;
const NAME_LEN: usize = 56;
const NAME_PTR: usize = 64;
const PID: usize = 80;
const PARENT: usize = 88;
const SESSION: usize = 100;
const PRIVATE_BYTES: usize = 200;
const READ_BYTES: usize = 232;
const OTHER_BYTES: usize = 248;
const ENTRY: usize = 256;

pub fn apps() -> Result<Vec<App>, String> {
    let mut sums: HashMap<String, (String, u32, u64, u64)> = HashMap::new();
    for p in processes()? {
        let e = sums.entry(p.name.to_lowercase()).or_insert((p.name, 0, 0, 0));
        e.1 += 1;
        e.2 += p.ram;
        e.3 += p.reserved;
    }
    Ok(sums.into_values().map(|(name, n, ram, reserved)| App { name, n, ram: ram / MB, reserved: reserved / MB }).collect())
}

/// Every process, in one call of about 10 ms.
pub fn processes() -> Result<Vec<Process>, String> {
    let mut buf: Vec<u64> = vec![0; 128 * 1024];
    let mut done = false;
    for _ in 0..8 {
        let mut need = 0u32;
        // SAFETY: the length passed is the buffer's own.
        let status = unsafe { NtQuerySystemInformation(5, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) } as u32;
        if status == 0 {
            done = true;
            break;
        }
        if status != TOO_SMALL {
            return Err(format!("NtQuerySystemInformation failed: {status:x}"));
        }
        // Processes can start between the two calls, so ask for some more than needed.
        buf = vec![0; need as usize / 8 + 16 * 1024];
    }
    if !done {
        return Err("the process list kept growing".into());
    }
    let (base, end) = (buf.as_ptr() as usize, buf.len() * 8);
    let mut out = vec![];
    let mut at = 0;
    while at + ENTRY <= end {
        // SAFETY: `at + ENTRY` is inside the buffer, and every offset read is below ENTRY.
        let r64 = |o: usize| unsafe { ((base + at + o) as *const u64).read_unaligned() };
        let (len, ptr) = (r64(NAME_LEN) as u16 as usize, r64(NAME_PTR) as usize);
        let name = if ptr >= base && ptr + len <= base + end {
            // SAFETY: the name lies inside the same buffer, checked just above.
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr as *const u16, len / 2) })
        } else {
            String::new() // the idle process has no name
        };
        if !name.is_empty() {
            let short = if name.to_lowercase().ends_with(".exe") { name[..name.len() - 4].to_string() } else { name };
            out.push(Process {
                pid: r64(PID) as u32, parent: r64(PARENT) as u32, name: short, started: r64(CREATED),
                ram: r64(PRIVATE_WORKING_SET), reserved: r64(PRIVATE_BYTES), io: r64(READ_BYTES).wrapping_add(r64(OTHER_BYTES)), session: (r64(SESSION - 4) >> 32) as u32,
            });
        }
        let next = r64(NEXT) as u32 as usize;
        if next == 0 {
            break;
        }
        at += next;
    }
    Ok(out)
}

/// Is this process's file part of Windows? Asked by number, so it works for processes that can't be opened.
fn part_of_windows(pid: u32) -> bool {
    #[repr(C)]
    struct Ask { pid: usize, len: u16, room: u16, text: *mut u16 }
    let mut text = [0u16; 1024];
    let mut ask = Ask { pid: pid as usize, len: 0, room: 2048, text: text.as_mut_ptr() };
    // SAFETY: the struct is the one this class takes, and `room` is the size of `text` in bytes.
    if unsafe { NtQuerySystemInformation(88, (&mut ask as *mut Ask).cast(), mem::size_of::<Ask>() as u32, &mut 0) } != 0 { return true }
    let path = String::from_utf16_lossy(&text[..ask.len as usize / 2]).to_lowercase();
    // \Device\HarddiskVolume3\Windows\...
    let inside = path.splitn(4, '\\').nth(3).unwrap_or("");
    inside.is_empty() || inside.starts_with("windows\\") || inside.starts_with("programdata\\microsoft\\windows defender")
}

pub fn known() -> Result<Vec<Known>, String> {
    let windows = with_windows();
    Ok(processes()?.into_iter().map(|p| Known { windows: part_of_windows(p.pid), window: windows.contains(&p.pid), p }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this PC. Run with --nocapture to see it.
    #[test]
    fn the_parts_fit_inside_what_is_in_use() {
        let t = totals().unwrap();
        let at = std::time::Instant::now();
        crate::startup::names();
        let list = at.elapsed();
        known().unwrap();
        println!("startup list {list:?}, processes {:?}", at.elapsed() - list);
        let (g, used) = (crate::groups::group(&known().unwrap(), &crate::startup::names()), t.total - t.free);
        let open: u64 = g.open.iter().map(|o| o.ram).sum();
        println!("in use {used}, open {open}, background {}, nonpaged {}, paged {}, up {} min, installed {:?}", g.background, t.nonpaged, t.paged, minutes_up(), installed());
        for o in g.open.iter().take(14) { println!("  {o:?}") }
        for h in &g.held { println!("  {h:?}") }
        assert!(t.paged > 0 && open + g.background + t.nonpaged + t.paged < used);
        assert!(installed().is_some_and(|i| i >= t.total));
        let me = std::process::id();
        assert!(!known().unwrap().iter().find(|k| k.p.pid == me).unwrap().windows, "this test isn't part of Windows");
        assert!(known().unwrap().iter().any(|k| k.windows && k.p.name.eq_ignore_ascii_case("svchost") && k.p.session == 0));
    }
}
