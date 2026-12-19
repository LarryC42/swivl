use crate::model::{sort_available_entries, AppEntry, ItemKind, UserConfig};
use crate::windows_os::lnk::resolve_lnk;
use crate::windows_os::pe_inspect::is_console_executable;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn build_available_index(cfg: &UserConfig) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    // 1. Taskbar Pinned
    if let Some(appdata) = dirs::data_dir() {
        let taskbar = appdata
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar");
        scan_folder(&taskbar, "Taskbar", 2, &mut entries, &mut seen, cfg);
    }

    // 2. Pinned Start Menu (classic/pinned shortcuts if present)
    if let Some(appdata) = dirs::data_dir() {
        let pinned_sm = appdata
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("StartMenu");
        scan_folder(&pinned_sm, "Pinned Start Menu", 2, &mut entries, &mut seen, cfg);
    }

    // 3. Desktop (User & Public)
    if let Some(desktop) = dirs::desktop_dir() {
        scan_folder(&desktop, "Desktop", 2, &mut entries, &mut seen, cfg);
    }
    if let Ok(public) = env::var("PUBLIC") {
        scan_folder(
            &PathBuf::from(public).join("Desktop"),
            "Public Desktop",
            2,
            &mut entries,
            &mut seen,
            cfg,
        );
    }

    // 4. Start Menu (User & All Users)
    if let Some(appdata) = dirs::data_dir() {
        let user_sm = appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        scan_folder(&user_sm, "Start Menu", 4, &mut entries, &mut seen, cfg);
    }
    if let Ok(prog_data) = env::var("ProgramData") {
        let common_sm = PathBuf::from(prog_data)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        scan_folder(&common_sm, "Start Menu", 4, &mut entries, &mut seen, cfg);
    }

    // 5. Control Panel & Win+X Locations
    add_winx_entries(&mut entries, &mut seen, cfg);
    add_control_panel_entries(&mut entries, &mut seen, cfg);

    // 6. System & User PATH
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            scan_folder(&dir, "PATH", 1, &mut entries, &mut seen, cfg);
        }
    }

    // Apply persisted usage stats & sort: pinned -> frequency -> MRU -> alphabetical
    for item in &mut entries {
        if let Some(u) = cfg.usage.get(&item.id) {
            item.use_count = u.count;
            item.last_used = u.last_used;
        }
    }
    sort_available_entries(&mut entries);

    entries
}

fn scan_folder(
    dir: &Path,
    source: &'static str,
    max_depth: usize,
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    if !dir.is_dir() {
        return;
    }

    for entry in WalkDir::new(dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_lower = ext.to_ascii_lowercase();
        let (resolved_path, args, working_dir, kind) = if ext_lower == "lnk" {
            if let Some(res) = resolve_lnk(path) {
                let target_ext = res
                    .target
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .unwrap_or_default();
                let k = match target_ext.as_str() {
                    "exe" | "com" => ItemKind::Executable,
                    "cmd" => ItemKind::ScriptCmd,
                    "bat" => ItemKind::ScriptBat,
                    "ps1" => ItemKind::ScriptPs1,
                    _ => ItemKind::Shortcut,
                };
                (res.target, res.args, res.working_dir, k)
            } else {
                (path.to_path_buf(), None, path.parent().map(|p| p.to_path_buf()), ItemKind::Shortcut)
            }
        } else {
            let k = match ext_lower.as_str() {
                "exe" | "com" => ItemKind::Executable,
                "cmd" => ItemKind::ScriptCmd,
                "bat" => ItemKind::ScriptBat,
                "ps1" => ItemKind::ScriptPs1,
                _ => continue,
            };
            (path.to_path_buf(), None, path.parent().map(|p| p.to_path_buf()), k)
        };

        let norm_args = args.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        let id = format!("{}|{}", resolved_path.to_string_lossy().to_lowercase(), norm_args);
        if !seen.insert(id.clone()) {
            continue;
        }

        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string();

        let is_console = match kind {
            ItemKind::Executable => is_console_executable(&resolved_path),
            ItemKind::ScriptCmd | ItemKind::ScriptBat | ItemKind::ScriptPs1 => true,
            _ => false,
        };

        let aliases = cfg.aliases.get(&id).cloned().unwrap_or_default();
        let pinned = cfg.pinned.contains(&id);

        entries.push(AppEntry {
            id,
            name,
            path: resolved_path,
            args,
            working_dir,
            source: source.to_string(),
            kind,
            is_console,
            aliases,
            pinned,
            use_count: 0,
            last_used: 0,
        });
    }
}

