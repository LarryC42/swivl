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
- **Hero card**: The selected card swells into a taller hero with a large icon, a detail line and an `Enter` hint. Neighbours stay compact and quiet. Cards carry no buttons: actions live in the card menu.
- **Glass slabs**: Every surface is a slab with a bevelled face, a visible lower edge (thickness), a rim light and a cast shadow. Wells (search, view switch) are the same slab inverted.
- **Icons are part of the card**: Icons are extracted at 256px and resampled to the exact device-pixel size they are drawn at, so they are never scaled on screen. Each icon's dominant hue is computed once and lights its card: it pools in the glass around the icon, tints the rim and edge, and the hero icon casts a reflection on the slab.
- **Ambient lighting**: The stage backdrop eases toward the focused item's colour, so the whole window shifts hue as the selection moves.
- **Motion**: Selection glides (focus, hero growth and scroll are eased); cards are dealt in with a short stagger when Swivl is summoned or the view changes.

## Layouts
One layout (`config.look.layout`, chosen in Settings or cycled with `Ctrl+L`) stages both the Apps and Windows views. All are virtualized.
- **Focus Deck**: The curved list described above.
- **Glass Drum / Octagons / Honeycomb**: A list, an octagon grid and a hexagon grid wrapped round a drum. The drum is endless: when there is enough to go all the way round, the list joins end to start and navigation wraps. A plate under the honeycomb spells out the focused cell.
- **Globe**: Brick-laid tiles wrapped on a ball that turns to bring the selection to the front.
- **Bubbles**: The selection is a large soap bubble; its neighbours drift round it in depth.
- **Film Loop**: A figure-of-eight strip of film in perspective; each item is a frame.
- **Dial**: Cards stand on three solid concentric rings, each graduated like a reticle, and curve with them. Tiles fill every ring with only a sliver between, and the list goes round without an end.
- **Amphitheatre**: Tiers of seats climbing out of sight around a stage, with three stairways.
- **How cards are bent**: A card always paints flat. Its shapes are then tessellated and the triangles moved (`warp_since` in `ui/theme.rs`), so text tilts and curves with the glass. The card in focus at rest is drawn directly, so it stays crisp.
- **Streaming layouts** (Bubbles, Film Loop, Dial, Amphitheatre) hold the focus still and flow the list through it: earlier items to the left, later to the right. `Left`/`Right` step through them as well as `Up`/`Down`.

## Card Menu
Right-click a card, or press `F4`, for a glass dome over the card: the item's icon in a glowing hub, its actions as wedges, each with a callout naming the action, its shortcut and what it does (`ui/radial.rs`). Arrows walk the ring, `Enter` chooses, `Esc` closes. A click selects a card; a click on the selected card opens it (or switches to the window).

## Settings
The hamburger beside the window buttons (or `Ctrl+,`) slides a drawer in from the right (`ui/settings.rs`), leaving the stage visible so changes preview live. Tabs (`Ctrl+Tab`): **Layout** (thumbnails, curvature), **Backdrop** (live swatches of the particle effects in `ui/backdrop.rs`), **Library** (scan sources, scan now, reset; `F5` opens it) and **General** (hints bar, tooltips). Hidden items, Power and About sit in its footer.

## Backdrops
Fourteen choices from Still to Golden Dust: snow, leaves, cinders, blossoms, aurora, rain, digital rain, neon, nebula, circuit, deep sea. Each is a pure function of time (particles are hashed from their index, nothing is stored) and lends its hue to the stage lighting. Still stops the idle repaint.

## Card Content
- **Title**: The app name, custom window name or window title.
- **Subtitle**: What the item *is*: the shortcut's comment, the program's version-info description, or a `<name>.description` sidecar file. Never a path.
- **Detail (hero only)**: Aliases, launch count, source and the one place a path is shown.
- **Chips**: `CONSOLE`, script type, `FOLDER`, `CPL`, `WIN+X`; a desktop chip on Running cards only when more than one virtual desktop exists. Pinned items carry a gold pin.
- **Footer**: A row of keycaps lists the keys that apply to the current view.

## Keyboard-First Ergonomics
- `Tab`: Switch between **Available (Run)** and **Running** views.
- `Enter`: Launch selected item (Available) or focus/switch to selected window (Running).
- `F4`: Open the card menu. `Ctrl+,`: Settings. `Ctrl+L`: Next layout. `F5`: Scan settings (Apps) or refresh (Windows).
- `Ctrl+D` / `Alt+1..9`: Switch virtual desktops (in Running view).
- `Del` / `Ctrl+W`: Close selected running application.
- `Ctrl+P` / `Ctrl+F`: Pin/Favorite selected available item.
- `Ctrl+S`: Send to… another program, or send back.
- `Esc`: Clear search query, or hide/dismiss Swivl if query is empty.
- **Shutdown Hotkey** (labeled on both views): Opens the Power/Shutdown modal/drawer.

## Colour schemes
Settings → Backdrop → **Color** offers twelve schemes: Ocean (the original blues), Lagoon, Emerald, Moss, Amber, Ember, Crimson, Rose, Orchid, Amethyst, Indigo and Graphite. A scheme turns the interface's blues (surfaces, accents, glows) to its own hue; colours with a meaning of their own (gold pins, red warnings, green marks, app icons) are left alone. **Seasonal** picks the scheme from the month instead: Ocean in winter, Emerald in spring, Amber in summer, Ember in autumn (northern seasons). Picking a scheme by hand turns Seasonal off.
