//! Apps: crashes, freezes and console windows that keep popping up. It never sends a notice: it is there to be looked at.
pub mod consoles;
pub mod log;

use chrono::Duration;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{cmp::Reverse, collections::{BTreeMap, HashSet}, sync::mpsc::Receiver};
use whoomed_core::{Moment, Notice, Store, Summary, Watcher};
use whoomed_pc::friendly;

const KEEP_DAYS: u32 = 90;
/// Windows opened by one program count as spam from this many within `SPAM_WITHIN`.
const SPAM: usize = 3;
const SPAM_WITHIN: Duration = Duration::minutes(10);
/// Opening several terminals by hand isn't spam.
const BY_HAND: &[&str] = &["explorer", "windowsterminal"];

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Event {
    pub t: Moment,
    /// `crash`, `freeze` or `window`.
    pub kind: String,
    pub app: String,
    /// What opened the window, when it was still there to ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The entry's number in the Windows log, so it is only taken once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<u64>,
}

/// One row on the page: the same thing happening to the same app.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row { pub kind: String, pub name: String, pub opened: Option<String>, pub count: usize, pub times: Vec<Moment> }

/// Newest first. Console windows only make a row when they were spam.
pub fn rows(events: &[Event]) -> Vec<Row> {
    let mut by: BTreeMap<(String, String, String), Vec<&Event>> = BTreeMap::new();
    for e in events {
        if e.kind == "window" && e.parent.as_ref().is_some_and(|p| BY_HAND.contains(&p.to_lowercase().as_str())) { continue }
        let parent = if e.kind == "window" { e.parent.as_deref().unwrap_or("").to_lowercase() } else { String::new() };
        by.entry((e.kind.clone(), e.app.to_lowercase(), parent)).or_default().push(e);
    }
    let mut out: Vec<Row> = by.into_values().filter_map(|mut g| {
        g.sort_by_key(|e| Reverse(e.t));
        let first = g[0];
        let window = first.kind == "window";
        if window && !g.windows(SPAM).any(|w| w[0].t - w[SPAM - 1].t <= SPAM_WITHIN) { return None }
        let name = if window { first.parent.as_deref().map(friendly).unwrap_or_default() } else { friendly(&first.app) };
        Some(Row { kind: first.kind.clone(), name, opened: window.then(|| friendly(&first.app)), count: g.len(), times: g.iter().take(12).map(|e| e.t).collect() })
    }).collect();
    out.sort_by_key(|r| Reverse(r.times[0]));
    out
}

#[derive(Default)]
pub struct Apps {
    events: Vec<Event>,
    fresh: Vec<Event>,
    seen: HashSet<(u64, i64)>,
    looked: Option<Moment>,
    begins: Option<Moment>,
    windows: Option<Receiver<Event>>,
}

impl Apps {
    pub fn new() -> Self { Self::default() }
    pub fn add(&mut self, e: Event) {
        if e.record.is_some_and(|r| !self.seen.insert((r, e.t.timestamp()))) { return }
        self.events.push(e.clone());
        self.fresh.push(e);
    }
}

impl Watcher for Apps {
    fn id(&self) -> &'static str { "apps" }
    fn every(&self) -> std::time::Duration { std::time::Duration::from_secs(60) }
    fn keep_days(&self) -> u32 { KEEP_DAYS }
    fn defaults(&self) -> Value { json!({}) }

    fn start(&mut self, store: &Store, now: Moment) {
        self.events = store.read("apps", now, KEEP_DAYS);
        self.seen = self.events.iter().filter_map(|e| Some((e.record?, e.t.timestamp()))).collect();
        self.begins = self.events.iter().map(|e| e.t).chain(log::begins()).min();
        self.windows = Some(consoles::watch());
    }

    fn sample(&mut self, now: Moment) -> Result<Value, String> {
        let caught: Vec<Event> = self.windows.iter().flat_map(|w| w.try_iter()).collect();
        for e in caught { self.add(e); }
        let oldest = now - Duration::days(KEEP_DAYS as i64);
        self.events.retain(|e| e.t > oldest);
        // An open window asks every few seconds; the log is worth a look twice a minute.
        if self.looked.is_none_or(|t| !(0..30).contains(&(now - t).num_seconds())) {
            let found = log::since(self.looked.map_or(oldest, |t| t.min(now) - log::OVERLAP))?;
            self.looked = Some(now);
            for e in found { self.add(e); }
        }
        Ok(json!({ "events": self.events.len() }))
    }
    /// One line for each new event, with its own time.
    fn save(&mut self, _: &Value, _: Moment) -> Vec<Value> {
        std::mem::take(&mut self.fresh).into_iter().map(|e| { let t = whoomed_core::stamp(e.t); let mut v = json!(e); v["t"] = json!(t); v }).collect()
    }
    fn judge(&mut self, _: &Value, _: &Value) -> Option<Notice> { None }

    fn summary(&self, _: &Value, _: &Value) -> Summary {
        let n = self.events.iter().filter(|e| e.kind == "crash").count();
        Summary { id: "apps".into(), title: "Apps".into(), value: if n == 1 { "1 crash".into() } else { format!("{n} crashes") }, alert: false }
    }
    fn page(&self, _: &Value, _: &Value) -> Value {
        let n = |k: &str| self.events.iter().filter(|e| e.kind == k).count();
        let oldest = self.looked.map(|t| t - Duration::days(KEEP_DAYS as i64));
        json!({ "since": self.begins.max(oldest), "crashes": n("crash"), "freezes": n("freeze"), "rows": rows(&self.events) })
    }
    fn history(&self, _: &Store, _: Moment) -> Value { Value::Null }
}
