# Swivl

**A fast, keyboard-first launcher for Windows.** Swivl replaces the Start Menu search, the Run dialog, the Alt+Tab switcher, a virtual desktop manager and the power menu with one window you summon with a single shortcut.

Built in Rust with [egui](https://github.com/emilk/egui), it runs on Windows 10 and 11.

![Swivl with the Globe layout](docs/screenshots/layout-globe.png)

## Features

- **Launch anything.** Start Menu shortcuts, Windows (Store) apps, Control Panel applets, PATH commands, scripts and common folders are all in one searchable list.
- **Find by meaning, not just name.** Search matches names, aliases, descriptions and window titles. An exact match always comes first and is selected.
- **Windows at a glance.** Switch between open windows, rename them, or close them without touching the mouse.
- **Clean up the clutter.** Hide apps you never launch. Swivl suggests the usual filler (uninstallers, readmes, licenses, help links) and waits for you to review it.
- **Power menu.** Shut down, restart, sign out, or install updates first — one keypress away.
- **Nine layouts, twelve colour schemes.** Show your apps and windows as a swinging deck, a glass drum, a globe, a film loop or a stadium, in the colours you like.
- **Real icons and real descriptions.** Icons are extracted at full resolution and cached. Descriptions come from the program's own version information.

![Search results for "wind": apps, Control Panel items, folders and commands](docs/screenshots/search.png)

![Open windows, ready to switch to](docs/screenshots/windows.png)

## Layouts

Nine ways to lay out the same list, for apps and open windows alike. Pick one in Settings (`Ctrl` + `,`) under **Layout**. No layout has an end: the last item is followed by the first, and the mouse wheel and arrow keys always move the selection.

| | | |
| :---: | :---: | :---: |
| ![Focus Deck](docs/screenshots/layout-focus-deck.png) **Focus Deck**<br>Planks on a rope swing | ![Glass Drum](docs/screenshots/layout-glass-drum.png) **Glass Drum**<br>Cards round a turning cylinder | ![Octagons](docs/screenshots/layout-octagons.png) **Octagons**<br>Tiles and glass pegs on a drum |
| ![Honeycomb](docs/screenshots/layout-honeycomb.png) **Honeycomb**<br>A comb wrapped round a drum | ![Bubbles](docs/screenshots/layout-bubbles.png) **Bubbles**<br>Adrift around your pick | ![Globe](docs/screenshots/layout-globe.png) **Globe**<br>Tiles on a glass sphere |
| ![Film Loop](docs/screenshots/layout-film-loop.png) **Film Loop**<br>Frames on an endless strip | ![Dial](docs/screenshots/layout-dial.png) **Dial**<br>Graduated rings round your pick | ![Amphitheatre](docs/screenshots/layout-amphitheatre.png) **Amphitheatre**<br>Five tiers, with stairs |

## Colour schemes

Twelve schemes under Settings → **Backdrop** → **Color**: Ocean, Lagoon, Emerald, Moss, Amber, Ember, Crimson, Rose, Orchid, Amethyst, Indigo and Graphite. Turn on **Seasonal** and Swivl changes with the time of year. The same tab chooses what drifts behind the stage: dust, snow, leaves, cinders, blossoms and more.

| | | |
| :---: | :---: | :---: |
| ![Amber](docs/screenshots/scheme-amber.png) **Amber** | ![Ember](docs/screenshots/scheme-ember.png) **Ember** | ![Emerald](docs/screenshots/scheme-emerald.png) **Emerald** |
| ![Orchid](docs/screenshots/scheme-orchid.png) **Orchid** | ![Rose](docs/screenshots/scheme-rose.png) **Rose** | ![Graphite](docs/screenshots/scheme-graphite.png) **Graphite** |

## Settings

`Ctrl` + `,` or the menu button in the header opens the settings drawer. Its four tabs choose the layout and how strongly it curves, the colour scheme and backdrop, where Swivl looks for apps, and a few interface options. `Ctrl` + `Tab` steps through the tabs.

| | |
| :---: | :---: |
| ![Layout settings](docs/screenshots/settings-layout.png) **Layout** | ![Colour and backdrop settings](docs/screenshots/settings-backdrop.png) **Backdrop** |
| ![Library settings](docs/screenshots/settings-library.png) **Library** | ![General settings](docs/screenshots/settings-general.png) **General** |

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
| `F4` or right click | Open the menu around the selected card |
| `Ctrl` + `,` | Open or close Settings |
| `Ctrl` + `O` | Add programs from a folder |
| `Ctrl` + `S` | Send to… another program, or send back |
| `F2` | Set launch aliases or rename a window |
| `F5` | Scan & Reset options (Apps) or refresh open windows (Running) |
| `F12` | Power menu |
| `F1` | About and credits |
| `Esc` | Clear the search, go back, or hide to the tray |

## Add programs from a folder

Drop a folder on Swivl, press `Ctrl` + `O`, or use **Add from a folder…** under Settings → Library. Swivl lists the programs and scripts in that folder that are not in your apps yet, each marked **GUI** or **CONSOLE**, in whichever layout you use. `Enter` adds the selected one, `Ctrl` + `Enter` adds them all, and anything added drops off the list. `Esc` goes back to your apps.

## Send to… and Send back

Press `Ctrl` + `S`, choose **Send** in the menu around a card (`F4` or right click), or use **Send to…** under Settings → Library. Pick what to send with `Tab` and the program with the arrow keys, then press `Enter`:

- the selected app's **icon** (PNG) or **details** (text)
- **all apps**, without the hidden ones, as a table (CSV) or text
- all **open windows**, from the Windows view (CSV)
- what another program sent last, on to a further program

When another program sends Swivl a table or text that names programs by their full paths, Swivl comes forward and lists those that exist here and are not in your apps yet. Nothing is added or started until you choose it. **Send back** beside the list, or `Ctrl` + `Enter` in the Send to… window, returns the list to the program it came from. The last thing received can be sent on or back until Swivl exits.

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
