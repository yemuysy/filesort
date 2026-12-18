# FileSort

[简体中文](README.zh-CN.md) · English · MIT

A local Rust and Tauri desktop utility for reviewing downloads, screenshots and exported chat attachments. No account, background watcher or automatic cleanup. Use the sidebar to switch languages. FileSort remembers the choice and follows the system appearance.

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
