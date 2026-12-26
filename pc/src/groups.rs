//! Which processes belong to an app you can close, and which are Windows and what runs behind it.
use crate::{friendly, processes::Process};
use std::collections::{HashMap, HashSet};

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(each: unsafe extern "system" fn(isize, isize) -> i32, to: isize) -> i32;
    fn IsWindowVisible(window: isize) -> i32;
    fn GetWindowTextLengthW(window: isize) -> i32;
    fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
    fn GetWindowLongW(window: isize, what: i32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(window: isize, what: u32, out: *mut u32, size: u32) -> i32;
}

/// Parts of Windows that have windows, or start apps, but aren't apps themselves.
const SHELL: &[&str] = &["explorer", "sihost", "svchost", "searchhost", "startmenuexperiencehost", "shellexperiencehost", "textinputhost", "applicationframehost", "lockapp", "dwm", "winlogon", "userinit", "taskhostw", "runtimebroker"];
/// Reserving this much while using under a tenth of it is holding, not using. In MB.
const HELD_FROM: u64 = 500;
/// Started this soon after the PC or the sign-in counts as starting with Windows. In file time, 5 minutes.
const SOON: u64 = 5 * 60 * 10_000_000;
const MB: u64 = 1024 * 1024;

/// A process and what is known about it besides its size.
#[derive(Clone, Debug)]
pub struct Known {
    pub p: Process,
    /// Its file is part of Windows.
    pub windows: bool,
    /// It has a visible window with a title.
    pub window: bool,
}

