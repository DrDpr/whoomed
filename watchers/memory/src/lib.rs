//! Memory: free RAM, the biggest apps, and a notice before either runs out.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{cmp::Reverse, time::Duration};
use whoomed_core::{Moment, Notice, Store, Summary, Watcher, NOTICE_GAP_MIN};
use whoomed_pc::{friendly, groups::{self, How}, processes::{self, App}, size, startup};

/// Speak up when this much of the reservable memory is taken.
const NEARLY_FULL_PCT: u64 = 90;
const TOP: usize = 12;
const HISTORY_DAYS: u32 = 7;
/// Holding memory is only mentioned after half a day of readings, and only if it was so in nearly all of the last day's. In minutes.
const HELD_AFTER: usize = 12 * 60;
const HELD_OVER: usize = 24 * 60;
/// Parts of Windows that hold memory for others and can't be closed.
const NOT_APPS: &[&str] = &["memory compression", "secure system", "registry", "system"];

pub struct Memory {
    total: u64,
}

impl Memory {
    pub fn new() -> Result<Self, String> {
        Ok(Self { total: processes::totals()?.total })
    }
}

/// 512 MB on 8 GB, 1 GB on 16 GB, 2 GB on 32 GB or more. Windows reports a little less than was bought.
pub fn starting_level(total_mb: u64) -> u64 {
    match total_mb {
        0..=11_999 => 512,
        12_000..=23_999 => 1024,
        _ => 2048,
    }
}
pub fn levels(total_mb: u64) -> Vec<u64> {
    let base = starting_level(total_mb);
    [2, 3, 4, 5, 6, 8].iter().map(|q| base * q / 4).collect()
}

/// The biggest by RAM and the biggest by reserved, merged, biggest in RAM first.
fn biggest(mut all: Vec<App>) -> Vec<App> {
    all.retain(|a| !NOT_APPS.contains(&a.name.to_lowercase().as_str()));
    let mut by_reserved: Vec<u64> = all.iter().map(|a| a.reserved).collect();
    by_reserved.sort_unstable_by_key(|r| Reverse(*r));
    let floor = by_reserved.get(TOP - 1).copied().unwrap_or(0);
    all.sort_by_key(|a| (Reverse(a.ram), Reverse(a.reserved)));
    let mut i = 0;
    all.retain(|a| { i += 1; i <= TOP || a.reserved > floor });
    all
}

#[derive(Deserialize)]
struct Free {
    t: Moment,
    free: u64,
    /// Not in readings from before 0.2.
    held: Option<Vec<Holder>>,
}
#[derive(Deserialize)]
struct Holder {
    name: String,
}

/// The apps that held memory in nearly every one of these readings, oldest first.
pub fn steady(readings: &[Vec<String>]) -> Vec<String> {
    let last = &readings[readings.len().saturating_sub(HELD_OVER)..];
    let Some(now) = last.last().filter(|_| last.len() >= HELD_AFTER) else { return vec![] };
    now.iter().filter(|n| last.iter().filter(|r| r.contains(n)).count() * 10 >= last.len() * 9).cloned().collect()
}

/// How many notices a level would have sent over these readings, by the engine's own rule: once per dip, never within the gap.
pub fn replay(readings: impl IntoIterator<Item = (Moment, u64)>, level: u64) -> usize {
    let (mut last, mut told, mut n): (Option<Moment>, bool, usize) = (None, false, 0);
    for (t, free) in readings {
        told &= free < level;
        if free < level && !told && last.is_none_or(|l| (t - l).num_seconds() >= NOTICE_GAP_MIN * 60) {
            (last, told) = (Some(t), true);
            n += 1;
        }
    }
    n
}

fn num(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}
fn top_two(s: &Value, by: &str) -> Vec<(String, u64)> {
    // By RAM, name what can be closed. Readings from before 0.2 don't know.
    let list = if by == "ram" && s["open"].is_array() { "open" } else { "apps" };
    let mut a: Vec<_> = s[list].as_array().into_iter().flatten().map(|a| (friendly(a["name"].as_str().unwrap_or("")), num(a, by))).collect();
    a.sort_by_key(|x| Reverse(x.1));
    a.truncate(2);
    a
}
fn nearly_full(s: &Value) -> bool {
    num(s, "reserve_limit") > 0 && num(s, "reserved") * 100 >= num(s, "reserve_limit") * NEARLY_FULL_PCT
}

