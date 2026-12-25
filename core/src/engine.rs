//! Runs the watchers. It is told the time, so tests can run a whole day in a moment.
use crate::{stamp, store, Moment, Notice, Settings, Store, Summary, Watcher, NOTICE_GAP_MIN};
use chrono::{Duration, NaiveDate};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

struct Slot {
    watcher: Box<dyn Watcher>,
    due: Option<Moment>,
    latest: Option<Value>,
    last_notice: Option<Moment>,
    /// The kind already told and not cleared since.
    told: Option<String>,
}

pub struct Engine {
    store: Store,
    settings: Settings,
    slots: Vec<Slot>,
    quiet_until: Option<Moment>,
    pruned: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct Past {
    t: Moment,
    watcher: Option<String>,
    quiet_until: Option<Moment>,
}

impl Engine {
    pub fn new(root: impl Into<PathBuf>, watchers: Vec<Box<dyn Watcher>>) -> Self {
        let store = Store::new(root);
        let settings = Settings::load(store.root().join("settings.json"));
        let past: Vec<Past> = store::read_lines(&store.root().join("notices.jsonl"));
        let slots = watchers
            .into_iter()
            .map(|mut w| {
                w.start(&store, crate::now());
                let last_notice = past.iter().filter(|p| p.watcher.as_deref() == Some(w.id())).map(|p| p.t).max();
                Slot { watcher: w, due: None, latest: None, last_notice, told: None }
            })
            .collect();
        let quiet_until = past.iter().rev().find_map(|p| p.quiet_until);
        Self { store, settings, slots, quiet_until, pruned: None }
    }

    /// Takes every reading that is due and returns the notices to show.
    pub fn tick(&mut self, now: Moment) -> Vec<Notice> {
        if self.pruned != Some(now.date_naive()) {
            self.pruned = Some(now.date_naive());
            for s in &self.slots {
                self.store.prune(s.watcher.id(), now, s.watcher.keep_days());
            }
            self.trim_notices(now);
        }
        let quiet = self.quiet(now).is_some();
        let mut out = vec![];
        for s in &mut self.slots {
            let every = Duration::from_std(s.watcher.every()).unwrap_or(Duration::minutes(1));
            // The second test covers a clock that was moved back.
            if s.due.is_some_and(|d| now < d && d - now <= every) {
                continue;
            }
            s.due = Some(now + every);
            let Ok(sample) = read(s, now) else { continue };
            for mut line in s.watcher.save(&sample, now) {
                if line["t"].is_null() {
                    line["t"] = json!(stamp(now));
                }
                // An event found late belongs to the day it happened.
                let at = line["t"].as_str().and_then(|t| Moment::parse_from_rfc3339(t).ok()).unwrap_or(now);
                if let Err(e) = self.store.append(s.watcher.id(), at, &line) {
                    eprintln!("could not save a {} reading: {e}", s.watcher.id());
                }
            }
            let set = self.settings.of(s.watcher.id(), &s.watcher.defaults());
            let gap = s.last_notice.is_some_and(|t| t <= now && now - t < Duration::minutes(NOTICE_GAP_MIN));
            let found = s.watcher.judge(&sample, &set);
            // Once per dip: it has to clear before the same thing is said again.
            // A dip that starts in the gap or a quiet hour is still told afterwards, if it lasts.
            if found.is_none() {
                s.told = None;
            }
            if quiet || gap || set["notify"] == json!(false) {
                continue;
            }
            if let Some(n) = found.filter(|n| s.told.as_ref() != Some(&n.kind)) {
                s.told = Some(n.kind.clone());
                s.last_notice = Some(now);
                let line = json!({ "t": stamp(now), "watcher": n.watcher, "title": n.title });
                let _ = store::append_line(&self.store.root().join("notices.jsonl"), &line);
                out.push(n);
            }
        }
        out
    }

    pub fn quiet(&self, now: Moment) -> Option<Moment> {
        self.quiet_until.filter(|t| *t > now)
    }
    pub fn set_quiet(&mut self, now: Moment, minutes: i64) {
        let until = now + Duration::minutes(minutes);
        self.quiet_until = Some(until);
        let line = json!({ "t": stamp(now), "quiet_until": stamp(until) });
        let _ = store::append_line(&self.store.root().join("notices.jsonl"), &line);
    }

    /// A fresh reading for an open window. Not saved: the saved ones stay evenly spaced.
    pub fn refresh(&mut self, now: Moment) {
        for s in &mut self.slots {
            let _ = read(s, now);
        }
    }
    pub fn summaries(&self) -> Vec<Summary> {
        self.slots.iter().filter_map(|s| Some(s.watcher.summary(s.latest.as_ref()?, &self.settings_of(s)))).collect()
    }
    pub fn latest(&self, id: &str) -> Option<&Value> {
        self.slot(id)?.latest.as_ref()
    }
    pub fn page(&self, id: &str) -> Option<Value> {
        let s = self.slot(id)?;
        Some(s.watcher.page(s.latest.as_ref()?, &self.settings_of(s)))
    }
    pub fn history(&self, id: &str, now: Moment) -> Option<Value> {
        Some(self.slot(id)?.watcher.history(&self.store, now))
    }
    pub fn set(&mut self, id: &str, key: &str, value: Value) -> Result<(), String> {
        let defaults = self.slot(id).ok_or(format!("no watcher {id}"))?.watcher.defaults();
        self.settings.set(id, &defaults, key, value)
    }

    pub fn setting(&self, id: &str, key: &str) -> Value {
        self.slot(id).map_or(Value::Null, |s| self.settings_of(s)[key].clone())
    }

    fn slot(&self, id: &str) -> Option<&Slot> {
        self.slots.iter().find(|s| s.watcher.id() == id)
    }
    fn settings_of(&self, s: &Slot) -> Value {
        self.settings.of(s.watcher.id(), &s.watcher.defaults())
    }
    fn trim_notices(&self, now: Moment) {
        let path = self.store.root().join("notices.jsonl");
        let all: Vec<Value> = store::read_lines(&path);
        let fresh = |v: &&Value| v["t"].as_str().and_then(|t| Moment::parse_from_rfc3339(t).ok()).is_some_and(|t| now - t < Duration::days(14));
        let kept: Vec<String> = all.iter().filter(fresh).map(|v| format!("{v}\n")).collect();
        if kept.len() < all.len() {
            let _ = std::fs::write(path, kept.concat());
        }
    }
}

fn read(s: &mut Slot, now: Moment) -> Result<Value, String> {
    let mut v = s.watcher.sample(now).inspect_err(|e| eprintln!("{} reading failed: {e}", s.watcher.id()))?;
    v["t"] = json!(stamp(now));
    s.latest = Some(v.clone());
    Ok(v)
}
