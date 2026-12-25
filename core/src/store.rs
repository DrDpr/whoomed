//! JSON Lines files, one per watcher per day.
use crate::Moment;
use chrono::{Days, NaiveDate};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}

pub fn append_line(path: &Path, line: &Value) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut f = fs::OpenOptions::new().create(true).read(true).append(true).open(path)?;
    let mut text = String::new();
    // A line cut short by a power loss must not swallow the next one.
    if f.metadata()?.len() > 0 {
        f.seek(SeekFrom::End(-1))?;
        let mut last = [0u8];
        f.read_exact(&mut last)?;
        if last[0] != b'\n' {
            text.push('\n');
        }
    }
    text.push_str(&line.to_string());
    text.push('\n');
    f.write_all(text.as_bytes())
}

/// Every line that parses as `T`. Lines that don't are skipped.
pub fn read_lines<T: DeserializeOwned>(path: &Path) -> Vec<T> {
    let Ok(f) = fs::File::open(path) else { return vec![] };
    BufReader::new(f).split(b'\n').map_while(Result::ok).filter_map(|l| serde_json::from_slice(&l).ok()).collect()
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    fn day(&self, id: &str, day: NaiveDate) -> PathBuf {
        self.root.join(id).join(format!("{day}.jsonl"))
    }
    pub fn append(&self, id: &str, at: Moment, line: &Value) -> io::Result<()> {
        append_line(&self.day(id, at.date_naive()), line)
    }
    /// The last `days` days, today included, oldest first.
    pub fn read<T: DeserializeOwned>(&self, id: &str, now: Moment, days: u32) -> Vec<T> {
        let today = now.date_naive();
        (0..days as u64).rev().filter_map(|back| today.checked_sub_days(Days::new(back))).flat_map(|d| read_lines(&self.day(id, d))).collect()
    }
    /// Removes day files older than `keep` days. Anything not named like a day file is left alone.
    pub fn prune(&self, id: &str, now: Moment, keep: u32) {
        let Some(oldest) = now.date_naive().checked_sub_days(Days::new(keep as u64)) else { return };
        for f in fs::read_dir(self.root.join(id)).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let day = name.strip_suffix(".jsonl").and_then(|d| d.parse::<NaiveDate>().ok());
            if day.is_some_and(|d| d < oldest) {
                let _ = fs::remove_file(f.path());
            }
        }
    }
}
