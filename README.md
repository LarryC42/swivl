# Swivl

**A fast, keyboard-first launcher for Windows.** Swivl replaces the Start Menu search, the Run dialog, the Alt+Tab switcher, a virtual desktop manager and the power menu with one window you summon with a single shortcut.

Built in Rust with [egui](https://github.com/emilk/egui), it runs on Windows 10 and 11.

![Apps view with a review of suggested clutter](docs/screenshots/apps-review.png)

## Features

- **Launch anything.** Start Menu shortcuts, Windows (Store) apps, Control Panel applets, PATH commands, scripts and common folders are all in one searchable list.
- **Find by meaning, not just name.** Search matches names, aliases, descriptions and window titles. An exact match always comes first and is selected.
- **Windows at a glance.** Switch between open windows, rename them, or close them without touching the mouse.
- **Clean up the clutter.** Hide apps you never launch. Swivl suggests the usual filler (uninstallers, readmes, licenses, help links) and waits for you to review it.
- **Power menu.** Shut down, restart, sign out, or install updates first — one keypress away.
- **Real icons and real descriptions.** Icons are extracted at full resolution and cached. Descriptions come from the program's own version information.

![Search results for "terminal", including Windows apps](docs/screenshots/search.png)

![Open windows, ready to switch to](docs/screenshots/windows.png)

## Keyboard

Everything is reachable without the mouse.

| Key | Action |
| --- | --- |
| `Ctrl` + `Win` | Summon Swivl |
| `Tab` | Switch between Apps and Windows |
| `↑` / `↓`, `PgUp` / `PgDn` | Move the selection |
| `Enter` | Open or switch to the selected item |
| `Ctrl` + `P` | Pin or unpin |
| `Ctrl` + `E` | Edit app title, description and launch parameters |
| `Ctrl` + `H` | Hide the selected app |
| `Ctrl` + `Shift` + `H` | Show hidden apps (`Enter` restores, `Esc` returns) |
| `Ctrl` + `Del` | Delete the selected app entry or close the selected window |
| `F2` | Set launch aliases or rename a window |
| `F5` | Scan & Reset options (Apps) or refresh open windows (Running) |
| `F12` | Power menu |
| `F1` | About and credits |
| `Esc` | Clear the search, go back, or hide to the tray |

## Hidden apps

Hide anything you don't want in the Apps list with `Ctrl` + `H`. Hidden apps stay out of search until you restore them.

![Hidden apps view](docs/screenshots/hidden.png)

Swivl also looks for clutter and marks the eye button with a dot. In the Hidden view, **Review** walks through the suggestions one at a time: `Enter` hides one, `Ctrl` + `K` keeps one, and `Ctrl` + `Enter` hides the rest. Nothing is hidden without your say-so.

## Power menu

![Power menu with Shut down selected](docs/screenshots/power.png)

The selected action swells into a lit card in its own colour, with a short description of what will happen.

## About and credits

![About box](docs/screenshots/about.png)

`F1` opens the About box. `Ctrl` + `L` starts the credits, a scrolling roll of everyone the app is built on. Select any package to read its license.

![Credits roll](docs/screenshots/credits.png)

![Third-party license reader](docs/screenshots/licenses.png)

## Building

You need Windows 10 or 11 and a recent stable [Rust toolchain](https://rustup.rs).

```powershell
cargo build --release
```

Or run `build.cmd`, which builds the release and copies `swivl.exe` to the project root.

Run the tests and lints with:

```powershell
cargo test
cargo clippy --all-targets
```

## Project layout

- `src/` — application code: UI (`src/ui`), Windows integration (`src/windows_os`), indexing, icon caching, and configuration.
- `docs/DESIGN.md` — visual design and interaction notes.
- `docs/ARCHITECTURE.md` — threading model, Win32 integration and caching.
- `docs/FEATURES.md` — full feature specification.

## Notes

- Swivl keeps its configuration (aliases, pins, hidden apps) in `%APPDATA%\swivl\config.json`.
- Only one copy runs at a time. Starting it again brings the running copy forward.
- Screenshots were taken on Windows 11.
