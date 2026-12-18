# Windows 桌面格子常驻占用偏高 / High idle memory use in Windows desktop boxes

[FileSort v0.5.0](https://github.com/yemuysy/filesort/tree/v0.5.0) · [FileSort v0.4.2 基线 / baseline](https://github.com/yemuysy/filesort/tree/d2fea53797982790d3762c98d9b7947cff249b10) · 2026-12-19 · Windows x64 · Tauri 2.13.1 · WebView2 159.0.4402.55 · webview2-com 0.39.1

## 简体中文

- **状态与检索词**　0.5.0 使用 WebView2 内存目标提示，已完成隔离及短期实机采样。检索桌面格子、后台常驻、私有工作集、提交量、`ICoreWebView2_19`、`MemoryUsageTargetLevel`。
- **复现与根因**　独立配置下隐藏主窗和五个格子的宿主窗口，每格显示六个测试项，格子的 WebView 控制器保持可见。实测六个渲染进程。尝试将 `--renderer-process-limit` 设为 1 或 2 都没有合并它们。只看宿主进程会漏掉 WebView2 占用。正式实现保留默认进程策略、沙盒与站点隔离。
- **实现**　两个页面加载 `ui/memory.js`。隐藏或失焦 15 秒后，`review` 请求 LOW。聚焦、输入、滚轮或格子进入原生拖放接收状态时恢复 NORMAL。`src/memory.rs` 的 `webview_memory` 只接受调用方自身的主窗或合法格子，由 UI 线程设置目标。缺少接口时沿用默认值。此提示允许系统回收驻留页，脚本仍可运行。
- **隔离验证**　每约 1.7 秒汇总宿主和同一独立配置的 WebView2 进程，剔除采集不完整的记录。隔离对照表中数值为第一条完整记录后 33 至 38 秒内的中位数。约 20 秒回读六个 LOW，约 40 秒在隔离页面模拟滚轮后全部恢复 NORMAL。初期工作集可降至约 100 MiB，随后反弹，未证实提交量降低。
- **边界与恢复**　回到前台可能增加首次交互延迟。实机五格已采样 5 分钟。更长时间的稳定性、不同机器和拖放延迟仍待实测。回退时移除两个页面的脚本引用并重启，无需修改用户数据或系统设置。

## English

- **Scope and search terms**　Version 0.5.0 uses WebView2 memory hints. Evidence includes isolated trials and short observations on a real desktop. Search for desktop boxes, idle memory, private working set, private bytes, `ICoreWebView2_19` or `MemoryUsageTargetLevel`.
- **Reproduction and cause**　Use a fresh profile with hidden host windows for the main view and five boxes. Keep the box webview controllers visible with six test entries each. Six renderer processes persisted even with `--renderer-process-limit` set to 1 or 2. Measuring the host alone misses this cost. Production keeps default process policy, sandboxing and site isolation.
- **Implementation**　Both pages load `ui/memory.js`. After 15 seconds hidden or unfocused, `review` requests LOW. Focus, input, scrolling or a native drop highlight restores NORMAL. The `webview_memory` command in `src/memory.rs` targets only the calling main view or valid box on the UI thread. Unsupported runtimes keep their defaults. The hint lets the OS reclaim resident pages while scripts continue running.
- **Isolated verification**　Sum the host and all WebView2 processes for the test profile about every 1.7 seconds. Discard incomplete samples. The isolated comparison table gives medians 33–38 seconds after the first complete sample. All six targets read LOW at about 20 seconds and NORMAL after a simulated wheel event at about 40 seconds. Private working set initially dropped to about 100 MiB and rebounded. There was no evidence of lower private commit.
- **Limits and rollback**　Reactivation may add latency. Five visible boxes were sampled for five minutes. Longer runs, other machines and drag latency still need testing. Remove the script references from both pages and restart to revert. No user data or system changes are needed.

## 隔离对照 / Isolated comparisons

| 运行 / Run | 私有工作集 / Private working set (MiB) | 私有提交量 / Private bytes (MiB) |
| --- | ---: | ---: |
| 对照 / Control 1 | 192.3 | 386.1 |
| 启用 / Enabled 1 | 146.6 | 460.8 |
| 对照 / Control 2 | 187.1 | 476.7 |
| 启用 / Enabled 2 | 145.8 | 466.9 |

## Windows 实机采样 / Real Windows desktop

**同一桌面的短时记录**　主窗口关闭到托盘，保留五个格子。统计应用进程组，包含相关 WebView2 进程。每行只代表一次短时观察。升级后看到的私有工作集较低，私有提交量较高。两次构建还有其他变化，无法据此把差异全部归因于内存提示。

**Short observations on the same desktop.** Five boxes remained visible with the main window closed to the tray. The totals cover the app process group including its WebView2 processes. Each row is one short observation. The upgraded build had a smaller private working set and higher private commit. Other build changes prevent attributing the whole difference to the memory hint.

| 版本 / Build | 私有工作集 / Private working set (MiB) | 私有提交量 / Private bytes (MiB) |
|---|---:|---:|
| 0.4.2 升级前 / Before upgrade | 199.1 | 375.2 |
| 0.5.0 升级后 / After upgrade | 149.6 | 447.8 |

**独立的持续采样**　0.5.0 加入回收站支持前，五个格子、主窗关闭到托盘。5 分钟内采集 21 次，进程组私有工作集范围为 **68.8–72.5 MiB**，私有提交量范围为 **402.3–403.8 MiB**。范围表示观察到的最小值与最大值。采样时机与上述短时记录和隔离对照不同，不能跨表计算节省比例，也不能推断加入回收站后的稳定值。

**Separate sustained sample.** With five boxes visible and the main window closed to the tray, the 0.5.0 build before Recycle Bin support yielded 21 process-group samples over five minutes. Private working set ranged from **68.8–72.5 MiB** and private commit from **402.3–403.8 MiB**. These are observed minima and maxima. Timing differs from both short observations and the isolated trials. Avoid cross-run savings estimates and extrapolation to the build with Recycle Bin support.

**复测口径**　私有工作集反映当前驻留的私有页，私有提交量反映已提交的私有内存。复测时固定运行时、配置、格子数、可见性、预热时间、采样时长和操作序列。只汇总当前应用关联的进程，避免把其他软件的 WebView2 进程纳入。记录提示回读、首个交互延迟与两种内存值。共享前删除进程号、配置目录和文件名。

**Repeatability.** Private working set tracks resident private pages. Private bytes measure private committed memory. Hold the runtime, profile, box count, visibility, warm-up, duration and gestures constant. Exclude unrelated WebView2 processes. Record hint readbacks, first interaction latency and both memory counters. Remove process IDs, profile paths and filenames before sharing.

[关闭到托盘 / Close to tray](windows-tray-lifecycle.md) · [拖放接收 / Drag reception](windows-webview2-drop.md)

[Microsoft Learn · ICoreWebView2_19](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19) · [WebView2 功能标志 / Feature flags](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags)
