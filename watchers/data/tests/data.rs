use chrono::Duration;
use serde_json::{json, Value};
use std::collections::HashMap;
use whoomed_core::{Engine, Moment, Store, Watcher};
use whoomed_data::{network::{self, Link}, saved, Data};
use whoomed_pc::processes::Process;

const MB: u64 = 1024 * 1024;
fn at(s: &str) -> Moment { Moment::parse_from_rfc3339(s).unwrap() }
fn on(name: &str, down: u64) -> Option<Link> { Some(Link { name: name.into(), metered: false, adapter: 1, down, up: 0 }) }
fn set(step: u64, networks: Value) -> Value { json!({ "notify": true, "step_mb": step, "networks": networks }) }
fn proc(pid: u32, name: &str, io: u64) -> Process { Process { pid, parent: 0, name: name.into(), started: 1, ram: 0, reserved: 0, io, session: 1 } }

#[test]
fn counts_only_what_moved_and_never_a_jump() {
    let (mut d, t) = (Data::new(), at("2026-12-24T10:00:00+08:00"));
    d.count(t, on("wifi", 5000 * MB)); // what the adapter moved before Whoomed started
    d.count(t, on("wifi", 5010 * MB));
    d.count(t, on("home", 5300 * MB)); // changed network: the gap belongs to neither
    d.count(t, on("home", 5301 * MB));
    d.count(t, on("home", 2 * MB)); // the adapter restarted
    d.count(t, on("home", 4 * MB));
    d.count(t, None);
    d.count(t, on("home", 900 * MB));
    let p = d.page(&json!({}), &set(250, json!({})));
    assert_eq!(p["today"], json!([{ "name": "wifi", "down": 10 * MB, "up": 0 }, { "name": "home", "down": 3 * MB, "up": 0 }]));
}

#[test]
fn saves_a_line_a_minute_and_loses_nothing_to_an_open_window() {
    let (mut d, t) = (Data::new(), at("2026-12-24T10:00:00+08:00"));
    let mut lines = vec![];
    for s in (0..=120).step_by(3) {
        let now = t + Duration::seconds(s);
        d.count(now, on("wifi", s as u64 * 1000));
        if s % 12 == 0 { lines.extend(d.save(&json!({}), now)); } // the rest are the window looking
    }
    assert_eq!(lines.iter().map(|l| l["down"].as_u64().unwrap()).collect::<Vec<_>>(), [60_000, 60_000]);
}

#[test]
fn tells_at_each_step_on_a_limited_network_only() {
    let (mut d, t) = (Data::new(), at("2026-12-24T10:00:00+08:00"));
    let limited = set(250, json!({ "wifi": true }));
    d.count(t, on("wifi", 0)); d.count(t, on("wifi", 200 * MB));
    assert!(d.judge(&json!({}), &limited).is_none(), "where it starts is not news");
    d.count(t, on("wifi", 260 * MB));
    assert!(d.judge(&json!({}), &set(250, json!({}))).is_none(), "not limited");
    let n = d.judge(&json!({}), &limited).unwrap();
    assert_eq!((n.title.as_str(), n.kind.as_str()), ("260 MB used today on wifi", "250x1"));
    assert!(d.judge(&json!({}), &set(100, json!({ "wifi": true }))).is_none(), "moving the slider is not a reason to speak");
    d.count(t, on("wifi", 310 * MB));
    assert_eq!(d.judge(&json!({}), &set(100, json!({ "wifi": true }))).unwrap().kind, "100x3");
    d.count(t + Duration::days(1), on("wifi", 320 * MB));
    assert!(d.judge(&json!({}), &set(100, json!({ "wifi": true }))).is_none(), "a new day starts at nothing");
    d.count(t + Duration::days(1), on("wifi", 430 * MB));
    assert_eq!(d.judge(&json!({}), &set(100, json!({ "wifi": true }))).unwrap().kind, "100x1");
}

#[test]
fn a_burst_names_the_busiest_connected_apps() {
    let (mut d, t) = (Data::new(), at("2026-12-24T10:00:00+08:00"));
    let to = || HashMap::from([(1, vec!["9.9.9.9".to_string()]), (2, vec![]), (4, vec!["8.8.8.8".into()])]);
    d.count(t, on("wifi", 0));
    d.pulse(t, || vec![proc(1, "chrome", 0), proc(2, "svchost", 50 * MB), proc(3, "defrag", 0)], to);
    d.count(t + Duration::seconds(10), on("wifi", 10 * MB));
    let after = || vec![proc(1, "chrome", 9 * MB), proc(2, "svchost", 51 * MB), proc(3, "defrag", 900 * MB), proc(4, "chrome", 5 * MB)];
    d.pulse(t + Duration::seconds(5), || panic!("too soon"), to);
    d.pulse(t + Duration::seconds(10), after, to);
    d.save(&json!({}), t);
    let line = &d.save(&json!({}), t + Duration::seconds(60))[0];
    assert_eq!(line["burst"], 1024);
    let names: Vec<_> = line["apps"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["chrome", "svchost"], "defrag was busy with the disk, and has no connection");
    assert_eq!(line["apps"][0]["to"], json!(["9.9.9.9", "8.8.8.8"]));
}

#[test]
fn today_and_ranges_come_back_from_the_files() {
    let dir = std::env::temp_dir().join(format!("whoomed-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, now) = (Store::new(&dir), whoomed_core::now());
    let week = now - Duration::days(3);
    s.append("data", week, &json!({ "t": week, "net": "wifi", "down": 7, "up": 1 })).unwrap();
    s.append("data", week, &json!({ "t": week, "net": "wifi", "burst": 400, "apps": [{ "name": "msedge", "kbps": 5, "to": [] }] })).unwrap();
    s.append("data", now, &json!({ "t": now, "net": "wifi", "down": 100, "up": 20 })).unwrap();
    s.append("data", now, &json!({ "t": now, "net": null, "down": 0, "up": 0 })).unwrap();
    let mut d = Data::new();
    d.start(&s, now);
    assert_eq!(d.page(&json!({}), &set(250, json!({})))["today"][0]["down"], 100);
    let h = d.history(&s, now);
    assert_eq!(h["ranges"][0]["nets"], json!([{ "name": "wifi", "down": 100, "up": 20 }]));
    assert_eq!(h["ranges"][1]["nets"][0]["down"], 107);
    assert_eq!((&h["ranges"][1]["bursts"], &h["ranges"][1]["apps"]), (&json!(1), &json!([{ "name": "Edge", "exe": "msedge", "n": 1 }])));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_day_starts_at_local_midnight() {
    assert_eq!(saved::start_of(at("2026-12-24T10:00:00+08:00"), 7), at("2026-12-18T00:00:00+08:00"));
}

/// Reads this PC. Passes offline too.
#[test]
fn a_real_reading_makes_sense() {
    if let Some(l) = network::link() {
        assert!(!l.name.is_empty() && l.down > 0, "{l:?}");
        assert!(!network::connected().is_empty());
    }
    let dir = std::env::temp_dir().join(format!("whoomed-data-real-{}", std::process::id()));
    assert!(Engine::new(&dir, vec![Box::new(Data::new())]).tick(whoomed_core::now()).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
