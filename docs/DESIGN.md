# Swivl — Design & UX Specification

## Design Philosophy
Swivl unifies five Windows workflows—**Start Menu**, **Run**, **Task Switcher**, **Virtual Desktop Manager**, and **Power/Shutdown**—into a single, instant-response overlay. The interface is keyboard-driven, visually crisp, and treats every list item as a crafted **card** rather than a plain text row.

## Core Layout & Navigation
- **Frameless Floating Overlay**: Centered or top-anchored translucent/dark-themed window with subtle border, drop shadow, and rounded corners.
- **Top Bar**:
  - **Search / Filter Input**: Auto-focused on open. Supports instant fuzzy/prefix matching, alias matching, and direct command execution.
  - **View Switcher (`Tab`)**: Toggles seamlessly between **Available (Run)** and **Running** views. Clear visual tab indicator.
  - **Shutdown / Power Pill**: Displays the dedicated **Shutdown hotkey** (e.g., `Ctrl+Shift+P` or `F12` — configurable, clearly labeled on *both* Available and Running screens).
- **Main Content Area**:
  - **Virtualized Card List / Grid**: Smoothly scrolls through hundreds/thousands of items at 60+ FPS by rendering only visible cards.
  - **Virtual Desktop Strip (Running View)**: Horizontal strip of live/cached **virtual desktop thumbnails** at the top of the Running view, allowing one-click or hotkey switching.

## The Focus Deck
Both views are one virtualized deck of glass cards on a gently curved stage (`ui/list.rs`, `ui/card.rs`, `ui/theme.rs`).
- **Curved stage**: Cards narrow and dim with distance from the focused card, as if wrapped around a shallow cylinder. Only visible rows are laid out.
- **Hero card**: The selected card swells into a taller hero with a large icon, a detail line, its action keys and an `Enter` hint. Neighbours stay compact and quiet; their action keys appear on hover.
- **Glass slabs**: Every surface is a slab with a bevelled face, a visible lower edge (thickness), a rim light and a cast shadow. Wells (search, view switch) are the same slab inverted.
- **Icons are part of the card**: Icons are extracted at 256px and resampled to the exact device-pixel size they are drawn at, so they are never scaled on screen. Each icon's dominant hue is computed once and lights its card: it pools in the glass around the icon, tints the rim and edge, and the hero icon casts a reflection on the slab.
- **Ambient lighting**: The stage backdrop eases toward the focused item's colour, so the whole window shifts hue as the selection moves.
- **Motion**: Selection glides (focus, hero growth and scroll are eased); cards are dealt in with a short stagger when Swivl is summoned or the view changes.

## Card Content
- **Title**: The app name, custom window name or window title.
- **Subtitle**: What the item *is*: the shortcut's comment, the program's version-info description, or a `<name>.description` sidecar file. Never a path.
- **Detail (hero only)**: Aliases, launch count, source and the one place a path is shown.
- **Chips**: `CONSOLE`, script type, `FOLDER`, `CPL`, `WIN+X`; a desktop chip on Running cards only when more than one virtual desktop exists. Pinned items carry a gold pin.
- **Footer**: A row of keycaps lists the keys that apply to the current view.

## Keyboard-First Ergonomics
- `Tab`: Switch between **Available (Run)** and **Running** views.
- `Enter`: Launch selected item (Available) or focus/switch to selected window (Running).
- `Ctrl+D` / `Alt+1..9`: Switch virtual desktops (in Running view).
- `Del` / `Ctrl+W`: Close selected running application.
- `Ctrl+P` / `Ctrl+F`: Pin/Favorite selected available item.
- `Esc`: Clear search query, or hide/dismiss Swivl if query is empty.
- **Shutdown Hotkey** (labeled on both views): Opens the Power/Shutdown modal/drawer.
