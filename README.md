# Git Preview

轻量的只读 Git 桌面浏览器。聚焦 C++ 全文件对比，在一份源文件里查看变更分布、定位改动函数，或切换为左右并排阅读。基于 Tauri 2、Rust、Vue 3 和 Monaco Editor。

## 快速开始

启动后选择本地 Git 工作目录，也可以在命令行将仓库路径作为第一个参数传入。请安装较新的 Git。Windows 需要 WebView2，macOS 可使用 Xcode 命令行工具或 Homebrew 提供的 Git，Linux 需要 WebKitGTK 和带文件选择器的桌面门户。

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 打开仓库 | Ctrl+O | ⌘O |
| 搜索代码 | Ctrl+F | ⌘F |
| 刷新状态 | F5 | ⌘R |
| 下一处 / 上一处改动 | F7 / Shift+F7 | F7 / Shift+F7，视键盘设置加 Fn |

## 切换仓库

- 点击左上角仓库名，按名称或路径搜索。用 ↑ 和 ↓ 选择，Enter 打开，Esc 关闭。点击星标收藏常用仓库，点击 × 只移除记录，保留本地文件。
- 选择「打开其他仓库」或按 Ctrl+O（macOS 用 ⌘O）添加仓库。再次启动时恢复上次打开的仓库，命令行指定的路径优先。路径失效时可从菜单移除记录或重新选择目录。
- 每个仓库分别记住页面、文件类型筛选、选中文件、历史分支与提交、全文或局部、统一或并排和忽略空白设置。原文件或提交已不在列表时显示可用的首项。切换仓库不会执行 checkout 或 fetch。
- Windows 便携版在工程或程序目录的 `.local/repositories.json` 保存路径和浏览设置，macOS 和 Linux 使用应用数据目录。记录不含源码或 Diff 内容。

## 阅读改动

- 点击文件名查看全文。双击隐藏侧栏，Esc 退出专注阅读。在文件列表用 ↑ 和 ↓ 切换文件。
- 选择 .cpp 筛选 C++ 源码（含 .cc、.cxx），选择 .h 查看头文件。按路径搜索可以区分同名文件。
- 左下角按改动函数定位，右侧缩略图定位到文件行。F7 和 Shift+F7 跳转改动，Ctrl+F 搜索代码。
- 全文保留全部上下文，局部折叠未修改行。统一与并排可独立切换。空白按钮控制行首行尾空白差异的显示。
- 定时检查和窗口重新获得焦点时只读取本地状态。点击刷新、按 F5 或在 Mac 上按 ⌘R 时，程序会对已配置的远端执行 Git fetch，更新远程跟踪分支，不合并、切换分支或修改暂存区和工作区。为避免影响其他 Git 操作，跳过会写入远程跟踪分支以外位置的抓取配置，不清理旧引用，不写 FETCH_HEAD。
- 点击分支名旁的状态标签检查远端。绿色「已与远端同步」表示检查时当前提交和远端上游提交一致，未提交的文件不影响这一判断。标签同时显示检查时间。未联网确认、Git 不支持抓取结果报告或远端分支已删除时，缓存一致不代表已同步。
- 历史页合并显示本地分支与上游分支的提交，标记当前 HEAD、远端最新及各自独有的提交。没有上游时只显示所选分支的历史。点击远程分支可单独浏览其历史。获取失败时保留本地可用的记录。
- 历史按 80 条分页。合并提交与第一父提交比较。已暂存比较 HEAD 和暂存区，未暂存比较暂存区和磁盘。相同文件可以同时出现在两个分组。

## 实现边界

文件标题优先采用 Git numstat，函数行数及改动块来自 Monaco 的行匹配，算法不同可能导致细节差异。Lezer 按新旧两版 C++ 语法树定位函数，超出 150 万字符的一侧跳过解析。宏、复杂模板、重载函数可能漏识别或合并。单侧超过 8 MiB、二进制文件、子模块不提供全文预览。支持 UTF-8、带 BOM 的 UTF-16 和 GBK 回退识别。冲突优先展示 HEAD 与工作区，缺少一侧对象的特殊冲突可能无法预览。

## 本地构建

需要 Node.js 24、npm、稳定版 Rust 和 [Tauri 各平台开发依赖](https://v2.tauri.app/start/prerequisites/)。在工程根目录运行以下命令。应用不需要 GitHub 账号。

```sh
npm ci
npm test
npm run desktop
```

| 平台 | 构建命令 | 输出 |
| --- | --- | --- |
| Windows | `npm run release` | `src-tauri/target/release/git-preview.exe` |
| macOS | `npm run package:mac` | `src-tauri/target/universal-apple-darwin/release/bundle/macos/Git Preview.app` |
| Ubuntu | `npm run package:linux` | `src-tauri/target/release/bundle/deb/` |

在 macOS 上构建通用应用前，先执行 `rustup target add aarch64-apple-darwin x86_64-apple-darwin`。调试当前机器架构可直接执行 `npm run desktop`。打包和运行仍需在相应系统验证。

Windows 可在独立 PowerShell 会话中执行 `.\build.ps1`，将便携版复制到工程根目录的 `GitPreview.exe`。该脚本把缓存和临时文件放在工程内，优先使用本地工具链。运行中的 Windows 便携版优先把 WebView2 数据存放在可写的 `.local` 下。

## 手动构建

进入 GitHub 的 **Actions → Desktop build → Run workflow**，选择平台并运行。默认选项 `macos-15` 生成包含 Apple Silicon 和 Intel 的通用应用。成功后在该次运行的 Artifacts 中下载。Mac 产物供测试，未经 Apple Developer ID 签名与公证。此工作流仅支持手动触发，推送代码时不会运行。

## 源码

- `src/` 包含 Vue 界面、Diff 阅读器和 C++ 函数定位。
- `src-tauri/src/` 包含只读 Git 调用、路径处理、编码识别及测试。
- 集成测试在 `.local/tests/` 下创建独立的示例仓库，不读取用户正在查看的仓库。
