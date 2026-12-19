# Swivl 0.1.1

## Fixed

- **Review no longer crashes.** Pressing **Review** in the Hidden view could take the whole window down. The list is now laid out only after the change is applied, and rows that no longer exist are skipped.
- **Hidden apps stay hidden where they should.** Hiding and restoring an app now updates the Apps list, search and the Hidden list straight away.
- **Clutter suggestions are clearer.** The Hidden view shows how many apps look like clutter and offers **Review**, **Hide all** and **Keep all**. Review goes through them one at a time: `Enter` hides one, `Ctrl+K` keeps one, `Ctrl+Enter` hides the rest.
- **Hidden view is obviously a different view.** The Apps / Windows switch is replaced by an amber "Hidden apps" badge with the count. Click it or press `Esc` to return to Apps.
- **Windows app names.** Command aliases such as `wt` show the app's real name and icon (Windows Terminal) instead of a bare file name.

## Added

- **Hide apps** with `Ctrl+H`, or the eye button on a card. Browse hidden apps with `Ctrl+Shift+H` or the eye button beside About. `Enter` restores an app.
- **Command-line tools are suggested for hiding.** Programs such as `xcopy`, `robocopy`, `git`, `pip`, and Windows system services are flagged as clutter. Nothing is hidden without your confirmation.
- **Windows (Store) apps** such as Settings, Calculator and Terminal now appear in search.
- **`F5`** refreshes the app list in the background.
- **Power menu** redesigned: the selected action opens as a lit card with a short description.
- **Single instance.** Starting Swivl again brings the running copy forward.
- **Escape** clears the search, then steps back, then hides Swivl to the tray.
- **Credits** (`Ctrl+L` from About) list Swivl's author and every third-party license.
- **Crash log.** Crashes are written to `%APPDATA%\swivl\crash.log`.

## Notes

- Hidden apps, aliases and pins are saved in `%APPDATA%\swivl\config.json`.
- Apps you choose to keep are never suggested for hiding again.
