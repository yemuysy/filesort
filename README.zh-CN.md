# FileSort 智能文件归档

简体中文 · [English](README.md) · MIT

基于 Rust 和 Tauri 的本地桌面工具，适合整理下载文件、截图和已导出的聊天附件。无需账号，自动预览仅在应用运行时生效，移动前始终需要确认。侧栏可切换并记住语言，外观跟随系统。

<!-- gallery -->

[下载成品](https://github.com/yemuysy/filesort/releases/latest) · [全部版本](https://github.com/yemuysy/filesort/releases)

[![CI](https://github.com/yemuysy/filesort/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/filesort/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/filesort)](https://github.com/yemuysy/filesort/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![在移动前预览重复文件和重名冲突](docs/screenshots/zh-CN/overview.png)

桌面界面使用示例数据。

## 撤销前核对文件的原始路径

![撤销前核对文件的原始路径](docs/screenshots/zh-CN/detail.png)

## Windows 桌面格子

![仅列出自建格子与手动添加项目的桌面页](docs/screenshots/zh-CN/desktop.png)

打开侧栏的**桌面**，点击**新建格子**。直接从桌面或资源管理器拖入一个或多个快捷方式、文件或本地程序，也可点 **＋** 多选。只显示你添加的内容。双击或按回车打开可信项目。把格内图标拖到 Windows 桌面空白处可移出格子并还原原图标。从其他文件夹加入的程序只移除引用。拖到另一个格子可转移项目，按 Esc 取消。也可以右键项目移出格子。请勿把不信任的程序放进格子。未核实的快捷方式需要先在主窗口检查。

![测试壁纸上的四个格子和透明度调节示例](docs/screenshots/zh-CN/boxes.png)

- 双击标题或在 **…** 中改名。拖动标题移动格子，拖动边缘缩放。靠近屏幕或其他格子边缘时吸附，按住 Shift 自由移动。背景透明度可在 0% 至 90% 之间调整，默认为 58%。同时最多显示 12 个格子。
- **后台与右键菜单**中的开关默认关闭。开启**关闭主窗口后留在托盘**后，点 × 只隐藏主窗口。左键托盘图标返回，右键可新建格子或**完全退出**。格子位置、内容和透明度会保留。
- 在**桌面 → 后台与右键菜单**中开启**由 FileSort 显示桌面图标**。此开关默认关闭，旧版的屏外收纳设置不会自动启用新模式。只要打开的格子里有桌面项目，FileSort 会暂时隐藏 Windows 图标层，用轻量原生窗口显示回收站、未入格快捷方式等。拖动格外图标只更改 FileSort 布局。双击或按 Enter 打开，右键查看菜单。普通桌面项目可单个拖入格子，多选请用资源管理器或 **＋**。回收站可以直接拖入格子，也可从格子菜单添加。双击打开回收站，移出图标或解散格子不会清空回收站。其他系统虚拟图标仍保留在格外。
- 系统排序只影响 Windows 原布局。新版不移动原文件，不改文件属性、自动排列或网格设置。关闭此开关、收起最后一个含桌面项目的格子或完全退出，会交还 Windows 图标层。若启动保护失败或没有足够的显示空间，应用会停用收纳。主程序异常退出时，一个轻量守卫会尝试还原系统图标。如果整个进程树被强制结束，重新打开 FileSort 恢复收纳再正常退出，或在 Windows 桌面右键的**查看 → 显示桌面图标**中恢复。
- 每个格子仍使用一个 WebView。支持的 Windows 运行时会在窗口闲置且失焦约 15 秒后收到降低内存占用的请求，交互时恢复正常。
- **登录时启动**只恢复上次打开的格子。开启**桌面右键显示“新建格子”**后，在桌面空白处右键选择 **FileSort · 新建格子**，必要时先点**显示更多选项**。卸载或移动便携版前请先关闭这两个开关并完全退出。
- 格子引用本地固定磁盘上的项目。外部路径、格外图标坐标和偏好设置仅存于本机的 `%LOCALAPPDATA%\FileSort`，请保护好此目录。移出格子时会清理对应的外部引用。布局导出包含名称、排序和项目标识，无法恢复已删除的文件。改名后可能需要重新添加，同一桌面上的同名项目可能继承原分组。示例截图使用模拟数据和占位图标。

### macOS 和 Linux

在应用内按 Command 或 Ctrl + Shift + D 查看桌面分组。可搜索、拖放整理、导入或导出布局。桌面格子、托盘和上述系统集成仅适用于 Windows。

<!-- /gallery -->

选择“自定义扩展名”，例如 pdf,txt=资料; jpg,png=相片。每组只指定一级目录，仅处理匹配的已支持格式。首次预览后可按分钟轮询变化或每 5 分钟刷新。轮询会重新计算摘要，建议只用于小目录。筛选、勾选和打开对话框时暂停，在预览顶部可以停止。重启默认关闭。

## 如何归档

1. 选择来源和另一个已存在的归档文件夹。首次建议用少量副本试用。默认只扫描第一层。开启“包含子文件夹”时，会跳过位于来源中的归档目录。请先把聊天附件导出到普通文件夹。
2. 可按类型、当地时间的修改月份或两者组合归档。点击“生成预览”读取支持的文件并计算 SHA-256。归档分类目录采用固定英文名，不随界面语言变化。归档时不保留原有的子目录层级。点击文件名可查看路径和校验值。
3. “重复文件”按本次预览的文件内容分组。表头勾选框只选择当前筛选下的可归档文件。重复文件需要单独勾选，重名冲突项禁止移动。调整规则或重新扫描会清空选择。
4. 点击“归档所选”核对所有文件，包括筛选后暂时隐藏的选择。确认前请暂停编辑和同步。点击“停止”会保留已经完成的移动。
5. 在“归档记录”中点击“撤销”并核对该批次。文件内容变化或原路径被占用时跳过，解决冲突后可以重试。撤销不会清除空目录。

按 Ctrl（Mac 上为 Command）搭配 B 显示或隐藏侧栏，F 聚焦搜索框，R 刷新结果。Esc 关闭确认窗口。

## 限制和恢复

- 请使用可信、可写的本地普通目录。跳过链接、常见系统和应用内部目录、部分项目目录、隐藏文件、不支持的格式及部分敏感文件名。规则不能识别所有隐私文件，请核对清单。单次预览最多 10,000 个候选文件和 100,000 个目录项。
- 优先使用硬链接，必要时先复制到临时文件并校验。移除源文件前会核对内容。请为最大文件预留空间。跨文件系统时，扩展属性、备用数据流或权限可能变化。重要文件请保留备份。
- 记录位于本地应用数据目录下的 FileSort/history-v1，Windows 下位于 %LOCALAPPDATA%。记录含路径、大小、时间、哈希和完成标记，不保存文件正文。请保护该目录，删除记录会失去撤销依据。
- 逐个文件处理。异常断电、写入中断或同时编辑可能留下两份副本，或出现已移动但未记录的文件。重试前请核对两处目录和归档记录。移动期间请勿直接关闭应用。

## 运行与构建

Windows 便携版请完整解压 ZIP，保留同目录的 WebView2Loader.dll，双击 FileSort.exe。需要 WebView2 运行时。应用未进行代码签名。

源码构建需要稳定版 Rust 和 Tauri 2 的平台依赖，测试需 Node.js。Linux 需安装 GTK 3 和 WebKitGTK 4.1 开发包。各平台构建步骤见 [.github/workflows/check.yml](.github/workflows/check.yml)。在项目根目录执行以下命令。

    cargo test --locked --no-default-features
    node tests/messages.cjs
    node tests/ui.cjs "/path/to/chrome"
    cargo build --release --locked

浏览器测试使用模拟接口和示例数据，Rust 测试使用临时文件夹。运行 target/release/FileSort（Windows 带 .exe 后缀）。核心和界面源码分别位于 src/ 和 ui/ 目录。

## 版本、下载与恢复

点击侧栏的“版本与更新”，按需访问 GitHub 稳定版。Windows x64 便携版可以启动版本管理窗口。确认路径，完成任务并退出应用，输入 YES 后才更换主程序。下载包使用 GitHub 发布附件提供的 SHA-256 核验。摘要检查不等于代码签名。若第三方依赖变化，请单独解压完整包。

上次的可执行文件会保留在 Versions 目录。可在版本窗口选择回退。如果程序无法启动，先退出所有实例，把当前主程序另存，再将 Versions 下所需的文件复制回应用目录并恢复原文件名。此回退仅覆盖主程序，不迁移或恢复用户数据。首次安装没有旧版本。

主分支运行打包检查。推送与源码版本匹配的 vX.Y.Z 标签，所有必需平台测试、构建成功后自动发布正式附件。Windows 程序未签名，macOS 使用临时签名且未经公证。

## Windows 技术方案

下列双语文档是共享技术库针对 FileSort 0.5.0 的审核副本。复用前请核对适用版本、验证范围和恢复步骤。

[桌面图标与恢复](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-desktop-icon-recovery.md) · [拖入与拖出](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-webview2-drop.md) · [托盘与退出](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-tray-lifecycle.md) · [空闲内存](https://github.com/yemuysy/filesort/blob/v0.5.0/docs/engineering/windows-webview2-memory.md)
