//! Programs that Windows starts by itself: its startup list, and services set to automatic.
use std::collections::HashSet;
use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
const AUTOMATIC: u32 = 2;
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// Every program a command names, without folder and .exe, in small letters.
fn programs(command: &str) -> Vec<String> {
    let low = command.to_lowercase();
    let mut out = vec![];
    for piece in low.split(['\\', '/', '"']) {
        for (end, _) in piece.match_indices(".exe") {
            out.push(piece[..end].trim().to_string());
            out.extend(piece[..end].split(' ').next_back().map(String::from));
        }
    }
    out
}

pub fn names() -> HashSet<String> {
    let mut out = HashSet::new();
    for (root, key, list) in [(HKEY_CURRENT_USER, RUN, "Run"), (HKEY_LOCAL_MACHINE, RUN, "Run"), (HKEY_LOCAL_MACHINE, RUN32, "Run32")] {
        let root = RegKey::predef(root);
        let Ok(run) = root.open_subkey(key) else { continue };
        let approved = root.open_subkey(format!(r"{APPROVED}\{list}")).ok();
        for (name, value) in run.enum_values().flatten() {
            // The first byte is odd once it is switched off in Settings or Task Manager.
            let off = approved.as_ref().and_then(|k| k.get_raw_value(&name).ok()).is_some_and(|v| v.bytes.first().is_some_and(|b| b & 1 == 1));
            if !off { out.extend(programs(&value.to_string())) }
        }
    }
    if let Ok(all) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(SERVICES) {
        for s in all.enum_keys().flatten().filter_map(|n| all.open_subkey(n).ok()) {
            if s.get_value::<u32, _>("Start").is_ok_and(|v| v == AUTOMATIC) {
                out.extend(s.get_value::<String, _>("ImagePath").map(|c| programs(&c)).unwrap_or_default());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_the_program_in_a_command() {
        let has = |c: &str, n: &str| super::programs(c).iter().any(|p| p == n);
        assert!(has(r#""C:\Program Files\Unity Hub\Unity Hub.exe" --hidden"#, "unity hub"));
        assert!(has(r"C:\Users\x\Discord\Update.exe --processStart Discord.exe", "discord"));
        assert!(!has("rundll32 something", "something"));
    }
}
