use chrono::Duration;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::{atomic::{AtomicI64, Ordering}, Arc}};
use whoomed_core::*;

/// A folder of its own per test, removed at the end.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("whoomed-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}
impl Drop for Dir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

struct Fake(Arc<AtomicI64>);
impl Watcher for Fake {
    fn id(&self) -> &'static str { "fake" }
    fn every(&self) -> std::time::Duration { std::time::Duration::from_secs(60) }
    fn keep_days(&self) -> u32 { 14 }
    fn defaults(&self) -> Value { json!({ "notify": true, "under": 10 }) }
    fn sample(&mut self, _: Moment) -> Result<Value, String> {
        match self.0.load(Ordering::SeqCst) { -1 => Err("no reading".into()), n => Ok(json!({ "n": n })) }
    }
    fn judge(&mut self, s: &Value, set: &Value) -> Option<Notice> {
        (s["n"].as_i64() < set["under"].as_i64()).then(|| Notice { watcher: "fake".into(), kind: "low".into(), title: "Low".into(), body: String::new() })
    }
    fn summary(&self, s: &Value, _: &Value) -> Summary { Summary { id: "fake".into(), title: "Fake".into(), value: s["n"].to_string(), alert: false } }
    fn page(&self, s: &Value, set: &Value) -> Value { json!({ "n": s["n"], "under": set["under"] }) }
    fn history(&self, store: &Store, now: Moment) -> Value { json!(store.read::<Value>("fake", now, 14).len()) }
}
fn at(s: &str) -> Moment { Moment::parse_from_rfc3339(s).unwrap() }
fn setup(d: &Dir, n: i64) -> (Engine, Arc<AtomicI64>) {
    let v = Arc::new(AtomicI64::new(n));
    (Engine::new(&d.0, vec![Box::new(Fake(v.clone()))]), v)
}

#[test]
fn loop_samples_saves_judges_and_notifies() {
    let d = Dir::new("loop"); let (mut e, n) = setup(&d, 50); let t = at("2026-12-24T10:00:00+08:00");
    assert!(e.tick(t).is_empty());
    n.store(5, Ordering::SeqCst);
    assert!(e.tick(t + Duration::seconds(30)).is_empty(), "not due yet");
    assert_eq!(e.tick(t + Duration::seconds(60)).len(), 1);
    assert_eq!(e.history("fake", t).unwrap(), json!(2));
    assert_eq!(e.summaries()[0].value, "5");
    n.store(-1, Ordering::SeqCst);
    assert!(e.tick(t + Duration::minutes(30)).is_empty(), "a failed reading is skipped, not fatal");
}

#[test]
fn notices_keep_their_distance_even_after_a_restart() {
    let d = Dir::new("gap"); let t = at("2026-12-24T10:00:00+08:00");
    let (mut e, n) = setup(&d, 5);
    // Up and down every minute: only the gap holds it back.
    let mut sent = vec![];
    for m in 0..60 {
        n.store(if m % 2 == 0 { 5 } else { 50 }, Ordering::SeqCst);
        if !e.tick(t + Duration::minutes(m)).is_empty() { sent.push(m) }
    }
    assert_eq!(sent, [0, 16, 32, 48]);
    let (mut e, _) = setup(&d, 5);
    assert!(e.tick(t + Duration::minutes(62)).is_empty());
    assert_eq!(e.tick(t + Duration::minutes(63)).len(), 1);
}

#[test]
fn one_long_dip_is_told_once() {
    let d = Dir::new("dip"); let t = at("2026-12-24T10:00:00+08:00");
    let (mut e, n) = setup(&d, 5);
    let sent: usize = (0..120).map(|m| e.tick(t + Duration::minutes(m)).len()).sum();
    assert_eq!(sent, 1);
    n.store(50, Ordering::SeqCst); e.tick(t + Duration::minutes(120));
    n.store(5, Ordering::SeqCst);
    assert_eq!(e.tick(t + Duration::minutes(121)).len(), 1);
}

#[test]
fn quiet_hour_holds_and_survives_a_restart() {
    let d = Dir::new("quiet"); let t = at("2026-12-24T10:00:00+08:00");
    let (mut e, _) = setup(&d, 5);
    e.set_quiet(t, 60);
    let (mut e, _) = setup(&d, 5);
    assert!(e.tick(t + Duration::minutes(59)).is_empty());
    assert_eq!(e.tick(t + Duration::minutes(60)).len(), 1);
}

#[test]
fn switch_off_means_no_notice_but_still_a_reading() {
    let d = Dir::new("off"); let t = at("2026-12-24T10:00:00+08:00");
    let (mut e, _) = setup(&d, 5);
    e.set("fake", "notify", json!(false)).unwrap();
    assert!(e.tick(t).is_empty());
    assert_eq!(e.history("fake", t).unwrap(), json!(1));
}

#[test]
fn clock_moved_back_does_not_stop_the_loop() {
    let d = Dir::new("clock"); let t = at("2026-12-24T10:00:00+08:00");
    let (mut e, _) = setup(&d, 50);
    e.tick(t); e.tick(t - Duration::hours(3));
    assert_eq!(e.history("fake", t).unwrap(), json!(2));
}

#[test]
fn torn_last_line_is_skipped_and_the_next_one_kept() {
    let d = Dir::new("torn"); let s = Store::new(&d.0); let t = at("2026-12-24T10:00:00+08:00");
    s.append("x", t, &json!({ "n": 1 })).unwrap();
    let f = d.0.join("x/2026-12-24.jsonl");
    fs::write(&f, fs::read_to_string(&f).unwrap() + "{\"n\":2,\"half").unwrap();
    s.append("x", t, &json!({ "n": 3 })).unwrap();
    let got: Vec<i64> = s.read::<Value>("x", t, 1).iter().map(|v| v["n"].as_i64().unwrap()).collect();
    assert_eq!(got, [1, 3]);
}

#[test]
fn prune_keeps_day_14_drops_day_15_and_ignores_other_files() {
    let d = Dir::new("prune"); let s = Store::new(&d.0); let t = at("2026-12-24T10:00:00+08:00");
    for back in [0, 14, 15] { s.append("x", t - Duration::days(back), &json!({})).unwrap(); }
    fs::write(d.0.join("x/notes.jsonl"), "mine").unwrap();
    s.prune("x", t, 14);
    let mut left: Vec<_> = fs::read_dir(d.0.join("x")).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, ["2026-12-10.jsonl", "2026-12-24.jsonl", "notes.jsonl"]);
}

#[test]
fn settings_default_save_and_refuse() {
    let d = Dir::new("settings"); let p = d.0.join("settings.json"); let def = json!({ "notify": true, "under": 10 });
    let mut s = Settings::load(&p);
    assert_eq!(s.of("fake", &def), def);
    s.set("fake", &def, "under", json!(20)).unwrap();
    assert!(s.set("fake", &def, "under", json!("lots")).is_err());
    assert!(s.set("fake", &def, "unknown", json!(1)).is_err());
    assert_eq!(Settings::load(&p).of("fake", &def), json!({ "notify": true, "under": 20 }));
}

#[test]
fn broken_settings_are_set_aside() {
    let d = Dir::new("broken"); let p = d.0.join("settings.json"); let def = json!({ "under": 10 });
    fs::write(&p, "{\"fake\": {\"under\": 30").unwrap();
    let mut s = Settings::load(&p);
    assert_eq!(s.of("fake", &def), def);
    s.set("fake", &def, "under", json!(20)).unwrap();
    assert_eq!(fs::read_to_string(d.0.join("settings.broken.json")).unwrap(), "{\"fake\": {\"under\": 30");
}
