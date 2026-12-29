# Eddie 开发指南

供开发者与编码智能体使用。通用工程约定见 Pixeldooooog 的 `standards/`，工作流见 `08-agents.md`。用户在对话中的明确指示优先。

## 项目概览

Eddie 是面向开发者的轻量桌面代码编辑器，仓库类型为 `app`，处于发布前开发阶段。产品桌面入口、TypeScript 和 Rust 模板及阶段 1 验证原型彼此分开。目标体验、技术提议和验收均在 [文档索引](docs/README.md) 标出状态。

## 目录结构

```text
packages/eddie/      TypeScript 包，src/index.ts 为公开入口，test/ 为消费测试
contracts/           工作区与命令的 Rust 和 TypeScript 契约与共享样本
crates/eddie-core/   Rust 库，src/lib.rs 为公开入口，tests/ 为集成测试
crates/eddie-host/   工作区授权、本地文件、恢复、伪终端、Git、DAP 调试、语言服务、符号、改动事务与应用状态
apps/otto-host/      可选发布包校验、独立适配器与合成协议验证
apps/desktop/        产品 WebView 与独立的合成项目只读试用
src-tauri/           macOS 窗口、IPC 来源检查与路由
tests/integration/   合成程序与真实本地进程的集成测试
tests/e2e/           交互流程、状态检查与桌面走查脚本
benchmarks/          合成场景、语料生成、桌面、目录、虚拟树与契约存储诊断，生成物放在仓库外
tests/live/          官方 CLI 的 S7 试用与临时项目的真实语言服务核对
scripts/             依赖边界、文档检查、内部打包与签名验证
docs/                方案、计划、证据与操作指南
.agents/skills/      仓库流程，.claude/skills 指向此处
```

## 常用命令

在 Eddie 根目录执行。环境与输出见[开发指南](docs/guides/development.md)。

```sh
make setup         # 安装模板和实验的锁定依赖，启用提交钩子
make desktop-assets # 构建产品 WebView 和图标，不打开窗口
make internal      # 构建本机临时签名的 target/internal/Eddie.app、ZIP 和摘要
open target/internal/Eddie.app # 打开已构建的本机内部包
make desktop       # 启动本地 Eddie 产品窗口
make trial         # 合成目录试用，默认 Claude，另可传 PROVIDER=codex
make dev           # 监听 TypeScript 测试，Ctrl+C 停止
make check         # 类型、依赖边界、Biome、Rust 格式与 Clippy、测试和文档
make test          # 本地测试，含 PTY、存储中断、生成契约与静态渲染
make build         # 浏览器模块、Rust 开发库与桌面程序
bun benchmarks/fixtures/run.ts check  # 全量生成并复核固定样本
cargo run --locked --offline -p eddie-host --example language-check -- --synthetic go # 临时 Go 项目
cargo run --locked --offline -p eddie-host --example debug-check -- --synthetic # 仅临时项目
make probe-assets                    # 构建验证窗口和树对比资源，不启动窗口
bun tests/live/run.ts claude          # 仅手动在合成项目中试用
bun tests/live/run.ts codex           # 独立 S7，在新窗口手动启动
bun test packages/eddie/test/index.test.ts
cargo test --locked -p eddie-core --test version
```

发布前逐项核对[平台证据](docs/research/platform-evidence.md)和[独立验收](docs/research/user-acceptance.md)。本机内部包不代表分发、实机体验或整体预算通过。

## 架构边界

1. `packages/eddie` 只能引用自身源码，`apps/desktop` 的允许依赖在 `scripts/checkDeps.ts` 中声明。Rust 核心库不依赖桌面壳。引入新组件时先明确负责的事实、调用方向和测试，更新边界检查。
2. 目标架构中，编辑器维护文件身份、文档版本和写入权限。目录树、助手面板、改动视图通过同一套工作区接口定位文件。
3. Claude Code、Codex 以官方 CLI 在内置终端运行，不改造其界面，不解析其对话，不读取其凭据与历史。**Eddie 不得自动提交输入**，不得默认使用跳过审批的参数。选区联动须可见、可关闭。
4. Otto 通过固定发布包和校验和接入。编辑器命令、页面定位和修改策略属于 Eddie，**不复制或链接 Otto 源码**。

