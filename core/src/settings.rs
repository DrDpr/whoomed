//! settings.json: one object per watcher. Only known keys, only values of the right type.
use serde_json::{json, Map, Value};
use std::{fs, io, path::PathBuf};

pub struct Settings {
    path: PathBuf,
    saved: Map<String, Value>,
}

impl Settings {
    /// A missing file means defaults. A broken one is set aside as settings.broken.json, never overwritten unread.
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let saved = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(Value::Object(m)) => m,
                _ => {
                    let _ = fs::rename(&path, path.with_extension("broken.json"));
                    Map::new()
                }
            },
            Err(_) => Map::new(),
        };
        Self { path, saved }
    }

    /// The watcher's defaults with the saved values over them.
    pub fn of(&self, id: &str, defaults: &Value) -> Value {
        let mut out = defaults.clone();
        if let (Some(out), Some(Value::Object(saved))) = (out.as_object_mut(), self.saved.get(id)) {
            for (k, v) in out.iter_mut() {
                if let Some(s) = saved.get(k).filter(|s| same_type(s, v)) {
                    *v = s.clone();
                }
            }
        }
        out
    }

    pub fn set(&mut self, id: &str, defaults: &Value, key: &str, value: Value) -> Result<(), String> {
        match defaults.get(key) {
            Some(d) if same_type(d, &value) => {}
            _ => return Err(format!("{id} has no setting {key} that takes {value}")),
        }
        self.saved.insert("v".into(), json!(1));
        let entry = self.saved.entry(id).or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        entry[key] = value;
        self.write().map_err(|e| e.to_string())
    }

    fn write(&self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&self.saved)?)?;
        fs::rename(tmp, &self.path)
    }
}

fn same_type(a: &Value, b: &Value) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}
