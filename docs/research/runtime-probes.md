# 阶段 1 官方 CLI 接入核查

状态：T102 已核查，T106 和 T107 原型与公开命令已运行，真人验收待补　　最后更新：2026-12-25

## T110 阶段基线

2026-12-25 汇总。初始版本 `d771ef3`。选型决定见 [T115](../decisions/0001-desktop-stack.md#t115-建议与授权)。桌面与性能见 [T105](desktop-probes.md)，本地构建见 [T109](template-evidence.md#t109-混合检查)，合成项目入口见 [T114](desktop-trial.md)。

| 能力 | Claude Code 2.1.357 | Codex 0.174.0 |
|---|---|---|
| 本机 PTY 版本与帮助 | 实测成功，参数 manual | 实测成功，只读与按需申请 |
| 主动插入与回跳 | 已接入，字节与位置夹具通过 | 共用实现，单独创建样本 |
| 选区或差异自动联动 | 当前不支持 | 当前不支持 |
| 登录、订阅与真实输入框 | 未验 | 未验 |
| 用户审批、真实修改、继续会话、中文与终端体验 | 未验 | 未验，按需申请不能保证逐次询问 |

不记录终端内容，不代用户答复。后续实现与验证都不改变本次实验的证据等级。

## 核查范围

按[决策 0002](../decisions/0002-agent-integration.md)和[面板约束 AG-1 至 AG-7](../specs/agent-runtime.md)分别判断以下动作。不能把其中一种的许可推给另一种。

| 动作 | 实际数据流 | 核查问题 |
|---|---|---|
| 在内置终端启动 | 用户单击启动本机已安装的官方交互式 CLI。CLI 连接服务并管理登录、订阅与权限，Eddie 仅提供终端 | 第三方编辑器托管交互式进程有何限制，个人订阅与组织账号分别适用哪些条款 |
| 用户主动插入 | 用户选择路径、范围或正文，写入指定面板的输入框，用户自行检查并提交。仅识别输出中的文件位置用于回跳 | 用户触发的粘贴、位置链接与自动化调用、提取输出的界限 |
| Claude 编辑器联动 | 用户开启后让本机 CLI 接收选区并与编辑器交换差异 | 官方是否为第三方编辑器公开连接方式、授权范围和可验证的协议 |

本次范围不含打包分发 CLI、代用户登录、读取或转交令牌、代理服务请求、调用非交互接口或接管历史。第三方 CLI 的许可另查，两家结论不能外推至其他工具。

## 本机静态复核

2026-12-24，基线 `d771ef3`，macOS 27.3 arm64。使用空的合成目录和临时用户目录，仅查看版本、帮助和已安装官方扩展随附的说明。未运行登录、状态查询、交互会话、模型请求或 IDE 握手。以下观察均不能证明第三方使用获准。

| 入口 | 观察 | 证据边界 |
|---|---|---|
| Claude Code 2.1.357，`auth login --help` | `--claudeai` 标为默认的 Claude 订阅入口，`--console` 提示按 API 使用计费，另列 `--sso` | 不能据此判断用户套餐或 Eddie 可复用订阅 |
| 同版 `claude --help` | `--ide` 只描述恰有一个有效 IDE 时在启动时自动连接 | 没有定义有效 IDE、授权第三方服务端或说明选区与差异能往返 |
| Codex CLI 0.174.0，`login --help`、主帮助 | 列出设备认证、API 密钥和访问令牌入口。主帮助未列出同名 `--ide` 参数 | 未检查账号或可用额度。交互联动能力留给 T107 |
| Claude Code 扩展 2.1.347 与 Codex 扩展 26.1212.32238 的 README | 前者介绍 VS Code 内使用终端及账号选项，后者说明 ChatGPT 登录，随附 LICENSE 指向 OpenAI 条款 | 仅说明各自的官方扩展，不能代替 CLI 的服务条款 |

复核示例在临时目录中运行，只向 CLI 传入帮助或版本选项。用前先定位本机可执行文件，避免从合成项目解析命令。

```sh
(
  set -eu
  claude_bin="$(command -v claude)"
  codex_bin="$(command -v codex)"
  probe="$(mktemp -d /private/tmp/eddie-t102.XXXXXXXX)"
  trap 'rm -rf -- "$probe"' EXIT
  mkdir "$probe/home" "$probe/shop" "$probe/tmp"
  cd "$probe/shop"
  public_help() {
    env -i PATH="/usr/bin:/bin:/usr/sbin:/sbin" HOME="$probe/home" TMPDIR="$probe/tmp" \
      CODEX_HOME="$probe/home" CLAUDE_CONFIG_DIR="$probe/home" DISABLE_AUTOUPDATER=1 \
      DISABLE_TELEMETRY=1 CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 "$@"
  }
  public_help "$claude_bin" --version
  public_help "$claude_bin" --help
  public_help "$claude_bin" auth login --help
  public_help "$codex_bin" --version
  public_help "$codex_bin" --help
  public_help "$codex_bin" login --help
)
```

## 官方来源与判定

2026-12-24 在 macOS 的 Safari 阅读以下官方页面。命令行 DNS 解析失败，网页抓取工具因解析结果为保留地址拒绝访问。已通过浏览器直接核对正文，包含 Claude Code 法律说明的 [Markdown 原文](https://code.claude.com/docs/en/legal-and-compliance.md)（当次文件 SHA-256 为 `3c020684cf9806f3430bcf77b051baa696c992f21eccc4ba9e6ef40f02a3b8d4`）。未把第三方文档副本收入仓库。以下为这次试验的工程判断，适用范围限于上表，不构成对任意账号、地区或分发方式的保证。

### Claude Code

| 一手证据 | 对 Eddie 的约束 |
|---|---|
| [产品中运行 Claude Code](https://code.claude.com/docs/en/legal-and-compliance#can-customers-offer-claude-code-in-their-products) | 除另有双方约定，产品方需同意商业条款。使用原版程序，不能修改或限制任何内建认证方式。每位用户自行认证，直接承担自己账号的用量，产品方不能代付、转售或中转。可用纯文本如实描述，不能把官方名称或标志用作自己的产品、功能或公司品牌，不能暗示背书 |
| [认证与凭据使用](https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use)、[登录说明](https://code.claude.com/docs/en/authentication)、[CLI 参考](https://code.claude.com/docs/en/cli-reference) | 官方明确保留终端用户用自己订阅登录未改动的 Claude Code 的情形，含上述托管场景。禁止 Eddie 自建 Claude.ai 登录、中转凭据、以用户订阅替其发请求。由 CLI 处理订阅、Console API 计费或受支持云服务。不得从“已登录”猜测实际计费渠道 |
| [个人条款](https://www.anthropic.com/legal/consumer-terms)（2025-10-08 生效）§2、§3，适用于 Free、Pro、Max、Ultra | 不共享账号，不逆向、不抓取，不以服务开发竞争产品。除 API key 或明确许可外不通过自动或非人方式访问。原型限用户自主操作，程序只响应用户的插入指令，不能启动批量会话、自动提交或代答审批 |
| [商业条款](https://www.anthropic.com/legal/commercial-terms)（2025-06-17 生效）A.1、D.1–D.4 与[专项条款](https://www.anthropic.com/legal/service-specific-terms)（2026-08-31 生效），涉及产品提供方及 Team、Enterprise、API 使用 | 须满足地区、使用政策、适用的组织管理与告知要求，不得逆向、复制或通过访问服务开发竞争服务等。2026-12-24 用户已确认产品运行条件自行处理并满足。未代为同意任何条款，未检查个人或组织合同 |
| [CLI 参考](https://code.claude.com/docs/en/cli-reference)的 `--ide`、[VS Code](https://code.claude.com/docs/en/vs-code) 和 [JetBrains](https://code.claude.com/docs/en/jetbrains) 的连接与安全说明 | 参数只描述连接一个有效 IDE。官方 JetBrains 插件可通过 `/ide` 连接，文档将读取选区、打开差异描述为内部 RPC。未找到允许 Eddie 实现这些内部接口的公开契约或明确授权。不能从“可连接”推导出“允许仿制” |

**结论**　按用户确认的前提，可做保持原版的交互式终端试验。Eddie 自建 `--ide` 端点的许可和兼容性均未证实，阶段 1 不冒充官方插件、不逆向、不连接其他运行中的编辑器。此项记作当前不支持，不能算选区或差异往返通过。T106 记录这一限制及真实终端结果。保留[决策 0002](../decisions/0002-agent-integration.md)的用户主动引用插入路径。

### Codex

| 一手证据 | 对 Eddie 的约束 |
|---|---|
| [CLI](https://learn.chatgpt.com/docs/codex/cli)、[认证](https://learn.chatgpt.com/docs/auth)（由 developers.openai.com 的 CLI、Auth 入口跳转）、[使用 ChatGPT 计划](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan)的终端和适用条款章节 | 用户可在项目终端交互启动 `codex`。本地 CLI 可用 ChatGPT 或 API key，浏览器登录回到 Codex。API 使用单独计费，计划额度、管理策略和席位影响可用性。这里不使用自动化执行模式、企业访问令牌或 ChatGPT 账号接入 Eddie |
| [个人使用条款](https://openai.com/policies/row-terms-of-use/)（2026-01-01 生效）Registration and access、Using our Services | 禁止共享凭据、改造或分发服务、自动或程序化提取数据与输出、绕过限制。不得将终端作为采集模型输出、导出会话或自动投递给另一助手的接口 |
| [服务协议](https://openai.com/policies/services-agreement/)（2026-01-01 生效）§2.2、§3.1–3.3 | 组织及 API 用户受相应协议约束。禁止共享登录、转售账号或逆向。API 集成权限不能推出 Eddie 能接管用户的登录或工作区权限 |
| [服务专项条款](https://openai.com/policies/service-terms/)（2026-12-14 更新）§4、§14、§15 | 生成代码仍可能涉及第三方许可证。使用者负责指令、授权及监督。开发者自行集成 Sign in with ChatGPT 还有独立条款，本次没有这项集成 |

**结论**　官方指南支持交互式终端使用。核对的页面未见明确禁止用户在第三方本地终端运行本机原版 CLI 的条文，也未给 Eddie 专门授权。T107 可按已授权范围验证。仅由用户主动将引用写入当前终端输入框。路径回跳限用户指向的可见位置，按需本地定位，不批量抽取、不留存或转送输出。未找到针对路径回跳的专项许可，扩大处理范围前需复核。

### 实测边界

- T102 完成的是公开资料和版本核查。用户确认满足产品运行条件不等于已验证本机订阅、账号权限或模型调用。真实交互仅在合成项目中，逐项标识用户操作和自动检查。不要用个人订阅做无人值守的服务调用。
- 两家均不得把输入中的换行解释为提交。未开启安全粘贴模式时拒绝多行插入。控制字符、面板代次和敏感内容按 [AG-1 至 AG-7](../specs/agent-runtime.md) 与[插入规则](../specs/agent-workspace.md#插入规则)处理。人按回车前如已提交，立即按[阶段 1 通过条件](../plans/editor.md#阶段-1-先验证最影响选型的风险)停下重新决策。
- 若改变为代登录、捆绑二进制、远程托管、后台代理或结构化对话采集，以上判断不适用。重新核查相关条款，不得用本报告替代发布审核。

## T106 终端原型

2026-12-25，以 T105 `faf1600` 为基线，macOS 27.3.1 arm64，工具链同[桌面实验](desktop-probes.md)。`tests/live/` 使用本机 PTY 与 xterm.js，滚动历史限 3,000 行，输出每次最多 16 KiB，每次渲染完才拉下一块。输入队列上限 64，引用一次最多 16 KiB，禁止控制序列。CRLF 按行归一化。换行和制表符仅在宿主、xterm 均识别到括号粘贴且 PTY 不处于规范行模式时写入。普通文本与用户回车分开。只启动显式指定的本机程序，找不到即提示。窗口关闭前提示停止，显式停止先向自有进程组发 HUP，80 ms 后清理该组并回收直接子进程。自行脱离进程组的程序尚未验证。

| 证据级别 | 结果 |
|---|---|
| 本地夹具 | 7 项 Rust 和 1 项 Bun 检查通过，覆盖代次、路径来源、启动参数、控制序列、粘贴边界及提交键隔离 |
| 真实 PTY | 其中两个 Rust 用例用 `stty`、`cat`、`dd` 验证 Unicode、原始字节、无额外回车、缩放至 121 × 37、失效代次与退出。没有把回显程序当成官方输入框 |
| 真实 Claude 进程 | 首次启动器没有将合成根传给子进程，返回 sample.missing，修复并重跑。用空临时 HOME 与配置目录，`bun tests/live/run.ts claude --public-help` 启动真实 PTY，分别执行 `claude --permission-mode manual --version` 和同参数的 `--help`，均退出 0，版本 2.1.357，帮助包含 manual、--ide。没有接入第三方 IDE 联动 |
| 真实服务、桌面与用户判断 | 未发模型请求。账号、权限实际生效、原版输入框、重绘、中文、审批、中断与继续均待验。自动化不能代替用户操作。联动记不支持，走主动插入 |

### 手动复验

1. 从仓库根运行 `bun tests/live/run.ts claude`。启动器新建并复核独立的 S7，窗口显示 shop。选择启动后，确认 CLI 能用。需要登录时由用户自行完成，不提供凭据或聊天截图。
2. 在输入框空白时点插入路径，核对只出现 `api/orders/handler.go:42-61`。清除后测试已有草稿、中文空格路径、三行样本、缩放、滚动和中断。检查未按回车时没有提交。若自动提交，立即停止并保留故障信息。
3. 用拼音输入“订单”、取消候选、再输入“确认”。检查候选、字号变化后的光标位置及残影。由用户用少量请求要求只修改合成 handler.go 的第 52 行。先拒绝并检查文件未改，再单次同意并核对实际差异。中断新请求后退出，在同一窗口选择继续，核实仅恢复本次测试。
4. 继续使用 `claude --permission-mode manual --continue`，仅本次启动过对应 CLI 才允许。Eddie 不读取会话记录。关闭、异常退出、失效登录各自记录；不要为测登录失效退出个人账号。按 [I1–I4](../../benchmarks/scenarios.md#走查与失败用例)分列结果，不提交终端正文。

## T107 Codex 终端

2026-12-25，在 T106 `bdae93c` 后用同一套 PTY、窗口、输入与停止逻辑，另建 S7。未新增依赖。八项 Rust 检查与 Bun 输入测试通过。检查包括启动白名单与继续会话参数，但不证明官方 CLI 的实际审批结果。

| 证据级别 | 结果 |
|---|---|
| 真实 Codex 进程 | `bun tests/live/run.ts codex --public-help` 在空配置与临时 HOME 运行 PTY。版本 0.174.0，主帮助和 resume 帮助均退出 0，列出下方参数，未见 `--ide`。独立帮助命令提示临时配置目录不创建 PATH 别名，未向个人目录安装任何内容 |
| 权限含义 | 新建用 `codex --sandbox read-only --ask-for-approval on-request`。只读沙箱与按需申请权限是两个开关，后者由模型决定是否发起申请。当前帮助未见能严格强制每次写入前询问的模式。不能将参数可用记为审批通过 |
| 真实服务、桌面与用户判断 | 未登录测试或发出请求。原版输入框、多行粘贴、中文、审批拒绝与同意、重绘、中断、异常退出和继续会话均未实测。编辑器联动按不支持处理 |

运行 `bun tests/live/run.ts codex`，在新工作目录重复[手动复验](#手动复验)的第 1–3 步。只在已创建本次测试会话时使用继续，命令为 `codex resume --last --sandbox read-only --ask-for-approval on-request`，保留工作目录过滤，不传 `--all`。如果无法申请写入或要求切换模式，按原样记录，不关闭沙箱来通过测试。两个 CLI 的结果分开，遇误提交立即停止。
