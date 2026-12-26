use serde_json::{json, Value};
use whoomed_core::{Moment, Watcher};
use whoomed_memory::{levels, replay, starting_level, steady, Memory};
use whoomed_pc::{processes, size};

fn sample(free: u64, reserved: u64) -> Value {
    json!({ "total": 15661, "free": free, "reserved": reserved, "reserve_limit": 37000, "apps": [
        { "name": "chrome", "n": 18, "ram": 2816, "reserved": 3000 }, { "name": "claude", "n": 21, "ram": 2511, "reserved": 3600 }, { "name": "dwm", "n": 1, "ram": 19, "reserved": 1900 }] })
}
fn set(under: u64) -> Value { json!({ "notify": true, "under_mb": under }) }

/// Free RAM on a real PC, 22 Dec 2026.
#[test]
fn replaying_22_december_counts_one_notice_per_dip() {
    let day: Vec<(Moment, u64)> = include_str!("2026-12-22-free.csv").lines().map(|l| {
        let (t, mb) = l.split_once(',').unwrap();
        (Moment::parse_from_rfc3339(&format!("{t}+08:00")).unwrap(), mb.parse().unwrap())
    }).collect();
    let got: Vec<usize> = [768, 1024, 1280, 1536, 2048].iter().map(|l| replay(day.iter().copied(), *l)).collect();
    // A simpler count gives 11 and 16: it misses dips that begin inside the 15-minute gap and outlast it.
    assert_eq!(got, [0, 4, 7, 12, 18]);
}

#[test]
fn low_ram_notice_names_the_two_biggest() {
    let n = Memory::new().unwrap().judge(&sample(969, 31000), &set(1024)).unwrap();
    assert_eq!(n.title, "RAM is low: 969 MB free");
    assert_eq!(n.body, "Chrome is using 2.8 GB and Claude 2.5 GB.");
}

#[test]
fn low_ram_notice_names_apps_that_can_be_closed() {
    let mut s = sample(969, 31000);
    s["open"] = json!([{ "name": "Claude", "exe": "claude", "n": 40, "ram": 2700 }, { "name": "Discord", "exe": "Discord", "n": 6, "ram": 300 }]);
    assert_eq!(Memory::new().unwrap().judge(&s, &set(1024)).unwrap().body, "Claude is using 2.6 GB and Discord 300 MB.");
}

#[test]
fn holding_is_only_steady_after_half_a_day() {
    let r = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let mut day = vec![r(&["SQL Server"]); 719];
    assert!(steady(&day).is_empty(), "too early");
    day.push(r(&["SQL Server", "New"]));
    assert_eq!(steady(&day), ["SQL Server"]);
    day.push(r(&[]));
    assert!(steady(&day).is_empty(), "it was closed");
    assert!(steady(&[]).is_empty());
}

#[test]
fn nearly_full_has_its_own_sentence_and_order() {
    let mut m = Memory::new().unwrap();
    let n = m.judge(&sample(3000, 33300), &set(1024)).unwrap();
    assert_eq!(n.title, "Memory is nearly full: 32.5 GB of 36.1 GB reserved");
    assert_eq!(n.body, "New apps may fail to open. Claude has reserved 3.5 GB and Chrome 2.9 GB.");
    assert!(m.judge(&sample(3000, 33299), &set(1024)).is_none(), "just under 90%");
    assert!(m.judge(&sample(1024, 100), &set(1024)).is_none(), "at the level is not under it");
}

#[test]
fn levels_follow_the_pc() {
    assert_eq!([7900, 15661, 32500, 65000].map(starting_level), [512, 1024, 2048, 2048]);
    assert_eq!(levels(15661), [512, 768, 1024, 1280, 1536, 2048]);
    assert_eq!((size(969), size(1024), size(1623)), ("969 MB".into(), "1.0 GB".into(), "1.6 GB".into()));
}

/// Reads this PC.
#[test]
fn a_real_reading_makes_sense() {
    let s = Memory::new().unwrap().sample(whoomed_core::now()).unwrap();
    let n = |k: &str| s[k].as_u64().unwrap();
    assert!(n("free") > 0 && n("free") < n("total"));
    assert!(n("reserved") > 0 && n("reserved") <= n("reserve_limit"));
    let apps = s["apps"].as_array().unwrap();
    assert!((5..=24).contains(&apps.len()), "{}", apps.len());
    assert!(apps.iter().all(|a| a["name"] != "Memory Compression"));
    assert!(n("open_total") + n("windows") < n("total") - n("free"), "the parts fit inside what is in use");
    assert!(Memory::new().unwrap().save(&s, whoomed_core::now())[0]["open"].as_array().unwrap().len() <= 12);
    let me = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().to_lowercase();
    assert!(processes::apps().unwrap().iter().any(|a| a.name.to_lowercase() == me), "finds this very process");
}
