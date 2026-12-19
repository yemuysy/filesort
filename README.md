# FileSort

[简体中文](README.zh-CN.md) · English · MIT

A local Rust and Tauri desktop utility for reviewing downloads, screenshots and exported chat attachments. Optional previews work while the app is open. Moving files always requires confirmation. Choose your language in Settings. FileSort remembers the choice and follows the system appearance.

<!-- gallery -->

[Download](https://github.com/yemuysy/filesort/releases/latest) · [All releases](https://github.com/yemuysy/filesort/releases)

[![CI](https://github.com/yemuysy/filesort/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/filesort/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/filesort)](https://github.com/yemuysy/filesort/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![Preview duplicates and name conflicts](docs/screenshots/en/overview.png)

App interface shown with sample data.

## Settings

![Language, rendering and background options on Windows](docs/screenshots/en/settings.png)

Use **Settings…** at the bottom of the sidebar or press Ctrl + comma on Windows and Linux. On macOS use the app menu or Command + comma. Language changes save immediately. Your previous preferences carry over. Press Esc to close Settings. Box opacity, placement and per-task options stay with their respective controls.

On Windows, **Use software rendering** is off by default. Quit FileSort from the tray and reopen it to apply changes. The option affects FileSort only. In an isolated test the graphics process committed less memory with little change in resident memory. Results vary by device. Turn it off and restart if dragging slows down, CPU usage increases or visuals break. If the interface is unavailable, fully quit and rename `%LOCALAPPDATA%\FileSort\software-rendering-v1` before restarting. External browser launch arguments take precedence when detected.

## Review original paths before undoing moves

![Review original paths before undoing moves](docs/screenshots/en/detail.png)

## Windows desktop boxes

![The Desktop view with only manually added items in a custom box](docs/screenshots/en/desktop.png)

Open **Desktop** in the sidebar and choose **New box**. Drag one or more shortcuts, files or local programs from the desktop or File Explorer into the box. The **+** button also supports multiple files. Only items you add appear here. Double-click or press Enter to open trusted items. Drag an item onto a blank area of the Windows desktop to remove it from the box and restore its original icon. For a program added from another folder this just removes the reference. Drag onto a different box to transfer it, or press Esc to cancel. The right-click menu also offers removal. Inspect unverified shortcuts in the main window first.

![Four boxes on a sample wallpaper with the transparency control](docs/screenshots/en/boxes.png)

- When renaming a box or group with an input method, finish selecting the text first. Press Enter again to save or Esc to cancel. You can also select **Save**.
- Double-click a title or use **…** to rename. Drag the title to move a box or the edges to resize. Hold Shift to bypass snapping to other boxes and screen edges. Background transparency ranges from 0% to 90% and defaults to 58%. Up to 12 boxes can be open at once.
- The **Background & context menu** switches start off. With **Keep running in the tray after closing** enabled, × hides the main window. Click the tray icon to return or right-click to create a box or **Quit FileSort**. Your boxes, positions, contents and transparency stay saved.
- In **Settings → Background & context menu**, turn on **Show desktop icons with FileSort**. This new option defaults to off, including on upgrades. When an open box contains desktop items, FileSort temporarily hides the Windows icon layer and shows loose items such as Recycle Bin and shortcuts in lightweight native windows. Dragging a loose icon changes only the FileSort layout. Double-click or press Enter to open it, or right-click for the menu. Drag one desktop file into a box at a time. Use Explorer or **+** for multiple items. You can drag the Recycle Bin into a box, or use the box menu to add it. Open it to browse its contents. Moving its icon out of a box or closing the box never empties it. Other virtual system icons stay outside boxes.
- Sorting in Windows affects the original Windows layout. FileSort leaves files, file attributes, Auto arrange and grid alignment alone. Disable this option, close the last box containing desktop items or quit to return to Windows icons. If the recovery guard fails to start or there is too little screen space, this mode stops. A lightweight guard attempts to restore system icons after an unexpected exit. If the entire process tree is terminated, reopen FileSort with the layer enabled and quit normally, or use **View → Show desktop icons** on the Windows desktop.
- Desktop shortcuts to **This PC and installed packaged apps** work in boxes. If Windows provides no file path, FileSort checks the exact This PC shell identity or verifies the app identifier, current user registration and target identity. This fallback requires a shortcut without extra arguments. Unknown targets remain marked “Target unverified”. Only an explicit open action launches a shortcut. Existing box entries need no reimport.
- When the Desktop page is idle, opening FileSort from a box or returning via the tray rechecks shortcuts. If the desktop cannot be read, the last list stays visible. Select **Refresh** to try again. Rechecking does not launch apps or change the files.
- Updating another shortcut keeps the current button and drag gesture in place. Removing or replacing the dragged item cancels that gesture. Folding a box releases its icons. For more than 64 entries, FileSort requests icons near the visible rows as you scroll. An icon response for an older version of an item is discarded.
- Removing a box item releases its cached icon. Turning off automatic previews stops their timer. The loose-icon worker waits for requests and window messages between desktop checks.
- Each box still uses a WebView. On supported Windows runtimes, inactive windows request lower memory usage after about 15 seconds without focus and return to normal use on interaction.
- **Start at login** restores only the last open boxes. Enable **Show New box on the desktop menu**, then right-click the desktop and choose **FileSort · New box**. You may need **Show more options**. Turn both integrations off and quit before moving or uninstalling the portable app.
- Boxes reference items on local fixed drives. Protect `%LOCALAPPDATA%\FileSort`, where external paths, loose icon positions and preferences are stored locally. Removing an item clears its external reference. Layout exports contain names, order and item identifiers. They cannot restore deleted files. Renamed items may need to be added again. A replacement with the same name and desktop source may inherit a group. Screenshots use sample data and placeholder icons.

### macOS and Linux

Press Command or Ctrl + Shift + D in the app to search, regroup desktop entries and import or export layouts. On-desktop boxes, the tray and these system integration switches are Windows features.

<!-- /gallery -->

Choose **Custom extensions** and enter pdf,txt=Notes; jpg,png=Photos to map supported file extensions to single-level folders. Unmatched files are skipped. Optional polling rescans each minute for changes or refreshes every five minutes after the first preview. Scans rehash files. Use small folders. Filters, selection and open dialogs suspend polling. Stop it above the preview. It resets on restart.

## Organize a folder

1. Select a source and a separate, existing destination. Start with a small folder of copies. The first level is scanned by default. If you include subfolders, a nested destination is skipped. Export chat files to an ordinary folder first.
2. Group by file type, local modification month, or both. Choose **Preview** to read supported files and calculate SHA-256. Category names on disk stay in English when switching languages. Original subdirectories are flattened. Click a filename for paths and checksum.
3. **Duplicates** groups matching content inside this preview. The header checkbox selects visible ready files only. Duplicates require individual selection. Name collisions are blocked. Edit rules or rescan to reset the selection.
4. **Move selected** lists all selections, including filtered-out rows. Pause editors and sync tools before confirming. **Stop** leaves completed moves in place.
5. In **History**, choose **Undo** and review the batch. Files with changed content or occupied original paths are skipped. Resolve conflicts and try again. Empty directories remain.

Ctrl (Command on Mac) with B toggles the sidebar, F focuses search and R refreshes results. Escape dismisses a confirmation.

## Limits and recovery

- Use trusted, local, writable folders. Links, common system and app directories, some project folders, hidden files, unsupported formats and certain sensitive names are skipped. These checks cannot identify every private file. Review the list. Limit per preview is 10,000 candidates and 100,000 entries.
- Moves try a hard link first and use a verified temporary copy when necessary. FileSort checks file contents before removing the original. Allow free space for the largest file. Extended attributes, alternate data streams and permissions may differ across filesystems. Keep backups of important data.
- The local application data directory under FileSort/history-v1 holds paths, sizes, timestamps, hashes and completion markers. Protect this directory and keep it intact for undo. On Windows it is under %LOCALAPPDATA%. Removing it loses history. No file contents are saved in this journal.
- Each file is handled separately. A crash, interrupted write or concurrent change can leave two copies or an unrecorded move. Check both locations and History before retrying. Avoid closing the app while moving files.

## Run and build

For the Windows portable package, extract the entire ZIP and launch FileSort.exe alongside WebView2Loader.dll. The WebView2 runtime is required. Builds are unsigned.

Use stable Rust, native Tauri 2 build prerequisites and Node.js for tests. Linux requires GTK 3 and WebKitGTK 4.1 development packages. See [.github/workflows/check.yml](.github/workflows/check.yml) for platform build steps. Run from the project root.

    cargo test --locked --no-default-features
    node tests/messages.cjs
    node tests/ui.cjs "/path/to/chrome"
    cargo build --release --locked

The browser test uses simulated IPC and synthetic data. Rust tests use temporary folders. Run target/release/FileSort (.exe on Windows). The core and the web UI are under src/ and ui/ respectively.

## Updates and recovery

Open **Settings → Version & updates** to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned. macOS packages use ad hoc signing without notarization.

## Windows engineering notes

These bilingual notes document FileSort 0.5.0. They are reviewed snapshots of the shared engineering library. Check the tested versions, limitations and recovery steps before reusing a solution.

[Desktop icons and recovery](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-desktop-icon-recovery.md) · [Drag and drop](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-webview2-drop.md) · [Tray and exit](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-tray-lifecycle.md) · [Idle memory](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-webview2-memory.md)
