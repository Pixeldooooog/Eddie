<h1 align="center">Eddie</h1>

<p align="center">一款轻量桌面代码编辑器，面向需要与编程智能体一起阅读和审查代码的开发者。</p>
<p align="center"><a href="README.md">English</a> | 简体中文</p>

## 本机使用

Apple 芯片 Mac 上已有内部包时，运行 `open target/internal/Eddie.app`。首次从源码打包用 `make internal`。查看[平台核验结果](docs/research/platform-evidence.md)与[独立走查](docs/research/user-acceptance.md)。⇧⌘P 搜索“读屏”可以分别为当前助手或终端开启读屏支持。

⇧⌘P 查找“恢复中心”可跨项目核对副本和中断批次。“本机数据与隐私”支持逐项清理和预览诊断包。详见[资源实测范围](docs/research/performance-evidence.md)。

⌥⌘P 可离线查找设置。仅在准备好[可选 Otto 适配器](docs/research/otto-evidence.md)并明确点击后请求模型建议。

Eddie 正在开发，`make desktop` 启动本地 macOS 应用。仓库包含可运行检查的 TypeScript 和 Rust 工程模板、开发计划与验收条件。[macOS 测量原型](docs/research/desktop-probes.md)仅操作合成样本，[终端原型](docs/research/runtime-probes.md)可按需启动本机 CLI，`make trial` 可启动[合成项目只读试用](docs/research/desktop-trial.md)。`make internal` 生成[本机内部应用包](docs/guides/development.md#本机内部构建)，未做分发签名或公证。验证模板不需要 AI 账号或 Otto 私有包。

本地应用通过 ⌘O 打开单文件和文件夹，⇧⌘P 查找命令，⌘, 预览设置。重开项目需重新信任。左侧浏览文件树，⌘P 找路径，⇧⌘F 搜索当前根目录正文。

信任当前根后可编辑，⌘\\ 分屏，⌘S 保存，⇧⌘S 另存副本。编码、恢复与大文件阅读的实测范围见[编辑证据](docs/research/editor-evidence.md)。

⌘T 打开文件大纲，⌥⌘T 在当前根查找近似符号。可在状态栏手动切换语言。“语言工具”探测本机程序，受信任的项目可按需连接。F12 跳定义，⇧⌘M 查看诊断。可查阅[逐语言实测和限制](docs/research/language-evidence.md)。

在右侧新建 Claude Code 或 Codex。⌘L 插入路径与行范围，⌥⌘L 插入正文，⇧⌘L 返回面板。自行核对并在 CLI 中提交。[面板证据](docs/research/panel-evidence.md)列出范围与限制。

在左侧“改动”里选择助手会话或手动记录的起点，按目录查看并排或行内差异，勾选修改块后预览撤销。遇到磁盘冲突，可逐块合并到编辑区再保存。⇧⌘F 搜索后可预览跨文件替换，写入记录可从“改动”里打开。

可从“改动”勾选差异块、从“问题”选一条诊断、从终端选取文本，或从 Git 历史选择提交摘要。点击插入后核对目标助手和预览。

在左侧“Git”查看本地分支、提交历史与当前行作者。按块暂存或取消，核对实际暂存差异后提交。签名和钩子限制见[工作区规格](docs/specs/workspace.md)。

按 ⌃ 加反引号打开底部终端，也可右键目录新建独立 zsh。用 ⌘ 点击输出中的文件位置回到源代码。

点击行号旁的空白或按 F9 切换断点，F5 核对调试配置。需要另装调试适配器和相应系统权限，[本机实测](docs/research/tools-evidence.md)中 LLDB 已跑通合成 C 工程，Delve 启动被拒，缺少 Python 适配器。

## 文档

- [详细开发计划](docs/plans/editor.md) · [文档索引](docs/README.md)
- [文件目录与会话联动](docs/specs/agent-workspace.md)
- [架构总览](docs/architecture.md) · [性能目标](docs/specs/performance.md)

## 开发

在仓库根目录按[开发指南](docs/guides/development.md)准备好工具链，然后执行以下命令。

```sh
make setup
make check
make build
```

`make dev` 会监听 TypeScript 测试。 `make build` 构建浏览器模块、Rust 库和桌面程序。协作流程见 [AGENTS.md](AGENTS.md)，用户可见变化见[变更记录](CHANGELOG.md)。

## 许可证

[MIT](LICENSE)