## 工作流

先读[索引](docs/README.md)、[架构](docs/architecture.md)、相关规格与[开发计划](docs/plans/editor.md)的进度。核对分支、提交、工作树与用户授权范围。

- 文字修订直接检查。局部行为修复先补失败测试，然后修复、同步文档并检查。
- 新能力或跨会话工作遵循需求、设计、门禁、任务、验证、交接流程。重大方向写 ADR，明确提议与接受状态。
- 交接时更新计划进度，记录版本、未提交改动、证据和下一项操作。设计讨论本身不启动功能开发。

## 文档同步

| 变更 | 同步位置 |
|---|---|
| 模块、关键流程和依赖方向 | [架构](docs/architecture.md) 与对应 `docs/specs/` |
| 目录、选区、助手面板与改动 | [文件与面板](docs/specs/agent-workspace.md)、[接入](docs/specs/agent-runtime.md)、[改动](docs/specs/review.md) |
| 命令、目录结构、工具链 | 本文、[开发指南](docs/guides/development.md) |
| CI、发布 | [发布边界](docs/guides/release.md) |
| 用户可见行为 | CHANGELOG 的 Unreleased，涉及 README 时同步中英文 |
| 进度、实测、新增或移动文档 | 开发计划、对应证据、[索引](docs/README.md) |

## 技能路由

| 情况 | 使用仓库技能 |
|---|---|
| 代码、配置、命令或目录调整后，准备提交 | `docs-sync` |
| 计划阶段的任务全部完成 | `phase-closeout` |

## 编码约定

遵循 `standards/05-coding.md`。注册和窗口入口只组装服务，文件、命令、会话、审批和写入各自维护状态。
跨进程消息校验后再使用。区分磁盘版本、编辑版本、会话快照，避免异步返回覆盖新内容。每个监听、队列与子进程都要有容量或超时边界以及明确的释放路径。

## 测试要求

- 行为测试引用规格编号，覆盖取消、过期结果、越权和故障恢复。操作文件时使用临时目录或专用样本。
- 本地夹具、真实子进程、真实模型、桌面人工走查、性能实测分别记录。外部账号和真实仓库内容不进入自动化测试。
- **不得为通过检查而跳过、放宽或删除测试。**

## 兼容性

发布前按当前约定实现。任何已存在的用户文件、未保存恢复记录和本地设置都应保留，版本不支持时给出可恢复的错误。

## 授权边界

- **直接做**　按当前请求读取、编辑工作区、运行本地检查，获授权后在当前分支本地提交。
- **先问**　未获授权的新增依赖、跨包重构、公开契约或存储格式变更、创建分支或工作树、调整 CI 和发布、调用付费服务。
- **绝不**　未经当前对话明确要求推送、打标签、发布或修改远程设置。不得提交密钥、真实会话、个人路径、生成产物或改写已推送历史。

## 完成与汇报

使用“完成、部分完成、需要决定、受阻”之一，说明改动、验证与证据级别、文档、未完成项和风险。阶段完成要求检查通过、文档与实际行为一致、证据可以复核。

## 经验

<!-- 记录经用户纠正、可复现且可执行的仓库特有约束。 -->

## 可选适配器

`apps/otto-host` 仅用发布包，准备与协议自检见[开发指南](docs/guides/development.md#可选的-otto-运行时)。常规检查不依赖私有包和模型。

## 可靠性检查

`python3 tests/faults/matrix.py` 组合隔离故障测试。宿主三项目实测和八小时验收区别见[资源证据](docs/research/performance-evidence.md)。
