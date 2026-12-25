//! Notices console windows as they appear, even ones gone in a blink, and which program opened them.
//!
//! Windows tells us about new windows. With the classic console, the window belongs to the program in it. With Windows
//! Terminal the window belongs to Terminal, but each program that opened a console by itself also starts a small helper
//! (conhost), and that helper's parent is the program.
use crate::Event;
use std::{cell::RefCell, collections::HashSet, sync::mpsc::{channel, Receiver, Sender}};
use whoomed_core::{now, stamp, Moment};
use whoomed_pc::processes::{processes, Process};
use windows::Win32::{Foundation::HWND, UI::{Accessibility::{SetWinEventHook, HWINEVENTHOOK}, WindowsAndMessaging::*}};

/// 100 ns steps. A helper older than this belongs to an earlier console.
const RECENT: u64 = 15_000_000;

struct State { send: Sender<Event>, seen: HashSet<(u32, u64)> }
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

pub fn watch() -> Receiver<Event> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        STATE.with(|s| *s.borrow_mut() = Some(State { send, seen: HashSet::new() }));
        // SAFETY: the hook calls back on this thread, which then only waits for messages.
        unsafe {
            SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW, None, Some(on_window), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        }
    });
    receive
}

unsafe extern "system" fn on_window(_: HWINEVENTHOOK, event: u32, w: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || event == EVENT_OBJECT_DESTROY { return }
    let mut name = [0u16; 32];
    let n = GetClassNameW(w, &mut name).max(0) as usize;
    let class = &name[..n];
    let is = |s: &str| s.encode_utf16().eq(class.iter().copied());
    let classic = event == EVENT_OBJECT_SHOW && is("ConsoleWindowClass");
    if !(classic || is("CASCADIA_HOSTING_WINDOW_CLASS") || is("PseudoConsoleWindow")) { return }
    let mut pid = 0;
    GetWindowThreadProcessId(w, Some(&mut pid));
    let Ok(all) = processes() else { return };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(s) = s.as_mut() else { return };
        let found = if classic { all.iter().filter(|p| p.pid == pid && !p.name.eq_ignore_ascii_case("conhost")).collect() } else { handed_over(&all) };
        for p in found {
            if s.seen.insert((p.pid, p.started)) { let _ = s.send.send(event_for(p, &all, now())); }
        }
        let alive: HashSet<_> = all.iter().map(|p| (p.pid, p.started)).collect();
        s.seen.retain(|k| alive.contains(k));
    });
}

/// Programs whose console Windows Terminal has just taken over.
pub fn handed_over(all: &[Process]) -> Vec<&Process> {
    let latest = all.iter().map(|p| p.started).max().unwrap_or(0);
    let terminal: Vec<&Process> = all.iter().filter(|p| p.name.eq_ignore_ascii_case("openconsole") && latest.saturating_sub(p.started) < RECENT).collect();
    all.iter().filter(|h| h.name.eq_ignore_ascii_case("conhost"))
        .filter(|h| terminal.iter().any(|t| t.started >= h.started && t.started - h.started < RECENT))
        .filter_map(|h| all.iter().find(|p| p.pid == h.parent && p.started <= h.started))
        .collect()
}

pub fn event_for(p: &Process, all: &[Process], t: Moment) -> Event {
    // A process number can be used again, so a parent must be older than its child.
    let parent = all.iter().find(|q| q.pid == p.parent && q.started <= p.started).map(|q| q.name.clone());
    Event { t: Moment::parse_from_rfc3339(&stamp(t)).unwrap_or(t), kind: "window".into(), app: p.name.clone(), parent, record: None }
}
