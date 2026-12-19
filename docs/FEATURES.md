# Swivl — Feature Specification

## 1. Global & Shared Features
- **Two Primary Views**:
  - **Available (Run)**
  - **Running (Task Switcher & Virtual Desktops)**
- **Instant View Switching**: Press `Tab` at any time to toggle between Available and Running views.
- **Virtualized Filtered Lists**: Both views use virtualized scrolling with crafted, high-performance cards and cached icons/thumbnails.
- **Shutdown Hotkey**: Clearly labeled on *both* the Available and Running screens for immediate access to power options.

---

## 2. Available (Run) View
- **Unified, Deduplicated Discovery**:
  - Desktop shortcuts & items
  - Taskbar pinned items
  - Start Menu entries (User & All Users)
  - Executables from System `PATH` and User `PATH`
- **Supported Target Types**:
  - `.exe`, `.com` (with automatic **Console** badge if the binary targets the Windows Console subsystem)
  - `.cmd`, `.bat`, `.ps1` scripts (displayed with appropriate script icons/badges)
- **Multiple Aliases**:
  - Users can assign one or more custom aliases to any available item (e.g., `term`, `wt`, `shell` for Windows Terminal) for instant search matching.
- **Favoriting / Pinning**:
  - Pin/favorite items so they float to the top or appear in a dedicated pinned section.
- **Windows+X (Power User) Locations**:
  - Direct navigation/launching of Win+X destinations (e.g., Device Manager, Disk Management, Event Viewer, Task Manager, Terminal, Settings, Network Connections).
- **Control Panel & Applets**:
  - Navigate to Control Panel and launch individual Control Panel applets (`.cpl` / canonical names) directly.

---

## 3. Running View (Task Switcher & Virtual Desktops)
- **MRU Ordering**:
  - Running applications are ordered by Most Recently Used (MRU), making `Tab` + `Enter` an instant Alt-Tab replacement.
- **Custom Window Naming**:
  - Allow users to assign custom names/labels to running windows (e.g., naming a specific terminal or browser window) for easier identification.
- **Close Applications**:
  - Close running apps directly from their card (button click or keyboard shortcut).
- **Virtual Desktop Integration**:
  - **Per-Card Desktop Indicator**: Each running app card displays which virtual desktop it resides on (if available).
  - **Virtual Desktop Strip with Thumbnails**: Displays available virtual desktops with thumbnails and allows switching between them with a click or hotkey.

---

## 4. Shutdown / Power Menu
- **Accessible Anywhere**: Triggered via the labeled hotkey shown on both Available and Running screens.
- **Power Actions**:
  - **Shut down**
  - **Restart**
  - **Sign out**
  - **Update and shut down** (when Windows Update pending)
  - **Update and restart** (when Windows Update pending)
