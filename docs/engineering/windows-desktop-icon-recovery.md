# Windows 桌面图标重复、弹回与退出恢复 / Duplicate icons, reflow and recovery on Windows

[FileSort v0.5.0](https://github.com/yemuysy/filesort/tree/v0.5.0) · 2026-12-19 · Windows Explorer · Rust · Tauri · Win32

## 简体中文

**状态**　0.5.0 采用独立的格外图标层，已完成隔离测试及有限实机观察。0.4.2 的屏外暂存方案在真实桌面上失效。此文保留旧证据，供排查升级遗留问题使用。仅适用于 Windows 的 Explorer 桌面。

### 为什么弃用屏外暂存

[0.4.2 源码 · d2fea537](https://github.com/yemuysy/filesort/tree/d2fea53797982790d3762c98d9b7947cff249b10) 的 `positions::update` 先记录原坐标和网格状态，再按需通过 `SetCurrentFolderFlags` 暂时关闭 `FWF_SNAPTOGRID`，用 `SelectAndPositionItems` 把收纳项放到 `(-2000, -2000)`，通过 `GetItemPosition` 回读。最后一项移出时还原，启动时检查遗留记录，收纳期间每 6 秒复核。自动排列已开启或用户重新开启网格对齐时停止强制收纳。

- **早期隔离测试**　0.4.1 用两个测试快捷方式比较了完全退出前后的图标坐标和网格状态，并模拟了遗留记录。0.4.2 沿用这一模块。这项测试只覆盖短时放置和恢复。
- **真实桌面失败**　用户截图显示，移动或排序后，已入格的图标又成排出现在屏幕顶部。不同轮次有 35 或 36 个收纳项，探测到仍在屏外的数量短时降至 0。即便自动排列和网格对齐均已关闭，Explorer 仍可能重排图标。一次回读成功不能保证后续位置，重复搬移仍会出现重复图标。负坐标还可能落在左侧或上方的显示器内。具体是哪次 Shell 通知触发重排尚未确定。

### 0.5.0 实现路径

1. **单独授权**　在“桌面 → 后台与右键菜单”开启“由 FileSort 显示桌面图标”。`src/integration.rs` 和 `src/positions.rs` 使用独立的 `desktop-layer-v2` 开关，默认关闭，旧版开关不会自动授权。托盘常驻、登录启动和右键菜单各自独立。`ui/box-hub.js::collect` 串行提交已打开格子的项目 ID。`box_collect` 校验主窗口、数量与开关。仅外部引用不会触发接管。
2. **读取桌面**　`src/loose.rs::setup` 创建专用 STA 线程，先尝试旧版恢复。`positions::desktop` 通过 `IShellWindows → SWC_DESKTOP → IShellBrowser → IFolderView2` 获取桌面视图。`loose::read` 读取 PIDL、位置与间距，结合 `src/desktop.rs::shell_ids` 匹配个人和公共桌面。清单 ID 来自公共桌面标记和文件名，布局键来自小写路径或 Shell 解析名的 SHA-256。PIDL 只在进程内使用。改名可能失去匹配，同一桌面的同名替代项可能继承分组。
3. **先准备格外图标**　`Layer::sync` 排除已匹配的格内项。`src/loose_layout.rs::place` 依次优先沿用当前位置、保存位置或 Explorer 位置作为起点。用物理像素计算，避开可见格子和已放图标，取单个显示器工作区内最近的完整空位。`src/loose_tiles.rs::Tile` 为每个格外项创建小型 `WS_EX_LAYERED` 工具窗口，用 `UpdateLayeredWindow` 绘制图标和名称。透明空白处保留极低的不透明度以便命中。创建和移动时不抢焦点。
4. **临时隐藏系统图标层**　存在匹配项并完成布局后，`src/desktop_lease.rs::Lease::acquire` 启动同一程序的 `--filesort-desktop-guard` 子进程。它在 Tauri 启动前进入守卫分支，核对管道父进程路径、Explorer 进程和 `SHELLDLL_DefView → SysListView32` 窗口。互斥锁限制并发守卫。守卫核实列表可见并加上归属标记，再通过 `ShowWindow(SW_HIDE)` 隐藏整个图标列表并通知就绪。守卫不隐藏整个 Explorer。常规收纳不改文件、属性、原图标坐标、自动排列或网格设置。
5. **处理交互**　`loose::notify` 将事件排队交给 `Layer::gesture`。双击或 Enter 打开，右键或空格请求 Shell 菜单，Esc 取消拖动。普通桌面项目可单个拖入格子，走 `window.boxDrop`。多选可通过资源管理器或“＋”。回收站是当前唯一允许入格的虚拟项目。可直接拖入，也可从格子的“…”菜单选择“添加回收站”。其他虚拟图标如“此电脑”可在格外移动，但不能入格。拖到桌面只记录 FileSort 的布局。文件操作仍受所选 Shell 菜单命令影响。
6. **识别系统项目**　桌面文件路径表中没有回收站。0.5.0 的 `loose::read` 在普通路径未命中时，用 `src/desktop/recycle.rs::matches` 比较实际 PIDL 与 `FOLDERID_RecycleBinFolder` 对应的 PIDL。只有匹配项获得稳定的 `recycle::id()`。格子清单、OLE 和格外图标共用这个 ID，回收站单独入格也会参与匹配。移出只改变分组，拖放不向回收站投递文件。详见[回收站与拖放](windows-webview2-drop.md)。

### 退出、失败与升级恢复

- **正常释放**　关闭图标层开关、最后一个匹配项离开已打开格子，或完全退出都会释放图标层。启用托盘常驻后，点 × 仅隐藏主窗口。`Layer::release` 释放守卫并销毁格外窗口。守卫在收到释放事件或检测到主进程退出时，只对仍匹配归属标记的列表尝试 `SW_SHOWNA`。恢复的是 Windows 当时的布局，用户在系统里做过的排序仍会保留。
- **异常处理**　接管期间约每 4 秒复核。无可用空位、格外项目超过 256 个、总面积超过 12,000,000 像素或守卫失效等同步错误，会触发释放并尝试关闭开关。出现 `boxPositionFailed` 时，先检查 Windows 的“查看 → 显示桌面图标”和可用空间，再手动重试。Explorer 重启可能更换窗口，不能拿旧句柄操作新列表。若主进程和守卫同时被强制结束，图标可能仍隐藏。可用原安装位置重新进入图标模式，让守卫核对残留标记后正常退出，或通过 Windows 的“显示桌面图标”手动恢复。单纯启动程序不会触发守卫清理。
- **数据边界**　分组与格子布局在 WebView 本机存储。以下文件位于 `%LOCALAPPDATA%\FileSort`。`box-paths.json` 管理外部引用，`loose-layout-v1.json` 记录格外项目的手动布局。它们都不能恢复已删除的文件。请勿公开本机配置、截图或原始日志。
- **仅升级时恢复旧记录**　`positions::recover_old` 检查 `desktop-recovery-v1.json`。旧版先写同目录临时文件并 `sync_all`，再替换原记录。新版仅对仍匹配且恰在 `(-2000, -2000)` 的项尝试移回，不覆盖已经重排的位置。回读只验证离开暂存点。记录要求恢复网格、当前网格关闭且未自动排列时才重新开启网格。处理成功后删除旧记录。失败时保留记录，阻止本次非空收纳。待 Explorer 可用后重启重试，不要批量修改文件属性、手动删除记录或重置桌面布局。

### 验证与复测

- **纯逻辑**　7 项布局测试通过。另用 20,000 组随机小型布局和逐像素穷举对照，结果一致，覆盖负坐标、多屏、碰撞、狭缝和无空间等情形。
- **隔离 Win32 测试**　专用测试桌面上的仿真图标验证了创建、移动、不激活、四种绘制状态和回收。4 批各 36 个图标回收前后，测试进程的 GDI / USER 对象计数均为 5 / 3。取消、短移、快速拖放、重复释放抑制和普通拖放通过直接调用状态机验证，未注入鼠标。
- **守卫仿真**　用测试窗口代替 Explorer 列表，覆盖正常释放、重复接管、主进程退出、初始隐藏、外部重新显示、守卫退出、双进程退出及残留标记。双进程退出的预期结果是列表可能继续隐藏，下一次接管再处理。
- **Windows 实机观察**　五个格子共收纳 36 个项目，移动格外图标，连续 136 秒的采样点上 Windows 原图标列表始终隐藏。该记录只证明这些采样时刻的可见性。没有实测系统排序，也不能从采样排除间隔内短暂闪现。
- **加入回收站后的隔离验证**　读取真实 Explorer 的 37 个普通项目和 1 个回收站，用测试窗口代替需要隐藏的系统图标列表。16 次位置移动、16 次成员变更、图标获取、仅回收站入格及布局恢复通过。用 `IShellFolder::GetUIObjectOf` 取得真实系统数据对象，验证回收站获准、“此电脑”被拒。上述流程未使用真实鼠标拖放。
- **界面模拟**　12 组无头浏览器场景及 225 项中英文文案检查通过，覆盖回收站作为首项、菜单添加、跨格移动、移出、语言切换、保存重开及布局导入导出。
- **真实桌面复测条件**　在隔离账户记录测试快捷方式、系统排序与网格状态。保留回收站和未入格项，拖入多个普通项目，移动格外图标，刷新和排序，跨过至少两次复核。确认已收纳项只在格内出现，其余图标可用。移出一项、关闭图标层、完全退出、重新打开，比较文件路径、目标、系统设置和分组。另测 Win+D、混合缩放多屏、Explorer 重启及改名。上述隔离测试无法证明这些实际交互全部通过。

相关方案　[拖入与拖出](windows-webview2-drop.md) · [托盘与退出](windows-tray-lifecycle.md)

---

## English

**Status**　FileSort 0.5.0 uses a separate layer for ungrouped icons. Evidence includes isolated tests and a limited observation on a real desktop. The 0.4.2 off-screen approach failed on a real desktop. Its evidence is retained for upgrade recovery. This article applies to Windows Explorer desktops only.

### Why off-screen placement was retired

In [0.4.2 · d2fea537](https://github.com/yemuysy/filesort/tree/d2fea53797982790d3762c98d9b7947cff249b10), `positions::update` recorded original positions and grid state, temporarily cleared `FWF_SNAPTOGRID` via `SetCurrentFolderFlags` when needed, moved collected icons to `(-2000, -2000)` via `SelectAndPositionItems`, then checked `GetItemPosition`. It restored the view on final release, checked for a leftover journal on launch and rechecked active collections every six seconds. It stopped forcing placement when auto-arrange was active or the user re-enabled grid alignment.

- **Early isolated evidence**　Version 0.4.1 compared two test shortcuts and grid alignment before and after full quit and simulated a leftover journal. Version 0.4.2 reused that module. The tests covered short-term placement and recovery.
- **Real desktop failure**　User screenshots showed collected icons back in rows at the top after moving or sorting items. Samples with 35 or 36 collected items briefly showed zero items still off screen. Explorer could reflow the view even with auto-arrange and grid alignment off. A successful readback provided no lasting guarantee. Repeated moves still allowed duplicates. A monitor to the left or above could also cover negative coordinates. The exact Shell notification behind the reflow remains undetermined.

### Implementation in 0.5.0

1. **Separate consent.** Enable “Show desktop icons with FileSort” in the desktop background settings. `src/integration.rs` and `src/positions.rs` use a distinct `desktop-layer-v2` switch. It defaults to off even after upgrading from the previous mode. Tray operation, login startup and the desktop context menu each have their own switch. `ui/box-hub.js::collect` serializes IDs from open boxes. `box_collect` validates the main window, count and preference. External references alone cannot activate the layer.
2. **Read the desktop.** `src/loose.rs::setup` starts a dedicated STA thread and attempts legacy recovery first. `positions::desktop` obtains the view through `IShellWindows → SWC_DESKTOP → IShellBrowser → IFolderView2`. `loose::read` reads PIDLs, positions and spacing. `src/desktop.rs::shell_ids` maps personal and public desktop entries. Inventory IDs derive from the public flag and filename. Layout keys use SHA-256 of the lowercased path or Shell parsing name. PIDLs stay in memory. Renames can break matching, and a replacement with the same name on the same desktop can inherit membership.
3. **Prepare ungrouped icons first.** `Layer::sync` excludes matched box items. `src/loose_layout.rs::place` starts from the current, saved or Explorer position in that order. It uses physical pixels to find the nearest complete fit inside one monitor’s work area, avoiding visible boxes and previously placed tiles. `src/loose_tiles.rs::Tile` creates a small `WS_EX_LAYERED` tool window per item. `UpdateLayeredWindow` paints the icon and label. Almost transparent padding keeps the tile clickable. Creation and movement avoid activation.
4. **Temporarily hide the system icon layer.** Once a box item matches and layout succeeds, `src/desktop_lease.rs::Lease::acquire` starts the same binary with `--filesort-desktop-guard`. The guard runs before Tauri initialization. It verifies the pipe parent’s executable path, the Explorer process and the `SHELLDLL_DefView → SysListView32` window. A mutex limits concurrent guards. The guard checks visibility, sets an ownership marker, hides the icon list with `ShowWindow(SW_HIDE)` and signals readiness. This affects the icon list only. Normal operation leaves files, attributes, Explorer coordinates, auto-arrange and grid alignment untouched.
5. **Process gestures.** `loose::notify` queues work for `Layer::gesture`. Double-click or Enter opens an item. Right-click or Space requests a Shell menu. Esc cancels dragging. Individual desktop files can enter boxes via `window.boxDrop`. Use Explorer or “＋” for multi-selection. The Recycle Bin is the only supported virtual item inside a box. Drag it or choose “Add Recycle Bin” from the box’s “…” menu. Other virtual icons such as This PC can move outside boxes but cannot enter them. Desktop drags save only the FileSort layout. Explicit Shell menu commands can still affect files.
6. **Recognize the system item.** Desktop file paths do not include the Recycle Bin. On a path miss, `loose::read` uses `src/desktop/recycle.rs::matches` to compare the actual PIDL with the PIDL for `FOLDERID_RecycleBinFolder`. Only a match gets the stable `recycle::id()`. The inventory, OLE receiver and loose icons share this ID. A box holding only the Recycle Bin can match the desktop. Removing it changes membership only. Box drops never send files to the Recycle Bin. See [Recycle Bin and drag handling](windows-webview2-drop.md).

### Release, failure and upgrade recovery

- **Normal release.** Turning the layer off, removing the last matching item from open boxes or quitting fully releases the view. With tray mode enabled, × only hides the main window. `Layer::release` releases the guard and destroys the tiles. The guard responds to a release signal or parent exit by attempting `SW_SHOWNA` only if the same list still carries its marker. Explorer’s current layout returns, including any sorting the user performed.
- **Failures.** Active sessions recheck roughly every four seconds. Sync failures such as no space, more than 256 ungrouped items, over 12,000,000 total tile pixels or a lost guard trigger release and an attempt to disable the switch. For `boxPositionFailed`, check Windows “View → Show desktop icons” and available space before retrying. Explorer restarts can replace the window. Never apply a stale handle to a new view. If both processes are killed together, the list may stay hidden. Re-enter the icon mode from the same installation and quit normally to let the guard check its stale marker, or restore “Show desktop icons” manually. Launching the app alone does not run guard cleanup.
- **Data boundaries.** WebView local storage holds boxes and groups. Under `%LOCALAPPDATA%\FileSort`, `box-paths.json` tracks external references and `loose-layout-v1.json` holds manually placed tiles. These records cannot recover deleted files. Keep local settings, screenshots and raw logs private.
- **Upgrade only.** `positions::recover_old` checks `desktop-recovery-v1.json`. The old writer flushed a temporary file in the same directory with `sync_all` before replacing the journal. Recovery moves only matched icons still exactly at `(-2000, -2000)`, preserving already reflowed positions. Readback checks only that each left the holding point. Grid alignment is restored only when requested by the journal, currently off and auto-arrange is disabled. Success removes the journal. Failure preserves it and blocks nonempty collection for the session. Retry after Explorer is available by restarting FileSort. Avoid deleting the journal, changing file attributes in bulk or resetting the desktop.

### Evidence and retest

- **Logic.** Seven layout tests passed. Another 20,000 randomized small layouts matched exhaustive pixel searches. Coverage includes negative coordinates, multiple screens, collisions, narrow gaps and no space.
- **Isolated Win32.** Synthetic icons on a private test desktop exercised creation, movement, nonactivation, four paint states and resource cleanup. The process held 5 GDI and 3 USER objects both before and after four batches of 36 tiles. Direct state-machine calls covered cancellation, small movements, fast drops, duplicate release suppression and normal drops without mouse injection.
- **Simulated guard.** A test window stood in for Explorer. Cases covered normal release, competing acquisition, parent exit, an initially hidden list, external reshow, guard exit, both processes exiting and stale ownership. When both processes exit the list can remain hidden until the next acquisition.
- **Real Windows desktop.** Five boxes held 36 items. While ungrouped icons were being moved, the original Windows icon list remained hidden at every sample over 136 seconds. This measures visibility at the sample times only. System sorting was untested, and brief flashes between samples cannot be ruled out.
- **Isolated tests after adding Recycle Bin support.** The test read 37 ordinary items and one Recycle Bin from the real Explorer view. A test window stood in for the icon list that would be hidden. Sixteen moves, sixteen membership changes, icon retrieval, collecting just the Recycle Bin and layout restoration passed. Real Shell data objects from `IShellFolder::GetUIObjectOf` confirmed Recycle Bin acceptance and This PC rejection. These checks did not exercise a physical mouse drag.
- **Simulated UI.** Twelve headless browser scenarios and 225 bilingual message checks passed. Coverage included the Recycle Bin as the first item, menu addition, cross-box moves, removal, language switching, saved state and layout import/export.
- **Real desktop retest.** In an isolated account, record test shortcuts, sorting and grid state. Leave the Recycle Bin and other items ungrouped. Collect several regular items, move ungrouped icons, refresh and sort, then wait at least two recheck intervals. Confirm collected items appear only in boxes and other icons remain usable. Release one, disable the layer, quit fully and reopen. Compare paths, targets, system settings and groups. Test Win+D, mixed-DPI monitors, Explorer restart and renames separately. The isolated tests do not establish end-to-end behavior on a real desktop.

Related notes　[Drag in and out](windows-webview2-drop.md) · [Tray and exit](windows-tray-lifecycle.md)
