//! Crashes and freezes from Windows' own Application log. Reading it needs no admin rights.
use crate::Event;
use chrono::{Duration, SecondsFormat, Utc};
use whoomed_core::Moment;
use windows::{core::{w, HSTRING, PCWSTR}, Win32::System::EventLog::*};

/// Crashes are 1000 from Application Error only: other programs use the same number for other things.
const WANTED: &str = "(System[Provider[@Name='Application Error'] and EventID=1000] or System[Provider[@Name='Application Hang'] and EventID=1002])";

/// Everything logged since then, oldest first.
pub fn since(from: Moment) -> Result<Vec<Event>, String> {
    let t = from.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true);
    Ok(read(&format!("*[{WANTED} and System[TimeCreated[@SystemTime>='{t}']]]"), usize::MAX)?.iter().filter_map(|x| parse(x)).collect())
}

/// When the log begins. Windows drops the oldest entries once it is full.
pub fn begins() -> Option<Moment> {
    time(read("*", 1).ok()?.first()?)
}

fn read(query: &str, most: usize) -> Result<Vec<String>, String> {
    let mut out = vec![];
    // SAFETY: every handle is closed once, and the buffers are passed with their own lengths.
    unsafe {
        let q = EvtQuery(None, w!("Application"), PCWSTR(HSTRING::from(query).as_ptr()), EvtQueryChannelPath.0 | EvtQueryForwardDirection.0).map_err(|e| e.to_string())?;
        while out.len() < most {
            let (mut found, mut n) = ([0isize; 32], 0u32);
            if EvtNext(q, &mut found, 2000, 0, &mut n).is_err() { break }
            for h in &found[..n as usize] {
                let h = EVT_HANDLE(*h);
                let (mut buf, mut used, mut props) = (vec![0u16; 8192], 0u32, 0u32);
                let mut ok = EvtRender(None, h, EvtRenderEventXml.0, 16384, Some(buf.as_mut_ptr().cast()), &mut used, &mut props);
                if ok.is_err() && used as usize > buf.len() * 2 {
                    buf = vec![0; used as usize / 2 + 1];
                    ok = EvtRender(None, h, EvtRenderEventXml.0, buf.len() as u32 * 2, Some(buf.as_mut_ptr().cast()), &mut used, &mut props);
                }
                if ok.is_ok() { out.push(String::from_utf16_lossy(&buf[..(used as usize / 2).saturating_sub(1)])); }
                let _ = EvtClose(h);
            }
        }
        let _ = EvtClose(q);
    }
    Ok(out)
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let s = &s[s.find(a)? + a.len()..];
    Some(&s[..s.find(b)?])
}
fn time(xml: &str) -> Option<Moment> {
    let t = Moment::parse_from_rfc3339(between(xml, "SystemTime='", "'")?).ok()?;
    Some(t.with_timezone(&chrono::Local).fixed_offset())
}

pub fn parse(xml: &str) -> Option<Event> {
    let app = between(xml, "<Data Name='AppName'>", "<").or_else(|| between(xml, "<Data>", "<"))?;
    let kind = if between(xml, "<EventID", "/EventID>")?.contains("1002") { "freeze" } else { "crash" };
    let unescaped = app.replace("&apos;", "'").replace("&amp;", "&");
    Some(Event { t: time(xml)?, kind: kind.into(), app: short(&unescaped), parent: None, record: between(xml, "<EventRecordID>", "<")?.parse().ok() })
}

/// The file name without .exe.
pub fn short(app: &str) -> String {
    let app = app.rsplit('\\').next().unwrap_or(app);
    if app.to_lowercase().ends_with(".exe") { app[..app.len() - 4].into() } else { app.into() }
}

/// Events can be written a little after the crash, so each look goes back over the last few minutes too.
pub const OVERLAP: Duration = Duration::minutes(10);
