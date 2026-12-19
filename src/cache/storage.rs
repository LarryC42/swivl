use crate::model::{sort_available_entries, AppEntry, UserConfig};
use std::fs;
use std::path::PathBuf;

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("swivl").join("config.json"))
}

fn index_cache_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("swivl").join("index_cache.json"))
}

pub fn load_config() -> UserConfig {
    let Some(path) = config_path() else {
        return UserConfig::default();
    };
    let Ok(data) = fs::read_to_string(&path) else {
        return UserConfig::default();
    };
    serde_json::from_str(&data).unwrap_or_default()
}

pub fn save_config(cfg: &UserConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(&path, json);
    }
}

pub fn load_index_cache(cfg: &UserConfig) -> Vec<AppEntry> {
    let Some(path) = index_cache_path() else {
        return Vec::new();
    };
    let Ok(data) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut items: Vec<AppEntry> = serde_json::from_str(&data).unwrap_or_default();
    items.retain(|e| {
        e.id.starts_with("winx:")
            || e.id.starts_with("cpl:")
            || e.path.to_string_lossy().starts_with("ms-settings:")
            || e.path.is_file()
    });
    let mut seen = std::collections::HashSet::new();
    items.retain(|e| seen.insert(e.id.clone()));
    for item in &mut items {
        item.aliases = cfg.aliases.get(&item.id).cloned().unwrap_or_default();
        item.pinned = cfg.pinned.contains(&item.id);
        if let Some(u) = cfg.usage.get(&item.id) {
            item.use_count = u.count;
            item.last_used = u.last_used;
        }
    }
    sort_available_entries(&mut items);
    items
}

pub fn save_index_cache(items: &[AppEntry]) {
    let Some(path) = index_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(items) {
        let _ = fs::write(&path, json);
    }
}

pub fn clear_index_cache() {
    if let Some(path) = index_cache_path() {
        let _ = fs::remove_file(path);
    }
}