/// Sizes in MB. `exe` is the process to take the icon from.
#[derive(Clone, Debug, PartialEq)]
pub struct Open { pub name: String, pub exe: String, pub n: u32, pub ram: u64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How { Service, Startup, Itself }

/// An app that starts with Windows, has no window, and reserves far more than it uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Held { pub name: String, pub exe: String, pub ram: u64, pub reserved: u64, pub how: How }

#[derive(Debug, Default)]
pub struct Groups {
    /// Biggest first.
    pub open: Vec<Open>,
    /// What every other process uses, without the memory Windows has compressed for all of them.
    pub background: u64,
    pub held: Vec<Held>,
}

const EX_STYLE: i32 = -20;
const TOOL: i32 = 0x80;
const CLOAKED: u32 = 14;
const BY_THE_APP: u32 = 1;

/// Who has a window a person would call one. Not tool windows, such as a tray icon's, nor ones the app keeps hidden.
/// A window on another virtual desktop still counts.
pub fn with_windows() -> HashSet<u32> {
    unsafe extern "system" fn each(window: isize, to: isize) -> i32 {
        let mut pid = 0u32;
        // SAFETY: `to` is the set passed below, alive for the whole call; the rest only read the window.
        unsafe {
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(window, CLOAKED, &mut cloaked, 4);
            if IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 && GetWindowLongW(window, EX_STYLE) & TOOL == 0 && cloaked != BY_THE_APP {
                GetWindowThreadProcessId(window, &mut pid);
                (*(to as *mut HashSet<u32>)).insert(pid);
            }
        }
        1
    }
    let mut found = HashSet::new();
    // SAFETY: EnumWindows calls back only before it returns.
    unsafe { EnumWindows(each, &mut found as *mut HashSet<u32> as isize) };
    found
}

/// `starts` holds the names of programs Windows starts by itself, in small letters.
pub fn group(all: &[Known], starts: &HashSet<String>) -> Groups {
    let low = |k: &Known| k.p.name.to_lowercase();
    let by_pid: HashMap<u32, &Known> = all.iter().map(|k| (k.p.pid, k)).collect();
    // A number can be reused, so a parent has to be older than its child.
    let parent = |k: &Known| by_pid.get(&k.p.parent).copied().filter(|q| q.p.started <= k.p.started && q.p.pid != k.p.pid && q.p.session == k.p.session);
    let shell = |k: &Known| SHELL.contains(&low(k).as_str());
    let yours = |k: &Known| k.p.session != 0 && !shell(k) && (!k.windows || k.window);
    let windowed: HashSet<String> = all.iter().filter(|k| k.window && yours(k)).map(low).collect();

    // An app with a window is its own app. Anything else belongs to whichever app started it.
    let owner = |k: &Known| -> Option<String> {
        if k.p.session == 0 || shell(k) { return None }
        let (mut at, mut top) = (k, None);
        for _ in 0..32 {
            if windowed.contains(&low(at)) { return Some(at.p.name.clone()) }
            if yours(at) { top = Some(at) }
            match parent(at) {
                Some(up) if !shell(up) => at = up,
                // Windows Search and others draw with Edge WebView. That is theirs, not an app of yours.
                Some(up) if low(up) != "explorer" && low(at) == "msedgewebview2" => return None,
                _ => break,
            }
        }
        top.map(|t| t.p.name.clone())
    };

    let mut open: HashMap<String, (Open, u64, u64)> = HashMap::new();
    let mut background = 0;
    for k in all {
        match owner(k) {
            Some(exe) => {
                let e = open.entry(friendly(&exe)).or_insert_with_key(|name| (Open { name: name.clone(), exe: exe.clone(), n: 0, ram: 0 }, 0, 0));
                e.0.n += 1;
                e.1 += k.p.ram;
                if k.p.ram > e.2 && friendly(&k.p.name) == e.0.name { (e.0.exe, e.2) = (k.p.name.clone(), k.p.ram); }
            }
            None if low(k) != "memory compression" => background += k.p.ram,
            None => {}
        }
    }
    let mut open: Vec<Open> = open.into_values().map(|(o, ram, _)| Open { ram: ram / MB, ..o }).collect();
    open.sort_by(|a, b| b.ram.cmp(&a.ram).then_with(|| a.name.cmp(&b.name)));

    let first = |session0: bool| all.iter().filter(|k| k.p.started > 0 && if session0 { k.p.session == 0 } else { low(k) == "explorer" }).map(|k| k.p.started).min().unwrap_or(u64::MAX - SOON);
    let (boot, sign_in) = (first(true), first(false));
    struct Sum { exe: String, most: u64, ram: u64, reserved: u64, with_windows: bool, service: bool, listed: bool, window: bool }
    let mut held: HashMap<String, Sum> = HashMap::new();
    for k in all.iter().filter(|k| !k.windows) {
        let mut top = k;
        while let Some(up) = parent(top).filter(|u| !u.windows) { top = up }
        let e = held.entry(friendly(&top.p.name)).or_insert(Sum { exe: String::new(), most: 0, ram: 0, reserved: 0, with_windows: false, service: false, listed: false, window: false });
        let listed = starts.contains(&low(k));
        e.ram += k.p.ram;
        e.reserved += k.p.reserved;
        e.window |= windowed.contains(&low(k));
        e.service |= k.p.session == 0;
        e.listed |= listed;
        e.with_windows |= listed || k.p.started <= SOON + if k.p.session == 0 { boot } else { sign_in };
        if k.p.reserved >= e.most { (e.exe, e.most) = (k.p.name.clone(), k.p.reserved); }
    }
    let mut held: Vec<Held> = held.into_iter()
        .filter(|(_, s)| s.with_windows && !s.window && s.reserved >= HELD_FROM * MB && s.ram * 10 <= s.reserved)
        .map(|(name, s)| Held { name, exe: s.exe, ram: s.ram / MB, reserved: s.reserved / MB, how: if s.service { How::Service } else if s.listed { How::Startup } else { How::Itself } })
        .collect();
    held.sort_by(|a, b| b.reserved.cmp(&a.reserved).then_with(|| a.name.cmp(&b.name)));
    Groups { open, background: background / MB, held }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(pid: u32, parent: u32, name: &str, ram: u64, reserved: u64) -> Known {
        Known { p: Process { pid, parent, name: name.into(), started: pid as u64, ram: ram * MB, reserved: reserved * MB, io: 0, session: 1 }, windows: false, window: false }
    }
    fn win(mut x: Known) -> Known { x.windows = true; x }
    fn seen(mut x: Known) -> Known { x.window = true; x }
    fn service(mut x: Known) -> Known { x.p.session = 0; x }
    fn late(mut x: Known) -> Known { x.p.started += SOON * 10; x }
    fn names(g: &Groups) -> Vec<(&str, u32, u64)> { g.open.iter().map(|o| (o.name.as_str(), o.n, o.ram)).collect() }

    #[test]
    fn helpers_count_for_the_app_that_started_them() {
        let g = group(&[
            win(service(k(1, 0, "services", 10, 0))), win(k(5, 1, "explorer", 40, 0)),
            seen(k(10, 5, "Claude", 900, 0)), k(11, 10, "Claude", 100, 0), win(k(12, 11, "powershell", 50, 0)), k(13, 12, "node", 30, 0),
            // Opened from a link in Claude, but it has its own window.
            seen(k(20, 10, "chrome", 300, 0)), k(21, 20, "chrome", 55, 0),
        ], &HashSet::new());
        assert_eq!(names(&g), [("Claude", 4, 1080), ("Chrome", 2, 355)]);
        assert_eq!((g.open[1].exe.as_str(), g.background), ("chrome", 50));
    }

    #[test]
    fn windows_and_services_are_never_offered_for_closing() {
        let g = group(&[
            win(service(k(1, 0, "services", 10, 0))), service(k(2, 1, "sqlservr", 17, 0)), service(k(3, 0, "Memory Compression", 1100, 0)),
            win(seen(k(6, 5, "SearchHost", 20, 0))), k(7, 6, "msedgewebview2", 80, 0), win(k(8, 1, "RuntimeBroker", 5, 0)),
            win(seen(k(9, 5, "notepad", 12, 0))), k(30, 99, "Discord", 200, 0),
        ], &HashSet::new());
        assert_eq!(names(&g), [("Discord", 1, 200), ("Notepad", 1, 12)], "in the tray still counts");
        assert_eq!(g.background, 132);
    }

    #[test]
    fn a_reused_number_is_not_a_parent() {
        let g = group(&[seen(late(k(10, 5, "Game", 900, 0))), k(40, 10, "Tool", 70, 0)], &HashSet::new());
        assert_eq!(names(&g), [("Game", 1, 900), ("Tool", 1, 70)]);
    }

    #[test]
    fn held_is_only_what_starts_with_windows_and_barely_uses_it() {
        let all = [
            win(service(k(1, 0, "services", 10, 0))), win(k(5, 1, "explorer", 40, 900)),
            service(k(2, 1, "sqlservr", 17, 580)), late(k(50, 5, "Unity Hub", 7, 600)), k(51, 5, "PowerToys", 8, 400), k(52, 51, "PowerToys.Run", 10, 600),
            late(k(53, 5, "Steam", 20, 700)), seen(k(54, 5, "chrome", 100, 3000)), k(55, 5, "busy", 200, 700), k(56, 5, "small", 1, 300),
        ];
        let got: Vec<_> = group(&all, &HashSet::from(["steam".to_string()])).held.into_iter().map(|h| (h.name, h.reserved, h.ram, h.how)).collect();
        assert_eq!(got, [("PowerToys".into(), 1000, 18, How::Itself), ("Steam".into(), 700, 20, How::Startup), ("SQL Server".into(), 580, 17, How::Service)]);
    }
}
