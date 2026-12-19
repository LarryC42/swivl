use crate::model::UserConfig;
use std::fs;
use std::path::PathBuf;

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("swivl").join("config.json"))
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
