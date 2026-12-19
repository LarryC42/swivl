# Swivl 0.1.2

## Added

- **Scan & Reset dialog (`F5` in Apps, or the refresh button in the header).** Opt in or out of automatic startup scanning, choose which sources to include (Taskbar, Pinned Start Menu, Desktop, Start Menu, Win+X & Control Panel, PATH), trigger an on-demand refresh scan, or **Clear All / Reset** (`Ctrl+Shift+R`) to start fresh.
- **Drag and drop to add apps.** Drag `.exe`, `.com`, `.lnk`, `.cmd`, `.bat`, `.ps1`, `.url`, or `.appref-ms` files onto Swivl to add them directly to your Apps list.
- **Edit Item dialog (`Ctrl+E` or the edit button on a card).** Customize any app's **Title**, **Description**, and **Parameters (`args`)**. Opens with Title focused and text selected; `Enter` saves, `Esc` cancels, and your edited item stays focused.
- **Delete items & close windows with `Ctrl+Delete`.** Removes an entry from Apps (or closes the selected window in Running) while leaving plain `Delete` free for editing the search filter.
- **Running windows refresh (`F5` + live 2-second auto-refresh).** Running processes refresh automatically every 2 seconds while visible (and on demand via `F5` or the header refresh button) while keeping your selected window stable.
- **Persistent window geometry & per-view state.** Window position and size persist across minimize/restore and restarts. Switching views with `Tab` → `Tab` restores each view's selected item, and restoring or switching views selects any existing filter text so you can type over it immediately.

## Fixed

- **Selection & scroll stability.** Closing a running window or acting on a card (`Ctrl+Delete` or clicking card action buttons after scrolling with the mouse) now keeps the selection and scroll position steady instead of jumping back to the first item.
- **Broken shortcuts & canonical deduplication.** Shortcuts are resolved to their canonical target path and normalized arguments; broken shortcuts pointing to uninstalled or missing targets are excluded, and stale entries are pruned from the index cache.
- **Arrow keys in search.** `↑` and `↓` navigate the list cleanly without moving the text cursor inside the search filter.
