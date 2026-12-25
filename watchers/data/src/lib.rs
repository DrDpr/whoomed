//! Data: what this PC moves over each network, which apps were busy meanwhile, and a notice as it adds up on a limited one.
pub mod network;
pub mod saved;

use chrono::NaiveDate;
use network::Link;
use saved::{Line, Use};
use serde_json::{json, Value};
use std::{cmp::Reverse, collections::{BTreeMap, HashMap}, time::Duration};
use whoomed_core::{Moment, Notice, Store, Summary, Watcher};
use whoomed_pc::{friendly, processes::{self, Process}, size};

/// Download speed that counts as data really moving.
const BURST_KBPS: u64 = 300;
/// Speed is measured over at least this long, so one packet doesn't look like a burst.
const BEAT_SECS: i64 = 9;
const SAVE_SECS: i64 = 60;
const BUSIEST: usize = 5;
const MB: u64 = 1024 * 1024;

type Io = HashMap<(u32, u64), u64>;

#[derive(Default)]
pub struct Data {
    link: Option<Link>,
    /// Counted but not saved yet, by network.
    pending: BTreeMap<String, Use>,
    bursts: Vec<Value>,
    saved_at: Option<Moment>,
    day: Option<NaiveDate>,
    today: BTreeMap<String, Use>,
    busy_today: HashMap<String, u32>,
    beat: Option<Beat>,
    kbps: u64,
    /// The step in MB and how many of them today had passed when it was last set.
    base: Option<(u64, u64)>,
}

struct Beat { at: Moment, bytes: u64, io: Io }

impl Data {
    pub fn new() -> Self { Self::default() }

    /// Adds what moved since the last reading. A new network, another adapter or a counter that went back starts over instead of counting a jump.
    pub fn count(&mut self, now: Moment, link: Option<Link>) {
        if self.day != Some(now.date_naive()) {
            if self.day.is_some() { self.base = self.base.map(|(step, _)| (step, 0)); }
            self.day = Some(now.date_naive());
            self.today.clear();
            self.busy_today.clear();
        }
        if let (Some(was), Some(is)) = (&self.link, &link) {
            if was.adapter == is.adapter && was.name == is.name && is.down >= was.down && is.up >= was.up {
                let (down, up) = (is.down - was.down, is.up - was.up);
                for sums in [&mut self.pending, &mut self.today] {
                    let u = sums.entry(is.name.clone()).or_default();
                    u.down += down;
                    u.up += up;
                    u.metered = is.metered;
                }
                if let Some(b) = &mut self.beat { b.bytes += down; }
            } else {
                self.beat = None;
            }
        }
        self.link = link;
    }

    /// Every ten seconds or so: the speed, and who was busy if it was a burst.
    pub fn pulse(&mut self, now: Moment, all: impl FnOnce() -> Vec<Process>, connected: impl FnOnce() -> HashMap<u32, Vec<String>>) {
        let secs = self.beat.as_ref().map(|b| (now - b.at).num_seconds());
        let Some(link) = &self.link else { self.beat = None; self.kbps = 0; return };
        if secs.is_some_and(|s| (0..BEAT_SECS).contains(&s)) { return }
        let all = all();
        let io: Io = all.iter().map(|p| ((p.pid, p.started), p.io)).collect();
        let last = self.beat.replace(Beat { at: now, bytes: 0, io });
        self.kbps = 0;
        let (Some(last), Some(secs)) = (last, secs.filter(|s| *s > 0)) else { return };
        self.kbps = last.bytes / 1024 / secs as u64;
        if self.kbps < BURST_KBPS { return }
        let to = connected();
        let mut apps: HashMap<String, (String, u64, Vec<String>)> = HashMap::new();
        for p in &all {
            // A process that wasn't there before did all of its work since.
            let moved = p.io.saturating_sub(last.io.get(&(p.pid, p.started)).copied().unwrap_or(0));
            let Some(addresses) = to.get(&p.pid).filter(|_| moved > 0) else { continue };
            let e = apps.entry(p.name.to_lowercase()).or_insert((p.name.clone(), 0, vec![]));
            e.1 += moved;
            for a in addresses { if e.2.len() < 3 && !e.2.contains(a) { e.2.push(a.clone()) } }
        }
        let mut apps: Vec<_> = apps.into_values().map(|(name, b, to)| (name, b / 1024 / secs as u64, to)).filter(|a| a.1 > 0).collect();
        apps.sort_by_key(|a| Reverse(a.1));
        apps.truncate(BUSIEST);
        for a in &apps { *self.busy_today.entry(a.0.clone()).or_default() += 1; }
        let apps: Vec<Value> = apps.into_iter().map(|(name, kbps, to)| json!({ "name": name, "kbps": kbps, "to": to })).collect();
        self.bursts.push(json!({ "t": whoomed_core::stamp(now), "net": link.name, "burst": self.kbps, "apps": apps }));
    }

