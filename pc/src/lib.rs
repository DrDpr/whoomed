//! What more than one watcher needs to read from Windows, and the words for it.
pub mod groups;
pub mod names;
pub mod processes;
pub mod startup;

pub use names::friendly;

pub fn size(mb: u64) -> String {
    if mb < 1024 { format!("{mb} MB") } else { format!("{:.1} GB", mb as f64 / 1024.0) }
}
