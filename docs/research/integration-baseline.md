# 助手与桌面接入的本地证据

状态：本地静态调查已记录，真实接入未验证　　最后更新：2026-12-24

用于[桌面选型](../decisions/0001-desktop-stack.md)和[助手接入](../decisions/0002-agent-integration.md)。本次只核对公开入口、已安装扩展清单和 CLI 自述。未请求模型、登录账号、执行工作区任务或访问真实聊天内容。

## 可核实的事实

| 来源 | 当次版本与检查位置 | 观察 | 不能据此推出 |
|---|---|---|---|
| Codex CLI | 0.174.0，`codex app-server --help` 与 `generate-json-schema` | 默认 stdio，入口标记为实验性。存在 `thread/start`、`thread/resume`、`thread/fork`、`turn/start`、`turn/steer`、`turn/interrupt` | 版本永久稳定、能直接跟随编辑器选区、不同客户端自动共享所有状态 |
| Codex 事件 | 同一版本的 ClientRequest、ServerRequest、ServerNotification 与 TurnStartParams | 命令和文件有审批请求，存在 `turn/diff/updated`、`item/fileChange/patchUpdated` 等事件。输入类型中有文本与提及 | 差异是待应用建议、审批覆盖所有写入或有专用的未保存选区同步接口 |
| 已有线程 | 同一 CLI 的 `codex queue --help` | 可以按线程标识或准确名称排队。帮助明确提示恢复失败时排队命令仍可能成功 | 已经被客户端接收、执行成功，或可以把含敏感内容的选区直接放在进程参数中 |
| Claude Code CLI | 2.1.357，`claude --help` | 暴露结构化输入输出、部分消息、权限处理、插件目录、会话恢复和 IDE 连接选项 | 第三方产品能自动继承订阅、SDK 与官方插件完全等价、能接管正在运行的任意终端 |
| Claude Code VS Code 扩展 | 2.1.347，`anthropic.claude-code` 的 package.json、README | 要求 VS Code ^1.94.0。可附加选区与当前文件，有添加引用、按块审查和会话入口。未信任项目受限 | 自研编辑器能直接加载该扩展，或能在宿主外直接调用这些命令 |
| Codex VS Code 扩展 | 26.1212.32238，`openai.chatgpt` 的 package.json、readme | 要求 VS Code ^1.96.2，有加入对话、加入文件及侧栏命令，声明 `chatSessionsProvider`、`languageModelProxy` | 安装一个文本编辑组件即可获得完整扩展宿主或再分发许可 |
| VS Code | 1.151.0，应用内 product.json | 对上述 Codex 扩展列出两项提案 API | 所有 Code OSS 衍生产品均有相同权限和支持 |
| Otto | `core/otto` 本地 d882720，`packages/core/src/tools/toolRegistry.ts`、`packages/core/src/host/turnToolCatalog.ts`、`packages/server/src/cli.ts`、`packages/server/src/sessionServer.ts` | 可显式注册产品工具、按权限筛选，stdio 宿主通过 openSession 装配 | 某个已发布版本一定具备全部能力，或 Eddie 已完成接入 |
| Kevin | `apps/kevin` 本地 338ba3f，`packages/host/src/services/hostServices.ts` | 产品宿主组装已发布 Otto 服务。连接生命周期与产品有关 | 现有内部 HTTP 路由已承诺为稳定外部 SDK |
| Troy | `apps/troy` 本地 07ed8d0，Cargo.toml、docs/architecture.md | 本工作区有 Rust 与 Tauri 2 桌面分层先例 | 其性能、打包方式或前端选型能直接代表编辑器 |

## CLI 参数补充核对

2026-12-24 用同一版本的 `--help` 核对，只看参数，没有启动会话。

| CLI | 观察 | 不能据此推出 |
|---|---|---|
| Claude Code 2.1.357 | 有 `--ide`（恰有一个可用 IDE 时自动连接）、`--continue`、`--resume`、`--permission-mode` | 第三方编辑器可以使用该连接，协议稳定或有公开文档 |
| Codex 0.174.0 | 有 `resume`、`--sandbox`、`--ask-for-approval`。主帮助未见编辑器联动选项 | 交互界面内一定没有联动命令 |

## 如何复查

在独立临时目录生成与当前安装版本相符的协议，避免把本机生成内容误当成仓库契约。

```sh
codex --version
codex app-server --help
codex queue --help
schema_dir="$(mktemp -d)"
codex app-server generate-json-schema --out "$schema_dir"
printf '%s\n' "$schema_dir"
claude --version
claude --help
```

对照 VS Code 扩展目录的 `engines.vscode`、`enabledApiProposals`、`contributes.commands` 和配置项。不要读取个人配置、历史或凭据。只复查相关路径，仓库提交是当次本地快照。

## 仍需查证

本次外部文档访问受限。以下为正式评审的核验入口，未把链接内容当成已验证结论。

- [Codex App Server](https://developers.openai.com/codex/app-server/) 和 [Codex IDE](https://developers.openai.com/codex/ide/) 的当前会话、认证和集成约束。
- [Claude Code CLI](https://code.claude.com/docs/en/cli-reference)、[Agent SDK](https://code.claude.com/docs/en/agent-sdk/overview)、[VS Code](https://code.claude.com/docs/en/vs-code) 与[使用条款入口](https://code.claude.com/docs/en/legal-and-compliance)的第三方使用、账号、权限和分发边界。
- [ACP](https://agentclientprotocol.com/)、[Zed 外部 Agent](https://zed.dev/docs/ai/external-agents)、[VS Code 扩展宿主](https://code.visualstudio.com/api/advanced-topics/extension-host)的支持版本、接口差异和依赖许可。
- [Tauri 进程模型](https://v2.tauri.app/concept/process-model/)、[CodeMirror 指南](https://codemirror.net/docs/guide/)的能力与限制需结合实机实验核对。

[决策 0002](../decisions/0002-agent-integration.md)已改为在内置终端运行官方 CLI，上文 app-server、扩展宿主、Kevin 和 ACP 的内容只作背景。调查结论仅支持制定验证顺序。正式选型要用授权环境完成[阶段 1](../plans/editor.md#阶段-1-先验证最影响选型的风险)，包括拒绝权限、异常退出与继续会话。
