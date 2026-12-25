use chrono::Duration;
use serde_json::{json, Value};
use whoomed_core::{now, stamp, Store};

/// Talks to the server the way a client does: lines in, lines out.
fn talk(name: &str, fill: impl Fn(&Store), asks: &[Value]) -> Vec<Value> {
    let dir = std::env::temp_dir().join(format!("whoomed-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    fill(&Store::new(&dir));
    let text: String = asks.iter().map(|a| if let Some(s) = a.as_str() { format!("{s}\n") } else { format!("{a}\n") }).collect();
    let mut out = vec![];
    whoomed_mcp::serve(&dir, text.as_bytes(), &mut out);
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}
fn tool(name: &str, args: Value) -> Value { json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }) }
fn text(a: &Value) -> Value { serde_json::from_str(a["result"]["content"][0]["text"].as_str().unwrap()).unwrap() }

#[test]
fn speaks_the_protocol() {
    let got = talk("protocol", |_| {}, &[
        json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": "a", "method": "tools/list" }), tool("nope", json!({})), json!({ "jsonrpc": "2.0", "id": 3, "method": "what" }), json!("{broken"),
    ]);
    assert_eq!(got.len(), 5, "the notification gets no answer");
    assert_eq!(got[0]["result"]["protocolVersion"], "2025-03-26");
    let tools = got[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 6);
    assert!(tools.iter().all(|t| t["annotations"]["readOnlyHint"] == true && t["inputSchema"]["type"] == "object"));
    assert_eq!([&got[2], &got[3], &got[4]].map(|g| g["error"]["code"].as_i64().unwrap()), [-32602, -32601, -32700]);
}

#[test]
fn answers_from_the_saved_files() {
    let t = now();
    let fill = |s: &Store| {
        for (net, down) in [("wifi", 6_144_000), ("home", 1000)] { s.append("data", t, &json!({ "t": stamp(t), "net": net, "down": down, "up": 5 })).unwrap(); }
        s.append("data", t, &json!({ "t": stamp(t), "net": "wifi", "burst": 999, "apps": [{ "name": "svchost", "kbps": 500, "to": ["9.9.9.9"] }] })).unwrap();
        s.append("memory", t, &json!({ "t": stamp(t), "free": 1600, "apps": [{ "name": "dwm", "n": 1, "ram": 20 }] })).unwrap();
        for i in 0..3 { let t = t - Duration::seconds(i); s.append("apps", t, &json!({ "t": stamp(t), "kind": "window", "app": "powershell", "parent": "asus_framework" })).unwrap(); }
    };
    let got = talk("answers", fill, &[tool("data_status", json!({})), tool("data_usage", json!({ "minutes": 10, "network": "wifi" })), tool("data_culprits", json!({})),
        tool("data_recent_bursts", json!({ "limit": 5 })), tool("memory_status", json!({})), tool("app_events", json!({}))]);
    let g: Vec<Value> = got.iter().map(text).collect();
    assert_eq!((&g[0]["running"], &g[0]["today"]["wifi"]["down_bytes"]), (&json!(true), &json!(6_144_000)));
    assert_eq!((&g[1]["down_bytes"], g[1]["buckets"].as_array().unwrap().len()), (&json!(6_144_000), 1));
    assert_eq!(g[2]["apps"][0], json!({ "app": "Windows services", "busy_in_bursts": 1, "avg_io_kbps": 500, "addresses": ["9.9.9.9"] }));
    assert_eq!(g[3]["bursts"][0]["down_kbps"], 999);
    assert_eq!(g[4]["apps"][0]["name"], "Windows desktop");
    assert_eq!((&g[5]["events"][0]["name"], &g[5]["events"][0]["count"]), (&json!("ASUS Framework"), &json!(3)));
}

#[test]
fn with_nothing_saved_it_says_so() {
    let got = talk("empty", |_| {}, &[tool("data_status", json!({})), tool("memory_status", json!({})), tool("app_events", json!({}))]);
    assert_eq!(text(&got[0])["running"], false);
    assert!(text(&got[0])["hint"].as_str().unwrap().contains("not running"));
    assert!(text(&got[1])["hint"].is_string());
}