fn add_control_panel_entries(
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    let sys32 = PathBuf::from(env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("System32");

    let control_exe = sys32.join("control.exe");
    if control_exe.exists() {
        let id = "cpl:control_panel".to_string();
        if seen.insert(id.clone()) {
            entries.push(AppEntry {
                id: id.clone(),
                name: "Control Panel".to_string(),
                path: control_exe.clone(),
                args: None,
                working_dir: None,
                source: "Control Panel".to_string(),
                kind: ItemKind::ControlPanel,
                is_console: false,
                aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
                pinned: cfg.pinned.contains(&id),
                use_count: 0,
                last_used: 0,
            });
        }
    }

    if let Ok(read_dir) = fs::read_dir(&sys32) {
        for item in read_dir.flatten() {
            let path = item.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("cpl"))
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Applet");
                let id = format!("cpl:{}", stem.to_lowercase());
                if !seen.insert(id.clone()) {
                    continue;
                }
                entries.push(AppEntry {
                    id: id.clone(),
                    name: format!("Control Panel: {stem}"),
                    path: control_exe.clone(),
                    args: Some(path.to_string_lossy().to_string()),
                    working_dir: None,
                    source: "Control Panel".to_string(),
                    kind: ItemKind::ControlPanel,
                    is_console: false,
                    aliases: cfg.aliases.get(&id).cloned().unwrap_or_default(),
                    pinned: cfg.pinned.contains(&id),
                    use_count: 0,
                    last_used: 0,
                });
            }
        }
    }
}

fn add_winx_entries(
    entries: &mut Vec<AppEntry>,
    seen: &mut HashSet<String>,
    cfg: &UserConfig,
) {
    let winx_items: &[(&str, &str, &str)] = &[
        ("winx:devmgmt", "Device Manager (Win+X)", "mmc.exe devmgmt.msc"),
        ("winx:diskmgmt", "Disk Management (Win+X)", "mmc.exe diskmgmt.msc"),
        ("winx:eventvwr", "Event Viewer (Win+X)", "mmc.exe eventvwr.msc"),
        ("winx:taskmgr", "Task Manager (Win+X)", "taskmgr.exe"),
        ("winx:compmgmt", "Computer Management (Win+X)", "mmc.exe compmgmt.msc"),
        ("winx:settings", "Windows Settings (Win+X)", "ms-settings:"),
        ("winx:terminal", "Windows Terminal (Win+X)", "wt.exe"),
        ("winx:powershell", "PowerShell (Win+X)", "powershell.exe"),
        ("winx:netconn", "Network Connections (Win+X)", "ncpa.cpl"),
    ];

    for (id, name, cmd) in winx_items {
        let id_str = (*id).to_string();
        if !seen.insert(id_str.clone()) {
            continue;
        }
        let mut parts = cmd.splitn(2, ' ');
        let exe = parts.next().unwrap_or(cmd);
        let args = parts.next().map(|s| s.to_string());
        entries.push(AppEntry {
            id: id_str.clone(),
            name: (*name).to_string(),
            path: PathBuf::from(exe),
            args,
            working_dir: None,
            source: "Win+X".to_string(),
            kind: ItemKind::WinXLocation,
            is_console: exe.eq_ignore_ascii_case("powershell.exe"),
            aliases: cfg.aliases.get(&id_str).cloned().unwrap_or_default(),
            pinned: cfg.pinned.contains(&id_str),
            use_count: 0,
            last_used: 0,
        });
    }
}
