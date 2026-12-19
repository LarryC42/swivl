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

## Card Aesthetics ("Works of Art")
Each item in both views is rendered as a structured, high-contrast card:
- **Left**: Crisp, cached application/script/window icon (with subtle rounded container or glow on selection).
- **Center**:
  - **Primary Title**: Bold, clean typography (app name, custom window name, or executable name).
  - **Subtitle / Path / Metadata**: Muted secondary text (e.g., full path, alias tags, window title, or executable source).
- **Right (Badges & Actions)**:
  - **Console Badge**: Distinct `[>_ CONSOLE]` pill on `.exe` / `.com` targets detected as console-subsystem binaries.
  - **Script Badge**: Distinct icon/badge for `.cmd`, `.bat`, `.ps1`.
  - **Favorite / Pin Indicator**: Star/pin icon for pinned items.
  - **Virtual Desktop Badge (Running View)**: Pill showing which virtual desktop the window belongs to (e.g., `Desktop 2`).
  - **Quick Action**: Subtle close button (`×`) on Running cards (or `Del` / `Ctrl+W` via keyboard).
- **Selection State**: Highlighted border, subtle background elevation, and smooth keyboard navigation (`Up`/`Down`, `PageUp`/`PageDown`, `Enter` to launch/switch).

## Keyboard-First Ergonomics
- `Tab`: Switch between **Available (Run)** and **Running** views.
- `Enter`: Launch selected item (Available) or focus/switch to selected window (Running).
- `Ctrl+D` / `Alt+1..9`: Switch virtual desktops (in Running view).
- `Del` / `Ctrl+W`: Close selected running application.
- `Ctrl+P` / `Ctrl+F`: Pin/Favorite selected available item.
- `Esc`: Clear search query, or hide/dismiss Swivl if query is empty.
- **Shutdown Hotkey** (labeled on both views): Opens the Power/Shutdown modal/drawer.