impl Watcher for Memory {
    fn id(&self) -> &'static str { "memory" }
    fn every(&self) -> Duration { Duration::from_secs(60) }
    fn keep_days(&self) -> u32 { 14 }
    /// `icon` is what the tray icon shows: `apps` or `number`. Anything else is apps.
    fn defaults(&self) -> Value {
        json!({ "notify": true, "under_mb": starting_level(self.total), "icon": "apps" })
    }

    fn sample(&mut self, _: Moment) -> Result<Value, String> {
        let t = processes::totals()?;
        let all = processes::apps()?;
        let g = groups::group(&processes::known()?, &startup::names());
        let open: Vec<Value> = g.open.iter().map(|o| json!({ "name": o.name, "exe": o.exe, "n": o.n, "ram": o.ram })).collect();
        let held: Vec<Value> = g.held.iter().map(|h| json!({ "name": h.name, "exe": h.exe, "ram": h.ram, "reserved": h.reserved, "how": match h.how { How::Service => "service", How::Startup => "startup", How::Itself => "itself" } })).collect();
        let compressed = all.iter().find(|a| a.name.eq_ignore_ascii_case("memory compression")).map_or(0, |a| a.ram);
        let apps: Vec<Value> = biggest(all).into_iter().map(|a| json!({ "name": a.name, "n": a.n, "ram": a.ram, "reserved": a.reserved })).collect();
        Ok(json!({ "total": t.total, "free": t.free, "reserved": t.reserved, "reserve_limit": t.reserve_limit, "nonpaged": t.nonpaged, "compressed": compressed, "apps": apps,
            "open": open, "open_total": g.open.iter().map(|o| o.ram).sum::<u64>(), "windows": g.background + t.nonpaged + t.paged, "held": held }))
    }
    fn save(&mut self, sample: &Value, _: Moment) -> Vec<Value> {
        let mut line = sample.clone();
        if let Some(open) = line["open"].as_array_mut() { open.truncate(TOP) }
        vec![line]
    }

    fn judge(&mut self, s: &Value, set: &Value) -> Option<Notice> {
        let notice = |kind: &str, title: String, body: String| Some(Notice { watcher: "memory".into(), kind: kind.into(), title, body });
        if num(s, "free") < num(set, "under_mb") {
            let body = match &top_two(s, "ram")[..] {
                [(a, x), (b, y)] => format!("{a} is using {} and {b} {}.", size(*x), size(*y)),
                _ => String::new(),
            };
            return notice("low", format!("RAM is low: {} free", size(num(s, "free"))), body);
        }
        if nearly_full(s) {
            let body = match &top_two(s, "reserved")[..] {
                [(a, x), (b, y)] => format!("New apps may fail to open. {a} has reserved {} and {b} {}.", size(*x), size(*y)),
                _ => "New apps may fail to open.".into(),
            };
            return notice("nearly_full", format!("Memory is nearly full: {} of {} reserved", size(num(s, "reserved")), size(num(s, "reserve_limit"))), body);
        }
        None
    }

    fn summary(&self, s: &Value, set: &Value) -> Summary {
        Summary { id: "memory".into(), title: "Memory".into(), value: format!("{} free", size(num(s, "free"))), alert: num(s, "free") < num(set, "under_mb") || nearly_full(s) }
    }

    fn page(&self, s: &Value, set: &Value) -> Value {
        json!({
            "total": s["total"], "free": s["free"], "reserved": s["reserved"], "reserve_limit": s["reserve_limit"],
            "low": num(s, "free") < num(set, "under_mb"), "nearly_full": nearly_full(s), "apps": s["open"], "apps_total": s["open_total"], "windows": s["windows"], "held": s["held"],
            "installed": processes::installed(), "minutes_up": processes::minutes_up(),
            "notify": set["notify"], "under_mb": set["under_mb"], "icon": set["icon"], "levels": levels(self.total),
        })
    }

    /// `counts` lines up with `levels`. `hours` is how much was really watched, not how long ago it began.
    fn history(&self, store: &Store, now: Moment) -> Value {
        let past: Vec<Free> = store.read("memory", now, HISTORY_DAYS);
        let counts: Vec<usize> = levels(self.total).iter().map(|l| replay(past.iter().map(|p| (p.t, p.free)), *l)).collect();
        let hours = past.len() / 60;
        let held: Vec<Vec<String>> = past.into_iter().filter_map(|p| p.held).map(|h| h.into_iter().map(|h| h.name).collect()).collect();
        json!({ "days": HISTORY_DAYS, "hours": hours, "counts": counts, "held": steady(&held) })
    }
}
