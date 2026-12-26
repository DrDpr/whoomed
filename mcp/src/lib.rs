//! Lets an AI assistant read what Whoomed saved, over MCP (stdio, one JSON-RPC message per line).
//! Read-only: it opens the saved files and nothing else, and no argument reaches a path or a command.
use chrono::Duration;
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, io::{BufRead, Write}, path::PathBuf};
use whoomed_apps::Event;
use whoomed_core::{stamp, Moment, Store};
use whoomed_data::saved::{culprits, start_of, Line, Use};
use whoomed_pc::friendly;

const PROTOCOL: &str = "2025-06-18";
const DAYS: u64 = 31;

pub fn serve(root: impl Into<PathBuf>, input: impl BufRead, mut output: impl Write) {
    let store = Store::new(root);
    for line in input.lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(m) => handle(&store, &m, whoomed_core::now()),
            Err(_) => Some(json!({ "id": null, "error": { "code": -32700, "message": "Parse error" } })),
        };
        let Some(mut a) = answer else { continue };
        a["jsonrpc"] = json!("2.0");
        if writeln!(output, "{a}").and_then(|_| output.flush()).is_err() { return }
    }
}

fn tools() -> Value {
    let days = json!({ "type": "integer", "minimum": 1, "maximum": DAYS, "description": "Calendar days including today. Default 1 (today)." });
    let window = json!({ "minutes": { "type": "integer", "minimum": 5, "maximum": 720, "description": "Look at the last N minutes. Takes priority over days." }, "days": days,
        "network": { "type": "string", "description": "Only this network. Default: all." } });
    let limit = json!({ "limit": { "type": "integer", "minimum": 1, "maximum": 30, "description": "Rows to return. Default 10." } });
    let tool = |name: &str, about: &str, props: Value| json!({ "name": name, "description": about,
        "inputSchema": { "type": "object", "properties": props, "additionalProperties": false }, "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false } });
    json!([
        tool("data_status", "Is Whoomed running, which network this PC is on, the average speed over the last minute, and today's total by network.", json!({})),
        tool("data_usage", "Bytes down and up for a window, by network, with a breakdown per minute (minutes) or per hour (days). Counts everything the network adapter moved, traffic inside the home included.", window.clone()),
        tool("data_culprits", "Apps that were busiest while download speed was over 300 KB/s, with addresses they talked to. Per-app figures include disk activity, so treat them as suspects, not proof.", window),
        tool("data_recent_bursts", "The latest moments of fast downloading, newest first, with the busiest apps in each.", limit),
        tool("memory_status", "Free and reserved memory at the last reading, and the biggest processes by RAM in use (`apps`). `open` is the apps that can be closed, each with its helpers, `windows` is what Windows and its services use, and `held` is apps that start with Windows and reserve far more than they use. Sizes in MB.", json!({})),
        tool("app_events", "Crashes and freezes from the Windows log, and programs that kept opening console windows. Newest first.", json!({ "days": { "type": "integer", "minimum": 1, "maximum": 90, "description": "Default 30." } })),
    ])
}

pub fn handle(store: &Store, m: &Value, now: Moment) -> Option<Value> {
    let id = m.get("id").filter(|v| !v.is_null())?; // a notification needs no answer
    let p = &m["params"];
    let fail = |code: i32, message: String| Some(json!({ "id": id, "error": { "code": code, "message": message } }));
    let result = match m["method"].as_str().unwrap_or("") {
        "initialize" => json!({ "protocolVersion": p["protocolVersion"].as_str().unwrap_or(PROTOCOL), "capabilities": { "tools": {} }, "serverInfo": { "name": "whoomed", "version": env!("CARGO_PKG_VERSION") } }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or("");
            let Some(out) = call(store, name, &p["arguments"], now) else { return fail(-32602, format!("Unknown tool: {name}")) };
            json!({ "content": [{ "type": "text", "text": out.to_string() }] })
        }
        other => return fail(-32601, format!("Method not found: {other}")),
    };
    Some(json!({ "id": id, "result": result }))
}

fn call(store: &Store, tool: &str, args: &Value, now: Moment) -> Option<Value> {
    let int = |k: &str, default: u64, max: u64| args[k].as_u64().unwrap_or(default).clamp(1, max);
    let lines = |days: u64| store.read::<Line>("data", now, days as u32);
    Some(match tool {
        "data_status" => {
            let all = lines(1);
            let last = all.iter().rev().find(|l| l.burst.is_none());
            let running = last.is_some_and(|l| now - l.t < Duration::minutes(3));
            let mut out = json!({ "running": running, "network": last.and_then(|l| l.net.clone()), "last_reading": last.map(|l| stamp(l.t)), "today": by_net(&all) });
            match last.filter(|_| running) {
                Some(l) => { out["down_kbps"] = json!(l.down / 1024 / 60); out["up_kbps"] = json!(l.up / 1024 / 60); }
                None => out["hint"] = json!("Whoomed is not running. Open it from the Start menu; this server never starts it."),
            }
            out
        }
        "data_usage" => {
            let w = Window::new(args, now);
            let of = w.of(lines(w.days));
            let mut buckets: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            for l in of.iter().filter(|l| l.burst.is_none()) {
                let b = buckets.entry(l.t.format(if w.minutes { "%Y-%m-%dT%H:%M" } else { "%Y-%m-%dT%H:00" }).to_string()).or_default();
                b.0 += l.down;
                b.1 += l.up;
            }
            let (down, up) = buckets.values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let buckets: Vec<Value> = buckets.into_iter().map(|(t, (down, up))| json!({ "bucket": t, "down": down, "up": up })).collect();
            json!({ "since": stamp(w.from), "down_bytes": down, "up_bytes": up, "networks": by_net(&of), "bucket_size": if w.minutes { "minute" } else { "hour" }, "buckets": buckets })
        }
        "data_culprits" => {
            let w = Window::new(args, now);
            let of = w.of(lines(w.days));
            let (bursts, apps) = culprits(of.iter());
            json!({ "since": stamp(w.from), "bursts": bursts, "apps": apps.into_iter().take(12).map(|c| json!({ "app": c.name, "busy_in_bursts": c.bursts, "avg_io_kbps": c.kbps, "addresses": c.to })).collect::<Vec<_>>() })
        }
        "data_recent_bursts" => {
            let all = lines(DAYS);
            json!({ "bursts": all.iter().rev().filter(|l| l.burst.is_some()).take(int("limit", 10, 30) as usize)
                .map(|l| json!({ "time": stamp(l.t), "network": l.net, "down_kbps": l.burst, "apps": l.apps })).collect::<Vec<_>>() })
        }
        "memory_status" => match store.read::<Value>("memory", now, 2).pop() {
            Some(mut m) => {
                for a in m["apps"].as_array_mut().into_iter().flatten() { a["name"] = json!(friendly(a["name"].as_str().unwrap_or(""))); }
                m
            }
            None => json!({ "hint": "No readings saved yet." }),
        },
        "app_events" => {
            let from = start_of(now, int("days", 30, 90) as u32);
            let events: Vec<Event> = store.read::<Event>("apps", now, 90).into_iter().filter(|e| e.t >= from).collect();
            json!({ "since": stamp(from), "events": whoomed_apps::rows(&events) })
        }
        _ => return None,
    })
}

struct Window { from: Moment, days: u64, minutes: bool, network: Option<String> }
impl Window {
    fn new(args: &Value, now: Moment) -> Self {
        let network = args["network"].as_str().map(Into::into);
        match args["minutes"].as_u64() {
            Some(m) => Self { from: now - Duration::minutes(m.clamp(5, 720) as i64), days: 2, minutes: true, network },
            None => { let days = args["days"].as_u64().unwrap_or(1).clamp(1, DAYS); Self { from: start_of(now, days as u32), days, minutes: false, network } }
        }
    }
    fn of(&self, mut lines: Vec<Line>) -> Vec<Line> {
        lines.retain(|l| l.t >= self.from && (self.network.is_none() || l.net == self.network));
        lines
    }
}

fn by_net(lines: &[Line]) -> Value {
    let mut sums: BTreeMap<&str, Use> = BTreeMap::new();
    for l in lines.iter().filter(|l| l.burst.is_none()) {
        if let Some(n) = &l.net { sums.entry(n).or_default().add(l); }
    }
    Value::Object(sums.into_iter().map(|(n, u)| (n.to_string(), json!({ "down_bytes": u.down, "up_bytes": u.up }))).collect::<Map<_, _>>())
}
