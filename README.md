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

## 阅读改动

- 点击文件名查看全文。双击隐藏侧栏，Esc 退出专注阅读。在文件列表用 ↑ 和 ↓ 切换文件。
- 选择 .cpp 筛选 C++ 源码（含 .cc、.cxx），选择 .h 查看头文件。按路径搜索可以区分同名文件。
- 左下角按改动函数定位，右侧缩略图定位到文件行。F7 和 Shift+F7 跳转改动，Ctrl+F 搜索代码。
- 全文保留全部上下文，局部折叠未修改行。统一与并排可独立切换。空白按钮控制行首行尾空白差异的显示。
- 工作区每 5 秒检查一次状态，F5 手动刷新。分支页点击分支查看其历史，不切换工作树。远程分支和领先落后数取自本地已有的远端引用，不执行 fetch。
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
