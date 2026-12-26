use chrono::Duration;
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use whoomed_apps::{consoles::{event_for, handed_over}, log, rows, Apps, Event};
use whoomed_core::{Moment, Store, Watcher};
use whoomed_pc::processes::Process;

fn at(s: &str) -> Moment { Moment::parse_from_rfc3339(s).unwrap() }
fn ev(kind: &str, app: &str, parent: Option<&str>, t: Moment) -> Event { Event { t, kind: kind.into(), app: app.into(), parent: parent.map(Into::into), record: None } }
fn proc(pid: u32, parent: u32, name: &str, started: u64) -> Process { Process { pid, parent, name: name.into(), started, ram: 0, reserved: 0, io: 0, session: 1 } }

#[test]
fn reads_crashes_and_freezes_from_the_log_text() {
    let xml = |id, app| format!("<Event><System><EventID>{id}</EventID><TimeCreated SystemTime='2026-12-23T06:25:55.4252616Z'/><EventRecordID>18091</EventRecordID></System><EventData><Data Name='AppName'>{app}</Data></EventData></Event>");
    let c = log::parse(&xml(1000, "mscorsvw.exe")).unwrap();
    assert_eq!((c.kind.as_str(), c.app.as_str(), c.record), ("crash", "mscorsvw", Some(18091)));
    assert_eq!(c.t, at("2026-12-23T06:25:55.4252616Z"));
    assert_eq!(log::parse(&xml(1002, "Tom &amp; Co.exe")).unwrap().app, "Tom & Co");
    assert!(log::parse("<Event></Event>").is_none());
}

#[test]
fn same_app_is_one_row_and_windows_need_a_pattern() {
    let t = at("2026-12-22T23:01:00+08:00");
    let mut all = vec![ev("crash", "HITMAN3", None, t), ev("crash", "hitman3", None, t + Duration::minutes(1)), ev("freeze", "explorer", None, t - Duration::days(3))];
    for s in [0, 20, 40] { all.push(ev("window", "powershell", Some("asus_framework"), t + Duration::minutes(5) + Duration::seconds(s))); }
    for m in [0, 30, 60] { all.push(ev("window", "cmd", Some("steam"), t + Duration::minutes(m))); } // now and then
    for s in [0, 1, 2] { all.push(ev("window", "cmd", Some("explorer"), t + Duration::seconds(s))); } // by hand
    let got: Vec<_> = rows(&all).into_iter().map(|r| (r.kind, r.name, r.opened, r.count)).collect();
    assert_eq!(got, [
        ("window".into(), "Armoury Crate".into(), Some("PowerShell".to_string()), 3),
        ("crash".into(), "hitman3".to_string().replace('h', "H"), None, 2),
        ("freeze".into(), "File Explorer".into(), None, 1),
    ]);
}

#[test]
fn finds_the_opener_behind_a_terminal_handover() {
    const S: u64 = 10_000_000;
    let all = [proc(1, 0, "asus_framework", 1), proc(2, 1, "powershell", 100 * S), proc(3, 2, "conhost", 100 * S + 5), proc(4, 9, "OpenConsole", 100 * S + 9),
        proc(5, 1, "node", 50 * S), proc(6, 5, "conhost", 50 * S)]; // an old hidden console of someone else's
    let got = handed_over(&all);
    assert_eq!(got.iter().map(|p| p.pid).collect::<Vec<_>>(), [2]);
    assert_eq!(event_for(got[0], &all, at("2026-12-22T23:01:00+08:00")).parent.as_deref(), Some("asus_framework"));
    let reused = [proc(1, 0, "someone_else", 200 * S), proc(2, 1, "powershell", 100 * S)];
    assert_eq!(event_for(&reused[1], &reused, at("2026-12-22T23:01:00+08:00")).parent, None);
}

/// Reads this PC's log twice, with a restart between.
#[test]
fn the_real_log_is_read_once() {
    let dir = std::env::temp_dir().join(format!("whoomed-apps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, now) = (Store::new(&dir), whoomed_core::now());
    let run = |later: i64| {
        let mut a = Apps::new();
        a.start(&s, now);
        let sample = a.sample(now + Duration::seconds(later)).unwrap();
        let new: Vec<Value> = a.save(&sample, now).into_iter().filter(|e| e["kind"] != "window").collect();
        for e in &new { s.append("apps", at(e["t"].as_str().unwrap()), e).unwrap(); }
        (new.len(), a.page(&json!({}), &json!({})))
    };
    let (n, page) = run(0);
    assert_eq!(page["crashes"].as_u64().unwrap() + page["freezes"].as_u64().unwrap(), n as u64);
    assert_eq!(run(5).0, 0, "nothing twice");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Opens ten real console windows, so it only runs when asked: cargo test -p whoomed-apps -- --ignored --nocapture
#[test]
#[ignore]
fn catches_ten_short_consoles_and_names_this_test() {
    let got = whoomed_apps::consoles::watch();
    std::thread::sleep(std::time::Duration::from_secs(1));
    for i in 0..10 {
        let args: &[&str] = if i % 2 == 0 { &["cmd", "/c", "ver"] } else { &["powershell", "-NoProfile", "-c", "exit"] };
        std::process::Command::new(args[0]).args(&args[1..]).creation_flags(0x10).stdin(std::process::Stdio::null()).spawn().unwrap().wait().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    std::process::Command::new("cmd").args(["/c", "ver"]).creation_flags(0x0800_0000).spawn().unwrap().wait().unwrap(); // hidden: must not count
    std::thread::sleep(std::time::Duration::from_secs(2));
    let me = log::short(&std::env::current_exe().unwrap().to_string_lossy());
    let all: Vec<Event> = got.try_iter().collect();
    for e in &all { println!("{} <- {:?}", e.app, e.parent); }
    let mine = all.iter().filter(|e| e.parent.as_deref() == Some(&me)).count();
    assert!((9..=10).contains(&mine), "caught {mine} of 10");
}
