# Windows 上的 Tauri 托盘常驻与单实例唤起 / Windows Tauri tray lifecycle and single-instance activation

[FileSort v0.5.0](https://github.com/yemuysy/filesort/tree/v0.5.0) · [FileSort v0.4.2 · d2fea537](https://github.com/yemuysy/filesort/tree/d2fea53797982790d3762c98d9b7947cff249b10) · 2026-12-19

## 场景与检索词

用户点主窗口的 × 后，桌面格子仍要可用。再次启动应用要唤回原窗口，右键新建格子时则不应弹出主窗口。

检索词包括 Tauri 2、关闭到托盘、单实例、登录恢复、`CloseRequested`、`CreateEventW`。以下路径按 0.5.0 源码核对。

## 四条操作路径

- **关闭主窗口**　`src/tray.rs` 的 `active()` 同时检查托盘是否就绪、用户是否启用常驻。`src/main.rs` 的 `on_window_event` 只在主窗口隐藏成功后调用 `prevent_close()`。无条件拦截关闭会让托盘初始化失败的用户失去退出入口。
- **唤起与新建**　`src/integration.rs` 的 `Instance::first()` 和 `Instance::listen()` 用两个会话内命名事件区分普通启动和 `--new-box`。已有实例时，前者还原并聚焦主窗口，后者请求在光标附近建格。第二个进程发完信号就退出。
- **恢复**　`ui/box-hub.js` 的 `previous()` 只取上次打开且仍存在的格子。托盘“恢复格子”走 `start('reopen')`，常驻开启后普通重启也会恢复。0.5.0 在批量重开期间延后收纳，最后统一执行一次 `collect()`，避免逐格反复切换图标层。登录启动单独授权。`--restore-boxes` 检查启动项归属和禁用状态，已有实例时静默返回，无格子可恢复时退出。
- **完全退出**　`src/tray.rs` 的 `activate()` 调用 `window.quitFileSort()`。忙时提示先完成操作。空闲时 `src/boxes.rs` 的 `box_action` 先调用 `positions::restore()`，通过 `loose::stop()` 等待释放图标层，再销毁格子和主窗口。普通关闭仍可能触发托盘拦截。主窗口的 `Destroyed` 事件在 UI 线程上运行，只通过 `loose::shutdown()` 发送退出请求，避免与后台线程的窗口或显示器查询互相等待。常规退出无需写回坐标或网格。

登录启动、关闭后常驻、桌面右键入口和图标收纳在 `settings()` 中分开处理。不要让一个开关顺带开启其他功能。

## 复现与恢复

用隔离账户开启常驻，建两个格子，主动收起一个。点 × 后确认另一个仍可用。运行 `FileSort.exe` 检查主窗口唤起，运行 `FileSort.exe --new-box` 检查仅新增一个格子。托盘完全退出，再启动，核对上次打开的格子。若主程序异常退出，独立守卫会尝试显示原图标列表。若两者同时被强制结束，可从原安装位置重新进入图标模式并正常退出，或手动检查 Windows 的“查看 → 显示桌面图标”。仅重启而未进入图标模式，守卫不会核验残留标记。参见[图标层恢复](windows-desktop-icon-recovery.md)。

**验证边界**　v0.4.1 隔离测试覆盖关闭到托盘、完全退出与复开、模拟登录。v0.4.2 本次仅确认常驻开关已开启。0.5.0 加入回收站支持前，实机关闭主窗口到托盘后保留五个格子，5 分钟内完成 21 次[进程组内存采样](windows-webview2-memory.md)。真实登录、系统禁用、Win+D 和多屏仍待验证。

---

## English

### Scenario and search terms

Desktop boxes should stay usable after the user clicks × on the main window. A second launch should bring that window back. Creating a box from the desktop context menu should leave the main window hidden.

Search terms include Tauri 2, close to tray, single instance, restore at sign-in, `CloseRequested` and `CreateEventW`. The following paths were checked against the 0.5.0 source.

### Four action paths

- **Close the main window.** In `src/tray.rs`, `active()` checks both tray readiness and user consent to run in the background. In `src/main.rs`, `on_window_event` calls `prevent_close()` only after successfully hiding the main window. Always intercepting close can leave users without an exit if tray initialization fails.
- **Activate or create.** In `src/integration.rs`, `Instance::first()` and `Instance::listen()` distinguish ordinary launches from `--new-box` using two session-local named events. An existing instance restores and focuses the main window for an ordinary launch or creates a box near the pointer for the other command. The second process exits after signaling.
- **Restore.** In `ui/box-hub.js`, `previous()` filters the last open boxes to those that still exist. The tray’s **Restore boxes** runs `start('reopen')`. A normal restart also restores boxes when background mode is enabled. Version 0.5.0 defers collection while reopening boxes in a batch and calls `collect()` once afterward to avoid repeated layer transitions. Starting at login requires separate consent. The `--restore-boxes` path checks ownership and disabled status of the startup entry, returns silently if an instance exists and exits if there are no boxes to restore.
- **Quit.** In `src/tray.rs`, `activate()` calls `window.quitFileSort()`. If the app is busy, it asks the user to finish the current operation first. When idle, `box_action` in `src/boxes.rs` calls `positions::restore()`, which waits via `loose::stop()` for release of the icon layer before destroying boxes and the main window. A normal close could trigger tray interception again. The main window’s `Destroyed` event runs on the UI thread and only sends a shutdown request via `loose::shutdown()` to avoid deadlock with worker queries for window handles or monitors. Normal exit requires no coordinate or grid writes.

The `settings()` function handles startup, background mode, context menu registration and icon collection independently. Changing one preference should leave the others alone.

### Reproduction and recovery

In an isolated account, enable background mode, create two boxes and close one. Click × and check that the other box still works. Run `FileSort.exe` to bring back the main window, then `FileSort.exe --new-box` to check that exactly one new box appears. Quit from the tray and relaunch to check the last open boxes. On a parent crash, a separate guard attempts to show the original icon list. If both processes are killed together, re-enter the icon mode from the same installation and quit normally, or check Windows “View → Show desktop icons”. Launching alone does not check stale guard markers. See [icon layer recovery](windows-desktop-icon-recovery.md).

**Verification scope**　Isolated v0.4.1 tests covered closing to the tray, quitting and reopening, and simulated sign-in. For v0.4.2, only the enabled background preference was confirmed here. In 0.5.0 before Recycle Bin support, five boxes remained on a real desktop after close to tray during 21 [process-group memory samples](windows-webview2-memory.md) over five minutes. Real sign-in, disabling startup in Windows, Win+D and multiple displays remain untested.
