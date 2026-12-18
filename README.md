# FileSort

[简体中文](README.zh-CN.md) · English · MIT

A local Rust and Tauri desktop utility for reviewing downloads, screenshots and exported chat attachments. Optional previews work while the app is open. Moving files always requires confirmation. Use the sidebar to switch languages. FileSort remembers the choice and follows the system appearance.

<!-- gallery -->

[Download](https://github.com/yemuysy/filesort/releases/latest) · [All releases](https://github.com/yemuysy/filesort/releases)

[![CI](https://github.com/yemuysy/filesort/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/filesort/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/filesort)](https://github.com/yemuysy/filesort/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![Preview duplicates and name conflicts](docs/screenshots/en/overview.png)

App interface shown with sample data.

## Review original paths before undoing moves

![Review original paths before undoing moves](docs/screenshots/en/detail.png)

## Desktop groups

![Desktop groups with sample shortcuts, folders and documents](docs/screenshots/en/desktop.png)

Choose **Desktop** in the sidebar or press **Ctrl + Shift + D** (Command on Mac) in FileSort. The view reads up to 5,000 top-level items, including the public desktop on Windows. It reopens if active at exit. Choose **Organize files** to leave it. Grouping changes only this view. It leaves files, shortcuts and system icon positions alone.

- Use **New group**, then drag items and group headings. Use the **…** menu to change groups or order without dragging. **Alt + ↑/↓** moves a focused item. Search includes collapsed groups.
- Select an item to open it with the system. Open only items you trust. Use **…** to open the containing folder. Windows checks some local shortcut targets. Unverified targets may still work. Refresh after changes. Hidden entries, symbolic links and reparse points are skipped.
- **Layout** exports a new JSON file with group names, item identifiers and order. Keep it private. Restore and reset require confirmation. Identifiers depend on the name and source desktop. Renamed items may need regrouping and a replacement with the same name can inherit a group. Layout recovery does not restore deleted files.

## Windows · Desktop boxes

![Separate desktop boxes and background transparency, illustrated with sample items](docs/screenshots/en/boxes.png)

On Windows choose **Desktop → Desktop boxes → New box** or show an existing custom group. If no custom groups exist, choose **Create six starter boxes** to create an empty set. The sample above uses a test background and fallback initials. Windows uses available shell icons.

- Drag the title to reposition a box. Resize from an edge. Nearby boxes align with a 12-unit gap. Hold Shift to move freely. Select **+** to add items, or drop files from the top level of the desktop. Double-click or press Enter to open a trusted item. Right-click or press Space for actions. Use Alt + Left/Right to reorder. Removing an item from a box leaves the original in place.
- Use **••• → Background transparency** to adjust one box from 0% to 90% (default 58%). Icons and text stay opaque. **Apply to all boxes** also changes the default for new boxes. High contrast or reduced transparency can override appearance.
- **Show boxes only** hides the main window. Use a box menu to return or quit. Closing the main window closes every box. Next time choose **Restore last boxes**. Geometry and transparency are local to this device and separate from group JSON.

In **Desktop boxes → Login & context menu**, both switches start off. **Start at login** restores the last open boxes only. **Show New box on the desktop menu** adds a per-user entry when you right-click an empty part of the Windows desktop. Look under **Show more options** if needed. Right-click inside an empty area of a box for the same action. Disable both integrations before removing or moving the portable executable. Turning off login startup affects the next sign-in.

These are optional bottom-level windows, up to 12 at once. Original desktop icons remain visible. FileSort does not take over the shell or import another desktop manager’s layout. Show Desktop and changes to monitor layouts still need manual testing. macOS and Linux retain in-app groups only.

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

Open **Version & updates** in the sidebar to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned. macOS packages use ad hoc signing without notarization.
