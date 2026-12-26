//! Names people know, for processes whose file name isn't one.
const KNOWN: &[(&str, &str)] = &[
    ("dwm", "Windows desktop"),
    ("svchost", "Windows services"),
    ("explorer", "File Explorer"),
    ("searchhost", "Windows Search"),
    ("searchindexer", "Windows Search indexing"),
    ("msmpeng", "Windows Defender"),
    ("msedge", "Edge"),
    ("msedgewebview2", "Edge WebView"),
    ("firefox", "Firefox"),
    ("steamwebhelper", "Steam"),
    ("mbamservice", "Malwarebytes"),
    ("asus_framework", "Armoury Crate"),
    ("armourycrate", "Armoury Crate"),
    ("armourysocketserver", "Armoury Crate"),
    ("armourycratecontrolinterface", "Armoury Crate"),
    ("sqlservr", "SQL Server"),
    ("copilotapp", "Copilot"),
    ("tailrc", "TailRC"),
    ("code", "VS Code"),
    ("devenv", "Visual Studio"),
    ("winword", "Word"),
    ("powerpnt", "PowerPoint"),
    ("ms-teams", "Teams"),
    ("node", "Node"),
    ("powershell", "PowerShell"),
    ("pwsh", "PowerShell"),
    ("cmd", "Command Prompt"),
    ("mscorsvw", ".NET optimizer"),
    ("armourycrate.service", "Armoury Crate"),
    ("armourycrate.usersessionhelper", "Armoury Crate"),
    ("lightingservice", "ASUS lighting service"),
    ("amdadlxserv", "AMD display service"),
    ("idman", "Internet Download Manager"),
];

pub fn friendly(name: &str) -> String {
    let low = name.to_lowercase();
    if let Some((_, nice)) = KNOWN.iter().find(|(k, _)| *k == low) {
        return nice.to_string();
    }
    if low.starts_with("powertoys.") {
        return "PowerToys".to_string();
    }
    if name != low {
        return name.to_string(); // it already has capitals: Discord, Spotify
    }
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
