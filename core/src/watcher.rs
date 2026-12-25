use crate::{Moment, Store};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notice {
    pub watcher: String,
    /// What went wrong, such as `low`. The same kind is told once, until it clears.
    pub kind: String,
    pub title: String,
    pub body: String,
}

/// One line for the window's left side and the tray panel.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub value: String,
    pub alert: bool,
}

/// What a watcher supplies. Settings always hold every key from `defaults`.
/// If `defaults` has a `notify` switch and it is off, the core never asks `judge`.
pub trait Watcher: Send {
    fn id(&self) -> &'static str;
    fn every(&self) -> Duration;
    fn keep_days(&self) -> u32;
    fn defaults(&self) -> Value;
    /// Called once before the first reading, to pick up where the saved files end.
    fn start(&mut self, _store: &Store, _now: Moment) {}
    /// One reading, as a JSON object. The core adds the time as `t`.
    /// An open window asks for readings too, so nothing may be lost between two calls.
    fn sample(&mut self, now: Moment) -> Result<Value, String>;
    /// The lines to save after a reading that was due. A line without `t` gets the reading's.
    fn save(&mut self, sample: &Value, _now: Moment) -> Vec<Value> { vec![sample.clone()] }
    fn judge(&mut self, sample: &Value, settings: &Value) -> Option<Notice>;
    fn summary(&self, sample: &Value, settings: &Value) -> Summary;
    /// What its page draws from the latest reading. Called every few seconds while a window is open.
    fn page(&self, sample: &Value, settings: &Value) -> Value;
    /// What its page needs from saved files. Called once, when the page opens.
    fn history(&self, store: &Store, now: Moment) -> Value;
}
