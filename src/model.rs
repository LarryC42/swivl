use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Available,
    Running,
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
}

impl ItemKind {
    pub fn badge_label(&self) -> Option<&'static str> {
        match self {
            ItemKind::ScriptCmd => Some("CMD"),
            ItemKind::ScriptBat => Some("BAT"),
            ItemKind::ScriptPs1 => Some("PS1"),
            ItemKind::ControlPanel => Some("CPL"),
            ItemKind::WinXLocation => Some("WIN+X"),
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
    #[serde(default)]
    pub use_count: u32,
    #[serde(default)]
    pub last_used: u64,
}

pub fn source_priority(source: &str) -> u8 {
    match source {
        "Pinned Start Menu" => 0,
        "Taskbar" => 1,
        "Desktop" | "Public Desktop" => 2,
        "Start Menu" => 3,
        "Win+X" | "Control Panel" => 4,
        "PATH" => 5,
        _ => 6,
    }
}

pub fn sort_available_entries(entries: &mut [AppEntry]) {
    entries.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.use_count.cmp(&a.use_count))
            .then_with(|| b.last_used.cmp(&a.last_used))
            .then_with(|| source_priority(&a.source).cmp(&source_priority(&b.source)))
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
}
