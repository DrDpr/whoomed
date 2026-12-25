//! The loop every watcher runs in: sample, save, judge, notify.
pub mod engine;
pub mod settings;
pub mod store;
pub mod watcher;

pub use engine::Engine;
pub use settings::Settings;
pub use store::Store;
pub use watcher::{Notice, Summary, Watcher};

/// A moment with its UTC offset, as saved on disk.
pub type Moment = chrono::DateTime<chrono::FixedOffset>;

pub fn now() -> Moment {
    chrono::Local::now().fixed_offset()
}
pub fn stamp(t: Moment) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Never two notices from one watcher closer together than this.
pub const NOTICE_GAP_MIN: i64 = 15;
