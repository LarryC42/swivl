use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Available,
    Running,
    /// Apps the user has tucked away, listed so they can be restored.
    Hidden,
    /// Clutter suggestions, reviewed one by one before hiding.
    Suggested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Executable,
    ScriptCmd,
    ScriptBat,
    ScriptPs1,
    Shortcut,
    ControlPanel,
    WinXLocation,
    Location,
}

impl ItemKind {
    pub fn badge_label(&self) -> Option<&'static str> {
        match self {
            ItemKind::ScriptCmd => Some("CMD"),
            ItemKind::ScriptBat => Some("BAT"),
            ItemKind::ScriptPs1 => Some("PS1"),
            ItemKind::ControlPanel => Some("CPL"),
            ItemKind::WinXLocation => Some("WIN+X"),
            ItemKind::Location => Some("FOLDER"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub args: Option<String>,
    pub working_dir: Option<PathBuf>,
    pub source: String,
    pub kind: ItemKind,
    pub is_console: bool,
    pub aliases: Vec<String>,
    pub pinned: bool,
    /// What the item is, in words: shortcut comment, version info or a sidecar note.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub use_count: u32,
    #[serde(default)]
    pub last_used: u64,
}

pub fn source_priority(source: &str) -> u8 {
    match source {
        "Taskbar" => 0,
        "Pinned Start Menu" => 1,
        "Desktop" | "Public Desktop" => 2,
        "Start Menu" | "Windows apps" => 3,
        "Win+X" | "Control Panel" | "Locations" => 4,
        "PATH" => 5,
        _ => 6,
    }
}

pub fn sort_available_entries(entries: &mut [AppEntry]) {
    entries.sort_by(|a, b| {
        b.use_count
            .cmp(&a.use_count)
            .then_with(|| b.last_used.cmp(&a.last_used))
            .then_with(|| source_priority(&a.source).cmp(&source_priority(&b.source)))
            .then_with(|| b.pinned.cmp(&a.pinned))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

#[derive(Debug, Clone)]
pub struct RunningEntry {
    pub hwnd: isize,
    #[allow(dead_code)]
    pub pid: u32,
    pub title: String,
    pub custom_name: Option<String>,
    pub exe_path: Option<PathBuf>,
    pub exe_name: String,
    /// Friendly name of the owning program, e.g. "Windows Terminal".
    pub app_name: String,
    pub desktop_index: Option<usize>,
    pub desktop_name: Option<String>,
    pub mru_rank: usize,
}

#[derive(Debug, Clone)]
pub struct VirtualDesktopInfo {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub is_current: bool,
    pub window_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageStats {
    pub count: u32,
    pub last_used: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserConfig {
    pub aliases: HashMap<String, Vec<String>>,
    pub pinned: Vec<String>,
    pub window_names: HashMap<String, String>,
    #[serde(default)]
    pub usage: HashMap<String, UsageStats>,
    /// Ids of apps kept out of the Apps list.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// Ids the user chose to keep, so they are never suggested for hiding again.
    #[serde(default)]
    pub keep: Vec<String>,
}

/// Start Menu filler nobody launches on purpose: uninstallers, readmes,
/// licenses, help files and links to websites.
pub fn looks_like_clutter(item: &AppEntry) -> bool {
    if !matches!(item.kind, ItemKind::Executable | ItemKind::Shortcut) {
        return false;
    }
    let name = item.name.to_lowercase();
    let phrases = [
        "uninstall", "uninst", "readme", "read me", "license", "licence", "eula",
        "release notes", "changelog", "change log", "what's new", "whats new",
        "documentation", "user guide", "user manual", "website", "web site",
        "home page", "homepage", "on the web", "report a ", "send feedback",
    ];
    let words = ["help", "faq", "manual", "manuals", "docs", "credits"];
    let document = item.path.extension().is_some_and(|e| {
        ["url", "txt", "htm", "html", "chm", "pdf", "rtf", "md"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    });
    document
        || phrases.iter().any(|p| name.contains(p))
        || name
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| words.contains(&w))
}

#[test]
fn clutter_is_recognised_without_catching_real_apps() {
    let entry = |name: &str, path: &str, kind| AppEntry {
        id: String::new(),
        name: name.into(),
        description: String::new(),
        path: path.into(),
        args: None,
        working_dir: None,
        source: String::new(),
        kind,
        is_console: false,
        aliases: Vec::new(),
        pinned: false,
        use_count: 0,
        last_used: 0,
    };
    let exe = ItemKind::Executable;
    for (name, path) in [
        ("Uninstall Foo", "C:\\foo\\unins000.exe"),
        ("Foo README", "C:\\foo\\notepad.exe"),
        ("Foo License", "C:\\foo\\license.rtf"),
        ("AIDA64 Extreme Documentation", "C:\\a\\aida64help.url"),
        ("Python 3.12 Manuals (64-bit)", "C:\\p\\python.exe"),
        ("Foo Help", "C:\\foo\\hh.exe"),
    ] {
        assert!(looks_like_clutter(&entry(name, path, exe)), "{name}");
    }
    for (name, path) in [
        ("Google Chrome", "C:\\g\\chrome.exe"),
        ("HelpNDoc", "C:\\h\\hnd.exe"),
        ("dirtle", "C:\\b\\dirtle.exe"),
        ("Character Map", "C:\\w\\charmap.exe"),
    ] {
        assert!(!looks_like_clutter(&entry(name, path, exe)), "{name}");
    }
    assert!(!looks_like_clutter(&entry("Help", "C:\\x", ItemKind::Location)));
}
