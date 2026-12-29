# Swivl — Technical Architecture

## Technology Stack
- **Language**: Rust (2021/2024 edition)
- **GUI Framework**: `egui` + `eframe` (hardware-accelerated via `wgpu` or `glow`)
- **Shared Kit**: `LarryC42/kit` (where applicable for shared `egui` components, theming, and utilities)
- **Windows Integration**: `windows` crate (Win32 + COM APIs)
- **Concurrency**: `std::thread` / `tokio` (lightweight) + `crossbeam-channel` / `std::sync::mpsc` for background indexing, icon extraction, and thumbnail capture

## Module Layout
```text
src/
├── main.rs                 # Entry point, eframe setup, global hotkey registration
├── app.rs                  # SwivlApp state, Tab view switching, keyboard routing
├── share.rs                # Send to…, receiving and Send back (kit-handoff), all file work on threads
├── ui/
│   ├── mod.rs
│   ├── available_view.rs   # Virtualized Available (Run) card list
│   ├── running_view.rs     # Virtualized Running (Task Switcher) + Virtual Desktop strip
│   ├── card.rs             # Reusable high-craft card renderer + badge system
│   └── power_modal.rs      # Shutdown / Restart / Sign out / Update options overlay
├── indexer/
│   ├── mod.rs              # Background application & script discovery
│   ├── sources.rs          # Desktop, Taskbar, Start Menu (.lnk), PATH (.exe, .com, .cmd, .bat, .ps1)
│   ├── control_panel.rs    # Control Panel & Win+X (Power User) locations
│   └── pe_inspect.rs       # PE header inspection for Console vs GUI subsystem detection
├── windows_os/
│   ├── mod.rs
│   ├── tasks.rs            # EnumWindows, MRU tracking, focus/switch, close (WM_CLOSE)
│   ├── virtual_desktop.rs  # IVirtualDesktopManager / COM desktop enumeration & switching
│   ├── thumbnails.rs       # DWM / DXGI thumbnail capture for virtual desktops
│   └── power.rs            # InitiateSystemShutdownEx, ExitWindowsEx, Windows Update pending check
└── cache/
    ├── mod.rs
    ├── icons.rs            # Async icon extraction (SHGetFileInfo / ExtractIconEx) -> egui::TextureHandle
    └── storage.rs          # Persistent JSON/TOML config: aliases, favorites/pins, custom window names
```

## Key Subsystems & Performance Strategy

### 1. Virtualized Filtered Lists
- Filtering runs incrementally on the indexed `Vec<AppEntry>` / `Vec<RunningEntry>` using a fast fuzzy/substring matcher, producing a `Vec<usize>` of matching indices.
- `egui::ScrollArea::vertical().show_rows(ui, card_height, filtered.len(), |ui, row_range| { ... })` ensures only visible cards are laid out and painted each frame.

### 2. Icon & Card Caching
- Icons are extracted off-thread via `SHGetFileInfoW` / `PrivateExtractIconsW` into RGBA buffers, then uploaded once to GPU textures (`ctx.load_texture(...)`) and keyed by `(path, icon_index)`.
- Script types (`.cmd`, `.bat`, `.ps1`) map to dedicated vector/rasterized badge textures.
- Card layout metrics and pre-computed display strings avoid per-frame allocations.

### 3. Console Subsystem Detection
- For `.exe` and `.com` files, `pe_inspect.rs` reads the PE Optional Header `Subsystem` field (`IMAGE_SUBSYSTEM_WINDOWS_CUI` = 3 vs `IMAGE_SUBSYSTEM_WINDOWS_GUI` = 2) asynchronously during indexing, attaching a `is_console: bool` flag for the **Console** badge.

### 4. Virtual Desktops & Thumbnails
- Uses Windows COM Virtual Desktop interfaces (`IVirtualDesktopManager` and undocumented/version-aware `IVirtualDesktopManagerInternal` where supported) to:
  - Query which virtual desktop a window belongs to.
  - Enumerate available virtual desktops and switch between them.
- Desktop thumbnails are captured/cached via DWM/DXGI and refreshed on view open or desktop switch.

### 5. Power & Update Options
- Queries Windows Update RebootRequired registry/COM state (`WUApi` / `Component Based Servicing\RebootPending`) to surface **Update and shut down** / **Update and restart** alongside standard **Shut down**, **Restart**, and **Sign out**.
