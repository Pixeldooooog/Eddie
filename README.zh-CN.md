<p align="center">
  <img src="assets/eddie.svg" width="100%" alt="Eddie 编辑器示意图，选中的两行代码以文件引用的形式插入 Claude Code。">
</p>

<h3 align="center">和 Claude Code、Codex 一起写代码时，文件树始终在手边。</h3>

<p align="center">
  <a href="README.md">English</a> · 简体中文 &nbsp; / &nbsp;
  <a href="#本地运行">本地运行</a> · <a href="docs/README.md">文档</a> · <a href="CHANGELOG.md">更新记录</a>
</p>

Eddie 是一款面向 Apple 芯片 Mac 的轻量代码编辑器。左边浏览项目，中间编辑代码，右边运行你熟悉的官方 CLI。阅读、搜索和编辑都不需要 AI 账号。

## 从选中两行代码到复核改动

假设同一笔订单被加载了两次。你已经找到了处理请求的函数，想让助手一起排查。

1. **找到函数。** 按 <kbd>⌘O</kbd> 打开目录，用 <kbd>⌘P</kbd> 找到 `handler.go`。还没决定是否信任项目时，可以先只读浏览。
2. **决定分享什么。** 在右侧启动 Claude Code，选中第 42–43 行。按 <kbd>⌘L</kbd> 插入文件路径和行号，或按 <kbd>⌥⌘L</kbd> 插入选中的正文。看清目标面板和预览后，自己在 CLI 里提交。
3. **顺着回答回到源码。** 按住 Command 点击终端输出中的文件位置，直接打开对应行。按 <kbd>⇧⌘L</kbd> 回到助手面板。
4. **让另一个助手复核。** 在「改动」里勾选相关差异块，按 <kbd>⌃⌘L</kbd> 选择 Codex，再插入差异。也可以先预览撤销结果，或在 Git 中按块暂存。

Eddie 在内置终端里运行本机安装的官方 CLI。登录、审批和提交都由你控制。只有主动插入时才会分享选区，Eddie 不会持续同步选区，也不会替你按回车。

## 本地运行

**开发预览** · 目标平台 macOS 15 及以上 · Apple 芯片 · [MIT 许可证](LICENSE)

先准备 Xcode 命令行工具、Python 3、Node.js、Bun 1.4.4 和包含 rustfmt、Clippy 的 Rust 工具链。具体版本与环境配置见[开发指南](docs/guides/development.md)。

```sh
git clone https://github.com/Pixeldooooog/Eddie.git
cd Eddie
make setup
make desktop
```

想直接从 Finder 打开应用，可以运行 `make internal`，再执行 `open target/internal/Eddie.app`。应用使用本机临时签名，目前还没有经过公证的发行版。

需要助手时，另行安装并登录 Claude Code 或 Codex。公开源码构建后即可离线查找设置。模型建议需要获取[私有 Otto 包](docs/research/otto-evidence.md)，并由你主动点击启用。

## 常用操作

| 想做什么 | 从哪里开始 |
| --- | --- |
| 读陌生项目 | <kbd>⌘T</kbd> 看文件大纲，<kbd>⌥⌘T</kbd> 查项目符号。按需连接[语言服务](docs/research/language-evidence.md)后，用 <kbd>F12</kbd> 跳到定义。 |
| 跨文件修改 | <kbd>⇧⌘F</kbd> 搜索、预览替换并选择修改块。保存前可以[对比与恢复改动](docs/research/review-evidence.md)。 |
| 排查报错 | 右键目录打开 zsh 终端。<kbd>F9</kbd> 设置断点，<kbd>F5</kbd> 核对启动配置。不同[调试适配器](docs/research/tools-evidence.md)的支持程度有差异。 |
| 找到设置 | 按 <kbd>⌥⌘P</kbd> 输入「字体大小」，修改前先看当前值和生效范围。 |
| 找回工作 | <kbd>⇧⌘P</kbd> 搜「恢复中心」，核对未保存副本和中断操作。搜「读屏」可分别开启终端的读屏支持。 |

## 参与开发

运行 `make check` 做本地检查，`make build` 构建桌面程序与 Web 资源。主要技术栈为 Rust、Tauri、TypeScript、CodeMirror 和 xterm.js。

[平台验证记录](docs/research/platform-evidence.md)与[独立使用者验收](docs/research/user-acceptance.md)分别列出了已测范围和待验项目。真实 CLI 完整交互、中文输入法、辅助功能和长时间使用的整机内存目标仍待验证。

[架构](docs/architecture.md) · [开发计划](docs/plans/editor.md) · [性能目标](docs/specs/performance.md) · [协作指南](AGENTS.md)
