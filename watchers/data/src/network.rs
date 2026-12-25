//! Which network this PC is on, how many bytes its adapter has moved, and which processes hold connections. None of it needs admin rights.
use std::{collections::HashMap, net::{Ipv4Addr, Ipv6Addr}};
use windows::{
    Networking::Connectivity::{NetworkCostType, NetworkInformation},
    Win32::NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub name: String,
    /// Windows has it marked as metered.
    pub metered: bool,
    pub adapter: u128,
    /// Bytes since the adapter started.
    pub down: u64,
    pub up: u64,
}

/// The network that leads to the internet, or none.
pub fn link() -> Option<Link> {
    let p = NetworkInformation::GetInternetConnectionProfile().ok()?;
    let cost = p.GetConnectionCost().and_then(|c| c.NetworkCostType()).unwrap_or(NetworkCostType::Unknown);
    let id = p.NetworkAdapter().ok()?.NetworkAdapterId().ok()?;
    let mut luid = NET_LUID_LH::default();
    let mut row = MIB_IF_ROW2::default();
    // SAFETY: both calls write only to the valid structs passed.
    unsafe {
        ConvertInterfaceGuidToLuid(&id, &mut luid).ok().ok()?;
        row.InterfaceLuid = luid;
        GetIfEntry2(&mut row).ok().ok()?;
    }
    Some(Link {
        name: p.ProfileName().map(|n| n.to_string()).ok().filter(|n| !n.is_empty()).unwrap_or("Unnamed network".into()),
        metered: matches!(cost, NetworkCostType::Fixed | NetworkCostType::Variable),
        adapter: id.to_u128(), down: row.InOctets, up: row.OutOctets,
    })
}

/// Processes that hold a connection to another computer, with up to three of its addresses.
/// One that only has a UDP socket is listed without any: Windows doesn't say who it talks to.
pub fn connected() -> HashMap<u32, Vec<String>> {
    let mut out: HashMap<u32, Vec<String>> = HashMap::new();
    let mut add = |pid: u32, to: Option<String>| {
        let e = out.entry(pid).or_default();
        if let Some(to) = to.filter(|t| e.len() < 3 && !e.contains(t)) {
            e.push(to);
        }
    };
    const ESTABLISHED: u32 = 5;
    for r in rows::<MIB_TCPROW_OWNER_PID>(|b, n| unsafe { GetExtendedTcpTable(b, n, false, 2, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) }) {
        let ip = Ipv4Addr::from(r.dwRemoteAddr.to_ne_bytes());
        if r.dwState == ESTABLISHED && !ip.is_loopback() {
            add(r.dwOwningPid, Some(ip.to_string()));
        }
    }
    for r in rows::<MIB_TCP6ROW_OWNER_PID>(|b, n| unsafe { GetExtendedTcpTable(b, n, false, 23, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) }) {
        let ip = Ipv6Addr::from(r.ucRemoteAddr);
        if r.dwState == ESTABLISHED && !ip.is_loopback() {
            add(r.dwOwningPid, Some(ip.to_string()));
        }
    }
    for r in rows::<MIB_UDPROW_OWNER_PID>(|b, n| unsafe { GetExtendedUdpTable(b, n, false, 2, UDP_TABLE_OWNER_PID, 0) }) {
        if !Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes()).is_loopback() {
            add(r.dwOwningPid, None);
        }
    }
    for r in rows::<MIB_UDP6ROW_OWNER_PID>(|b, n| unsafe { GetExtendedUdpTable(b, n, false, 23, UDP_TABLE_OWNER_PID, 0) }) {
        if !Ipv6Addr::from(r.ucLocalAddr).is_loopback() {
            add(r.dwOwningPid, None);
        }
    }
    out
}

/// Reads one of Windows' tables: a count, then that many rows. Every row type used here is plain numbers, 4-byte aligned.
fn rows<T: Copy>(ask: impl Fn(Option<*mut core::ffi::c_void>, *mut u32) -> u32) -> Vec<T> {
    let mut buf: Vec<u32> = vec![0; 16 * 1024];
    for _ in 0..4 {
        let mut len = (buf.len() * 4) as u32;
        if ask(Some(buf.as_mut_ptr().cast()), &mut len) == 0 {
            let fits = (buf.len() * 4 - 4) / size_of::<T>();
            let n = (buf[0] as usize).min(fits);
            // SAFETY: `n` rows fit in the buffer after the count, and T is plain data.
            return (0..n).map(|i| unsafe { buf.as_ptr().add(1).cast::<T>().add(i).read_unaligned() }).collect();
        }
        buf = vec![0; len as usize / 4 + 4096];
    }
    vec![]
}
