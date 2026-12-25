//! Reading saved lines back. The window and the MCP both use this.
use chrono::Days;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{cmp::Reverse, collections::{BTreeMap, HashMap}};
use whoomed_core::Moment;
use whoomed_pc::friendly;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Use { pub down: u64, pub up: u64, pub metered: bool }
impl Use {
    pub fn total(&self) -> u64 { self.down + self.up }
    pub fn add(&mut self, l: &Line) {
        self.down += l.down;
        self.up += l.up;
        self.metered = l.metered;
    }
}

/// A minute on one network, or a burst when `burst` is there (download speed in KB/s).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Line {
    pub t: Moment,
    pub net: Option<String>,
    #[serde(default)] pub metered: bool,
    #[serde(default)] pub down: u64,
    #[serde(default)] pub up: u64,
    pub burst: Option<u64>,
    #[serde(default)] pub apps: Vec<Busy>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Busy { pub name: String, pub kbps: u64, #[serde(default)] pub to: Vec<String> }

/// Midnight at the start of the first of `days` calendar days, today included.
pub fn start_of(now: Moment, days: u32) -> Moment {
    let day = now.date_naive().checked_sub_days(Days::new(days.saturating_sub(1) as u64)).unwrap_or(now.date_naive());
    day.and_hms_opt(0, 0, 0).and_then(|t| t.and_local_timezone(*now.offset()).single()).unwrap_or(now)
}

/// Biggest first.
pub fn nets(of: &BTreeMap<String, Use>) -> Vec<Value> {
    let mut all: Vec<_> = of.iter().collect();
    all.sort_by_key(|(_, u)| Reverse(u.total()));
    all.into_iter().map(|(n, u)| json!({ "name": n, "down": u.down, "up": u.up })).collect()
}

pub struct Culprit { pub name: String, pub exe: String, pub bursts: u32, pub kbps: u64, pub to: Vec<String> }
/// How often each app was among the busiest, most often first, and how many bursts there were.
pub fn culprits<'a>(lines: impl Iterator<Item = &'a Line>) -> (u32, Vec<Culprit>) {
    let (mut n, mut by): (u32, HashMap<String, Culprit>) = (0, HashMap::new());
    for l in lines.filter(|l| l.burst.is_some()) {
        n += 1;
        for a in &l.apps {
            let c = by.entry(a.name.to_lowercase()).or_insert_with(|| Culprit { name: friendly(&a.name), exe: a.name.clone(), bursts: 0, kbps: 0, to: vec![] });
            c.bursts += 1;
            c.kbps += a.kbps;
            for t in &a.to { if c.to.len() < 3 && !c.to.contains(t) { c.to.push(t.clone()) } }
        }
    }
    let mut all: Vec<Culprit> = by.into_values().map(|c| Culprit { kbps: c.kbps / c.bursts as u64, ..c }).collect();
    all.sort_by(|a, b| (b.bursts, b.kbps, &a.name).cmp(&(a.bursts, a.kbps, &b.name)));
    (n, all)
}

pub fn range(lines: &[Line], from: Moment) -> Value {
    let of = || lines.iter().filter(|l| l.t >= from);
    let mut sums: BTreeMap<String, Use> = BTreeMap::new();
    for l in of().filter(|l| l.burst.is_none()) {
        if let Some(net) = &l.net { sums.entry(net.clone()).or_default().add(l); }
    }
    let (bursts, apps) = culprits(of());
    json!({ "nets": nets(&sums), "bursts": bursts, "apps": apps.into_iter().take(8).map(|c| json!({ "name": c.name, "exe": c.exe, "n": c.bursts })).collect::<Vec<_>>() })
}