    fn limited(&self, name: &str, set: &Value) -> bool {
        set["networks"][name].as_bool().unwrap_or_else(|| self.today.get(name).is_some_and(|u| u.metered) || self.link.as_ref().is_some_and(|l| l.name == name && l.metered))
    }
    fn total(&self) -> u64 { self.today.values().map(Use::total).sum() }
}

impl Watcher for Data {
    fn id(&self) -> &'static str { "data" }
    fn every(&self) -> Duration { Duration::from_secs(10) }
    fn keep_days(&self) -> u32 { 31 }
    /// `networks` holds the ones the user set by hand: true is limited, false is not. The rest follow Windows.
    fn defaults(&self) -> Value { json!({ "notify": true, "step_mb": 250, "networks": {} }) }

    fn start(&mut self, store: &Store, now: Moment) {
        self.day = Some(now.date_naive());
        for l in store.read::<Line>("data", now, 1) {
            if l.burst.is_some() {
                for a in &l.apps { *self.busy_today.entry(a.name.clone()).or_default() += 1; }
            } else if let Some(net) = &l.net {
                self.today.entry(net.clone()).or_default().add(&l);
            }
        }
    }

    fn sample(&mut self, now: Moment) -> Result<Value, String> {
        self.count(now, network::link());
        self.pulse(now, || processes::processes().unwrap_or_default(), network::connected);
        Ok(json!({ "net": self.link.as_ref().map(|l| &l.name) }))
    }

    /// One line a minute for each network used, and one for each burst.
    fn save(&mut self, _: &Value, now: Moment) -> Vec<Value> {
        let since = *self.saved_at.get_or_insert(now);
        if (0..SAVE_SECS).contains(&(now - since).num_seconds()) { return vec![] }
        self.saved_at = Some(now);
        let mut out = std::mem::take(&mut self.bursts);
        let used = std::mem::take(&mut self.pending);
        if used.is_empty() { out.push(json!({ "net": null, "down": 0, "up": 0 })); }
        out.extend(used.into_iter().map(|(net, u)| json!({ "net": net, "metered": u.metered, "down": u.down, "up": u.up })));
        out
    }

    /// Each time today passes another step on a limited network. Moving the slider only changes the next one.
    fn judge(&mut self, _: &Value, set: &Value) -> Option<Notice> {
        let net = self.link.as_ref()?.name.clone();
        if !self.limited(&net, set) { return None }
        let used = self.today.values().zip(self.today.keys()).filter(|(_, n)| self.limited(n, set)).map(|(u, _)| u.total()).sum::<u64>() / MB;
        let step = set["step_mb"].as_u64().unwrap_or(250).max(1);
        let passed = used / step;
        let base = match self.base { Some((s, b)) if s == step => b, _ => { self.base = Some((step, passed)); passed } };
        if passed <= base { return None }
        let mut busy: Vec<_> = self.busy_today.iter().collect();
        busy.sort_by_key(|(name, n)| (Reverse(**n), name.to_lowercase()));
        let body = match &busy[..] {
            [] => String::new(),
            [(a, _)] => format!("{} was the busiest app.", friendly(a)),
            [(a, _), (b, _), ..] => format!("{} and {} were the busiest apps.", friendly(a), friendly(b)),
        };
        Some(Notice { watcher: "data".into(), kind: format!("{step}x{passed}"), title: format!("{} used today on {net}", size(used)), body })
    }

    fn summary(&self, _: &Value, _: &Value) -> Summary {
        Summary { id: "data".into(), title: "Data".into(), value: format!("{} today", size(self.total() / MB)), alert: false }
    }

    fn page(&self, _: &Value, set: &Value) -> Value {
        let net = self.link.as_ref().map(|l| l.name.clone());
        let mut names: Vec<String> = self.today.keys().cloned().chain(net.clone()).chain(set["networks"].as_object().into_iter().flat_map(|m| m.keys().cloned())).collect();
        names.sort();
        names.dedup();
        let limits: serde_json::Map<String, Value> = names.into_iter().map(|n| { let l = self.limited(&n, set); (n, json!(l)) }).collect();
        json!({ "net": net, "kbps": self.kbps, "today": saved::nets(&self.today), "limited": limits, "notify": set["notify"], "step_mb": set["step_mb"], "networks": set["networks"] })
    }

    fn history(&self, store: &Store, now: Moment) -> Value {
        let lines: Vec<Line> = store.read("data", now, 30);
        let since = lines.first().map(|l| l.t);
        let ranges = [1, 7, 30].map(|d| saved::range(&lines, saved::start_of(now, d)));
        json!({ "since": since, "ranges": ranges })
    }
}
