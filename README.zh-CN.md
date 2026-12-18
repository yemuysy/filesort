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
