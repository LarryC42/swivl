# Swivl — Feature Specification

## 1. Global & Shared Features
- **Two Primary Views**:
  - **Available (Run)**
  - **Running (Task Switcher & Virtual Desktops)**
- **Instant View Switching**: Press `Tab` at any time to toggle between Available and Running views.
- **Virtualized Filtered Lists**: Both views use virtualized scrolling with crafted, high-performance cards and cached icons/thumbnails.
- **Shutdown Hotkey**: Clearly labeled on *both* the Available and Running screens for immediate access to power options.

---

- **Single Instance**: Only one Swivl runs at a time. Launching it again brings the running one forward and exits. (Debug builds use a separate identity so a development copy can run beside the installed one.)
- **Escape**: Clears the search; with an empty search it hides Swivl to the tray.
- **Power Dialog**: Options are cards in the app's own glass style. The selected one swells into a lit hero in its own colour with a description and an `Enter` key; the others stay dark and show their number key.

- **Hiding Apps** (the Hidden view replaces the Apps / Windows switch with an amber "Hidden apps" badge; click it or press `Esc` to return to Apps):
  - `Ctrl+H` (or the eye button on a card) hides the selected app from the Apps list and from search. Hidden ids persist in `config.json`.
  - `Ctrl+Shift+H` (or the eye button beside About) opens the Hidden view: `Enter` restores the selected app, `Esc` returns to Apps.
  - **Suggestions**: Swivl spots likely clutter (uninstallers, readmes, licenses, help files, website links, and command-line tools found on PATH or under the Windows folder such as `xcopy`, `robocopy`, `git`, `pip` or the Windows system services) and marks the eye button with a gold dot. Nothing is hidden automatically. In the Hidden view a banner offers **Review** (`Ctrl+R`), **Hide all** (`Ctrl+Enter`) and **Keep all**. In review, `Enter` hides one, `Ctrl+K` keeps one, `Ctrl+Enter` hides all that remain, `Esc` goes back. Kept or restored apps are never suggested again.
- **Windows (Store / MSIX) Apps**: Packaged apps have no shortcut files, so they are read from the shell's Applications folder (Settings, Calculator, Terminal, …) and launched through it.
- **App Execution Aliases**: Stubs such as `wt`, `winget` or `python` in `WindowsApps` take their description and artwork from the packaged app they start (`wt` shows as Windows Terminal).
- **Send to… (`Ctrl+S`)**: Sends the selected app's icon or details, all apps, or the open windows to another program that takes that format. Also in the menu around a card and in Settings → Library.
- **Receiving**: A table or text from another program that names programs by full local path opens in the same view as a folder's finds; nothing is added until chosen, and network paths are ignored. **Send back** returns it unchanged. Works while Swivl hides in the tray, and through `--handoff <id>`.
- **Refresh (`F5`)**: Rescans apps on a background thread; the current list stays usable and the footer shows "Refreshing apps…" until the new list swaps in.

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
  - Navigate to Control Panel and launch individual Control Panel applets (`.cpl` / canonical names) directly. Applets are listed under their real names (e.g., "Programs and Features" rather than `appwiz`).
- **Common Windows Locations**:
  - Home, Desktop, Documents, Downloads, Pictures, Music, Videos, AppData (Roaming/Local), Temp, Startup, Start Menu Programs, Public, Program Files, ProgramData, Windows and each drive are indexed as `FOLDER` entries.
  - They open in **dirtle** (`dirtle.exe <folder>`, found on `PATH` or in `~/.local/bin`); without dirtle they open in File Explorer.
- **Exact Matches Lead**:
  - When the query equals an item's name or one of its aliases (ignoring case), that item is listed first and selected, ahead of usage order. The same holds for window titles and custom window names in the Running view.
- **Descriptions**:
  - Every entry carries a one-line description taken from its shortcut comment, the program's version resource, or a `<name>.description` file beside the executable. Search matches descriptions as well as names and aliases.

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

### Window Titles
- A window whose title is only a program path (e.g. `C:\WINDOWS\System32\cmd.exe`) is shown by the program's name (`Cmd`).

## 4. Shutdown / Power Menu
- **Accessible Anywhere**: Triggered via the labeled hotkey shown on both Available and Running screens.
- **Power Actions**:
  - **Shut down**
  - **Restart**
  - **Sign out**
  - **Update and shut down** (when Windows Update pending)
  - **Update and restart** (when Windows Update pending)

## 5. About & Credits
- **About (`F1`)**: Live 3D hero, version, author credit, live counts and the keyboard map.
- **Credits (`Ctrl+L`)**: A film-style credit roll: Swivl, its author (Larry Charlton, with AI assistance), then every open-source package in the build. `Space` pauses, the wheel, drag or `Up`/`Down` scrub, and selecting a package opens its full license text. `Esc` steps back one level.
- License data is embedded from `src/ui/notices.json` (regenerate with `tools/notices.py` after `Cargo.lock` changes).
