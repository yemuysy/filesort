# Windows 半透明格子无法拖入快捷方式或回收站 / Blocked shortcut and Recycle Bin drops on Windows WebView2 boxes

[FileSort v0.5.0](https://github.com/yemuysy/filesort/tree/v0.5.0) · [FileSort v0.4.2 · d2fea537](https://github.com/yemuysy/filesort/tree/d2fea53797982790d3762c98d9b7947cff249b10) · 2026-12-19 · Windows x64 · Rust · Tauri 2 · WebView2 · OLE

**适用范围**　能用文件选择器添加项目，但从桌面或资源管理器把 `.lnk` 拖到半透明格子时鼠标显示 🚫。优先确认 **Windows 实际选中了哪个接收窗口**。普通网页上传、纯原生窗口或 macOS 和 Linux 的拖放需要分别验证。

**回收站的另一种失败**　普通文件能拖入，回收站却被拒绝时，先检查是否把虚拟 Shell 项目强制解析成文件路径。格外图标也需要后端清单 ID，否则 `window.boxDrop([], 1)` 会因数量不符拒绝。0.5.0 已为回收站增加专用识别。这个问题与 WebView2 命中错误可以分别发生。

## 为什么旧测试会通过

在 0.4.1 的问题路径上，格子外框注册了 `IDropTarget`，但指针下方是 WebView2 的渲染子窗口。拖放没有到达预期接收端，反馈为 `DROPEFFECT_NONE`。直接调用外框的 `DragEnter` 和 `Drop` 会跳过 Windows 选择接收窗口的步骤。仅凭注册成功、JS 事件或回调能读路径，都不能证明用户能拖进去。

## 实现与复用

1. **接收窗口归应用自己管理**。`src/boxes.rs` 的 `box_action("show")` 保留透明、桌面底层和 `.drag_and_drop(false)`。`attach` 在 UI 线程调用 `drop_target::install`。复用到其他宿主时先检查 [OLE 初始化和消息循环](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-registerdragdrop)，避免重复初始化或注册。
2. **只在可能从外面拖入时接管命中**。`src/drop_target.rs` 为每格创建默认隐藏、不绘制内容的 `STATIC` 子窗，使用 `WS_CHILD | SS_OWNERDRAW | SS_NOTIFY` 和 `WS_EX_NOACTIVATE`。给它注册 [IDropTarget](https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nn-oleidl-idroptarget)，外框只作补充。每个 UI 线程共用一个 32 ms 定时器。首次检测到主键按下且光标在该格外，`tick` 把子窗升到本格客户区顶部。`HWND_TOP` 只调整同级顺序。松手后到第二个轮询节拍再隐藏，给 `Drop` 留出时间。普通点击和格内起拖仍交给 WebView。销毁时 `remove` 撤销注册，最后一格关闭后停表。
3. **先解析完整的 Shell 选择集**。`src/drop_target.rs::selection` 在 `DragEnter` 和 `Drop` 都先尝试 `SHCreateShellItemArrayFromDataObject`，接受 1 至 5,000 项。普通项用 `SIGDN_FILESYSPATH`。无路径时通过 `SHGetIDListFromObject` 获取 PIDL，只允许一个通过白名单校验的回收站。重复或未知虚拟项会使整批被拒。仅创建 Shell 数组失败时才回退到 `read_paths` 读取 `CF_HDROP` 并释放介质，以免混合选择丢失虚拟项。按来源许可优先 `COPY`，其次 `LINK`，否则拒绝，绝不返回 `MOVE`。`Selection::ids` 把普通路径交给 `desktop::references::add`，桌面外引用限本机固定盘。回收站直接追加固定 ID。添加不执行快捷方式。
4. **一直核对到格子显示**。`ui/box.js` 的 `window.boxDrop` 检查数量，`ui/box-hub.js` 的 `receive` 串行处理，刷新清单后交给 `desk.transfer`。OLE 接收成功后，路径校验、引用存储或界面同步仍可能失败。
5. **拖出走另一条路径**。格内捕获指针，用 `pointerup` 处理排序。`src/drag_out.rs` 的 `box_drag_watch` 在鼠标手势期间每 12 ms 检查主键和 Esc，最长 30 秒。丢失释放事件时，后备处理等待 60 ms，用当前手势对象去重。`boxes::target_at` 通过 `WindowFromPoint`、`GA_ROOT`、格子句柄或桌面进程及窗口类确认落点。跨格转移，拖回桌面移除引用，外部程序不会被复制。建议松在桌面空白处，代码只识别桌面窗口，未逐个判断图标下方是否空白。
6. **保持改动局部**。单独实现拖入只需自有窗口。无需全局鼠标钩子、永久覆盖 WebView 或修改文件属性。用户另行开启[格外图标层](windows-desktop-icon-recovery.md)后，Windows 的图标列表会暂时隐藏，FileSort 自己的格外图标由 `loose::Layer::gesture` 判定落点并调用 `window.boxDrop`，不经过 Explorer OLE。测试时要分别覆盖首个入格项目和已经接管后的拖入。32 ms 只是采样周期，快速越界、触控、不同 Windows 版本或缩放仍需实测。

## 回收站的身份和操作边界

- `src/desktop/recycle.rs::matches` 用 `SHGetKnownFolderIDList(FOLDERID_RecycleBinFolder)` 取系统 PIDL，再用 `ILIsEqual` 比对。只接受真实回收站。其他虚拟对象如“此电脑”不在白名单。HTML 的文件名回退仅在普通清单项目中查找唯一匹配项，名为 `Recycle Bin.lnk` 的普通快捷方式仍按快捷方式处理。
- `desktop::inventory` 提供 `kind = recycleBin` 的系统项，使用 `SHA-256("virtual:recycle-bin")` 作为 ID，保持布局 v1 的 64 位小写十六进制格式。名称按界面语言显示，分组只保存 ID，不新增默认分组。菜单“…”中的“添加回收站”或“将回收站移到此格子”在刷新清单后解析 ID。加入同一格子的入口会禁用。文件选择器只选普通文件。
- `box_icons` 对此项通过 `SHGFI_PIDL` 获取系统图标。刷新清单后重新请求图标。打开时后端核对 ID 和版本标记，只打开固定 PIDL，禁用“打开所在文件夹”。移出仅修改分组，不写入外部路径清单，也不会清空回收站。格子内的回收站图标不接收要删除的文件。

## 如何验证和定位回归

| 观察 | 下一步 |
|---|---|
| 一进格就显示 🚫 | 核对实际运行版本。记录按下起点、子窗显示时机，用独立进程的 [DragEnterTarget](https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nf-oleidl-idropsourcenotify-dragentertarget) 对比实际 HWND 与格子根 HWND。 |
| 已命中本格但效果为 0 | 检查源数据格式、读取是否成功及允许的复制或链接效果。 |
| 反馈成功但格子为空 | 逐步核对 `Drop` 的项目数（含虚拟项）、校验后的 ID 数、目标格键、刷新结果及重开后的条目数。日志只记数量和状态。 |
| 松手后不能点击或菜单失效 | 检查子窗是否及时隐藏、是否错误截获格内按下，关闭最后一格时检查销毁与定时器清理。 |

用两个指向无害测试文件的快捷方式，从格外拖入，验证恰好新增两项、原文件未被改动、菜单可点。再测拖回桌面、拖到另一格、Esc、松到无关窗口、关闭主窗、完全退出和重开。回退时先正常退出并核对图标恢复，保留布局和恢复记录。原生功能不可用时可用 **＋** 多选或右键移出。

**0.5.0 隔离与模拟验证**　通过系统 `IShellFolder::GetUIObjectOf` 获取真实拖放数据对象，验证回收站被接收、“此电脑”被拒绝。另一组隔离测试读取真实 Explorer 的 37 个普通项和 1 个回收站，隐藏操作仅作用于替身窗口。图标获取、仅回收站入格、16 次移动、16 次成员变更和布局恢复通过。12 组无头浏览器场景及 225 项中英文文案检查通过，覆盖菜单、首项拖入、同名快捷方式、跨格移出、打开请求、重开及导入导出。测试未用真实鼠标拖入回收站，浏览器测试使用模拟 IPC。

**历史证据**　0.4.2 隔离测试模拟起按状态和起点，用另一进程执行 Windows `DoDragDrop`。记录为 `OLE Static own=true`、`effect=1`，两枚快捷方式入格后为 2 项，再加测试程序为 3 项。用户随后在日用 Windows 上确认拖入可用。`tests/boxes.js` 用模拟接口覆盖拖出、取消、丢失释放和去重。尚未逐项实机验证拖出、多屏和触控。

---

## English

**Scope.** The picker works, but a shortcut dragged from Explorer or the desktop shows a prohibited cursor over a translucent box. First determine which HWND Windows chose. Test other hosts and platforms independently.

**A separate Recycle Bin failure.** If regular files work but the Recycle Bin fails, check for forced conversion of virtual Shell objects to file paths. Loose icons also need an inventory ID, otherwise `window.boxDrop([], 1)` fails its count check. Version 0.5.0 adds explicit Recycle Bin recognition. This issue can occur independently of WebView2 hit testing.

### Why the old test passed

On the failing 0.4.1 path, the outer frame had an `IDropTarget`. The WebView2 renderer child was under the pointer and the intended receiver did not get the drop. Feedback was `DROPEFFECT_NONE`. Calling `DragEnter` or `Drop` directly bypasses Windows hit testing. A successful registration or DOM callback alone cannot validate the gesture.

### Implementation

1. In `src/boxes.rs`, `box_action("show")` keeps transparency, bottom placement and `.drag_and_drop(false)`. `attach` calls `drop_target::install` on the UI thread. Check the host's [OLE initialization and message pump](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-registerdragdrop) before porting.
2. In `src/drop_target.rs` create one hidden, unpainted `STATIC` child per box with `WS_CHILD | SS_OWNERDRAW | SS_NOTIFY` and `WS_EX_NOACTIVATE`. Register [IDropTarget](https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nn-oleidl-idroptarget) on the child. Frame registration is supplementary. One 32 ms timer per UI thread samples the primary button. If the first down sample is outside a visible box, `tick` raises its child over the client area using `HWND_TOP` among siblings. Hide on the second release tick so OLE can deliver `Drop`. Clicks and gestures starting inside remain with the WebView. `remove` revokes registrations and stops the timer after the last box.
3. In both `DragEnter` and `Drop`, `src/drop_target.rs::selection` tries `SHCreateShellItemArrayFromDataObject` first. Accept 1–5,000 items. Read ordinary paths using `SIGDN_FILESYSPATH`. For pathless objects, obtain a PIDL with `SHGetIDListFromObject` and allow just one verified Recycle Bin. Duplicate or unknown virtual items reject the entire array. Only if array creation fails does `read_paths` read `CF_HDROP` and release the medium. This order preserves virtual entries in mixed selections. Prefer allowed `COPY`, then `LINK`, otherwise refuse. Never return `MOVE`. `Selection::ids` validates ordinary paths through `desktop::references::add` with external references limited to local fixed drives, then appends the fixed Recycle Bin ID when present. Adding a shortcut never executes it.
4. Follow `window.boxDrop` in `ui/box.js` through the serialized `receive` handler in `ui/box-hub.js`, inventory refresh and `desk.transfer`. Check the count at each stage. Storage or UI updates can fail after OLE acceptance.
5. Dragging out is a separate gesture. Capture the pointer and prioritize `pointerup` for ordering. `src/drag_out.rs` polls the primary button and Esc every 12 ms for up to 30 seconds during a mouse gesture. The fallback waits 60 ms and checks gesture identity to avoid duplicate commits. `boxes::target_at` checks `WindowFromPoint`, `GA_ROOT`, box handles or shell PID and window classes. Transfer to another box or remove the reference on a desktop drop. External programs stay in place. Aim for an empty area. The code identifies a desktop window without testing individual icons.
6. The receiver uses the app’s own windows without global mouse hooks, a permanent overlay or file attribute changes. When a user separately enables the [loose icon layer](windows-desktop-icon-recovery.md), FileSort temporarily hides the Windows icon list. Its native tiles use `loose::Layer::gesture` to identify the target and call `window.boxDrop` directly, bypassing Explorer OLE. Test both the first item and subsequent drags with the layer active. The 32 ms poll can miss fast boundary crossings. Test touch, OS changes and mixed DPI separately.

### Recycle Bin identity and actions

- `src/desktop/recycle.rs::matches` gets the system PIDL via `SHGetKnownFolderIDList(FOLDERID_RecycleBinFolder)` and compares it with `ILIsEqual`. Only the real Recycle Bin qualifies. Other virtual objects such as This PC are excluded. The HTML filename fallback requires a unique ordinary inventory match. A shortcut named `Recycle Bin.lnk` remains a shortcut.
- `desktop::inventory` supplies a system entry with `kind = recycleBin`. Its ID is `SHA-256("virtual:recycle-bin")`, retaining the 64 lowercase hexadecimal characters required by layout v1. The name follows the UI language. Membership stores only the ID and introduces no new default group. “Add Recycle Bin” and “Move Recycle Bin Here” in the “…” menu resolve the ID from the refreshed inventory. The action is disabled in the owning box. The file picker remains for files.
- `box_icons` obtains the Shell icon via `SHGFI_PIDL`. Refreshing inventory requests the icon again. The backend checks the ID and stamp before opening the fixed PIDL. “Open containing folder” is unavailable. Removal changes membership only and never writes a path reference or empties the bin. A Recycle Bin tile inside a box is not a deletion target.

### Regression checklist

For an immediate rejection, verify the running version, press origin, child visibility and the HWND reported by [DragEnterTarget](https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nf-oleidl-idropsourcenotify-dragentertarget) from a separate source process. For a zero effect on the right target, inspect formats and allowed effects. For an accepted but empty drop, compare item counts including virtual items, IDs, destination key, inventory and count after reopening. Log counts and states only. If clicks stop working, check hide timing, press origin, destruction and timer cleanup.

Drop two harmless shortcuts together. Expect exactly two items, unchanged originals and a working menu. Test return to desktop, transfer between boxes, Esc, release over another app, main-window close, full quit and relaunch. Before rollback, quit normally, check icon restoration and preserve layout and recovery records. The **+** picker and the item removal menu are fallbacks.

**0.5.0 isolated and simulated evidence.** Real Shell data objects obtained via `IShellFolder::GetUIObjectOf` confirmed Recycle Bin acceptance and This PC rejection. A separate isolated test read 37 ordinary entries and one Recycle Bin from Explorer, with only a stand-in window hidden. Icon retrieval, collecting just the Recycle Bin, sixteen moves, sixteen membership changes and layout recovery passed. Twelve headless browser scenarios and 225 bilingual message checks covered menu actions, first-item drops, a same-name shortcut, transfer and release, open requests, reopening and layout import/export. These tests did not drag the Recycle Bin with a physical mouse. Browser tests used mocked IPC.

**Historical evidence.** The isolated 0.4.2 test simulated the initial press and origin. A different process ran Windows `DoDragDrop` and recorded `OLE Static own=true`, `effect=1`, two shortcuts and then three entries after a sample program. A user subsequently confirmed drag-in on Windows. `tests/boxes.js` uses mocked IPC for drag-out, cancellation, lost release and deduplication. Physical drag-out, multiple displays and touch still need individual checks.
