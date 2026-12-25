# Eddie 架构总览

状态：开发中，已接入离线工作区与设置，实机待验　　最后更新：2026-12-25

Eddie 是独立的桌面应用。文件目录、文档状态、助手面板和改动视图围绕同一个工作区组织。没有安装助手、没有网络或缺少语言 SDK 时，仍应能打开、编辑和保存文件。

## 当前仓库

`src-tauri` 打包 `apps/desktop/dist` 的离线产品资源。只有本地 Eddie 窗口能调用 `request`，Tauri 权限清单、导航策略和请求入口共同限制调用源。默认没有文件系统、Shell 或网络插件权限。`eddie-host` 接收系统选择器交付的本地路径，按窗口、项目代次、文件身份管理访问。目录句柄和实际路径留在宿主，切换撤销未完成请求的授权。`tests/e2e` 保存跨界面检查。

`packages/eddie` 提供 TypeScript 模板的版本入口，`crates/eddie-core` 使用 Serde 并引用 `contracts/` 下的版本化工作区与命令协议。`make check` 校验两端清单、包边界、Biome、各实验的类型、资源构建、Rust 代码、本地测试与文档。`apps/desktop` 包含 [T114 只读试用](research/desktop-trial.md)，调用 `tests/live` 的终端控件，共享一个 Tauri 程序。Rust 只按固定清单读取 S7，目录、选区与只读差异留在窗口。独立的 [T105 验证窗口](research/desktop-probes.md)只读取固定样本，由 Rust 校验编号和分块范围，CodeMirror 持有临时状态，不写回磁盘。[内置终端实验](research/runtime-probes.md#t106-终端原型)位于 `tests/live/`，在合成目录启动用户指定的原版 CLI。Rust 持有单个 PTY，WebView 逐块拉取字节交给 xterm.js，不解析对话、保存输出或代答审批。[虚拟树对比](research/ui-probes.md)仅在 `benchmarks/ui` 依赖两个候选框架。[跨端契约与存储实验](research/foundation-probes.md)的生成器和 SQLite 只处理合成向量。实验模块不进入模板包。详见[模板验收](research/template-evidence.md)。

设置定义和有效值计算在 `eddie-core/src/catalog`。`eddie-host/src/settings` 绑定窗口、根、键和值，签发限时单次票据。写入使用 macOS 同目录交换、核验被换出内容并读回。

桌面由 `apps/desktop/src/main.ts` 组装。`shell` 管布局、图标与快捷键，`workspace.ts` 维护窗口内的当前根，`commands` 复用本地注册表，`settings` 向宿主请求预览与回执。用户选择项目时由 `src-tauri/src/picker.rs` 调用 AppKit，`router.rs` 把有界并发请求交给宿主。配置与菜单代码独立于任何助手。

目录服务 `eddie-host/src/files` 每次只扫描一层，使用目录句柄枚举，按名称自然排序、过滤并缓存页面。窗口轮询已展开目录的修订，不递归监听整个磁盘。

`eddie-host/src/search` 的查询按根和请求隔离，至多同时运行 6 个扫描线程，结果通过有界队列按批返回。文件名索引在查找时生成，按根、可见性和目录范围短时缓存，不写入磁盘。搜索界面始终核对请求和当前代次。

文档由 `editor/model.ts` 管理唯一正文和撤销栈，`pane.ts` 的 CodeMirror 视图分别持有选区、滚动和折叠。宿主 `documents` 通过真实身份和路径登记持有窗口、租约与基线，其他窗口只能取得只读快照。目录、检索和回跳复用 `Editor.open`。

`apps/desktop/src/languages` 复用语言清单并按需加载词法规则。`eddie-host/src/symbols` 只在用户查询时建立近似索引，按根和文件修订缓存最多 1024 份、估算 4 MiB 的声明。窗口在文档或语言变化后丢弃旧结果，同根新请求取消上次查询。

`eddie-host/src/lsp` 使用 `framing` 的限时管道联络清单内的程序。`service` 管理每根的服务与取消，`negotiate` 协商能力，`client` 保持打开文档和增量版本，`uri` 核对实际文件。窗口侧只取得工作区相对路径和转换后的 UTF-16 位置。见[语言服务](specs/languages.md)。

宿主的 `recovery` 服务在应用私有目录按写入租约生成独立编号，SQLite 事务提交后才确认恢复点。窗口 `recovery/queue.ts` 合并待写版本，关闭、切换、退出时核对未保存内容。切换时放弃的记录在新工作区生效后删除，取消选择仍保留。

终端原型和产品共用 `eddie-host/src/pty` 的 macOS 伪终端与粘贴编码。产品的 `panels` 按窗口、根和启动实例隔离进程，`apps/desktop/src/terminal` 使用 xterm.js 展示受限滚动历史。单次最多拉取 16 KiB，渲染回执后再取，输入串行排队，不持久化终端正文。

`changes` 在助手启动前保存可比较的状态，`eddie-core/src/review` 根据已知前像判断能否恢复，并计算保留行尾的差异。`eddie-host/src/changes` 持有预览与本地日志，复用文档写入锁和原子替换。`apps/desktop/src/changes` 在写入前核对打开文档、写入后回读，保留本地撤销历史。详见[改动查看与撤销](specs/review.md)。

`eddie-host/src/git` 使用已授权工作区目录句柄和受限参数调用系统 Git。Git 写入在 `git/service` 产生单次确认，在 `git/index` 锁定索引，提交与本地分支切换独立预检。`debug` 和 `lsp` 复用 `framing` 的有界消息传输。调试适配器独立管理启动预览、暂停身份、断点、条件求值和进程清理。`process` 约束非交互子进程的输出、等待时间和进程组。`src-tauri/src/router/message.rs` 定义界面请求，处理逻辑按领域委托给宿主。

## 目标分层

```mermaid
flowchart TB
  UI["桌面界面 · 文件树 / 文档视图 / 助手面板 / 改动 / 设置"]
  Shell["Tauri 桌面壳 · 窗口与 IPC 校验"]
  Host["Eddie 宿主 · 工作区、调用权限与进程生命周期"]
  Core["核心规则 · 文件身份、版本、引用、事务与命令"]
  Local["本地服务 · 文件、搜索、Git、状态存储"]
  Tools["按需工具 · LSP / DAP / PTY"]
  Agents["内置终端 · 官方 claude / codex / 其他 CLI"]
  Otto["编辑器操作 · 独立 Otto 宿主"]
  UI --> Shell --> Host
  Host --> Core
  Host --> Local
  Host --> Tools
  Host --> Agents
  Host --> Otto
```

图中箭头表示调用方向。事件沿已授权的返回通道传递，核心规则不依赖 WebView、操作系统对象、模型和网络。跨组件通过有版本的消息契约交互。只有在实际组件建立时新增目录。

| 规划位置 | 负责的内容 | 不允许越过的边界 |
|---|---|---|
| `apps/desktop/src/` | 编辑状态、选择、视图、键盘、命令入口、终端与改动交互 | 不持有长期凭据，不直接执行系统命令 |
| `packages/eddie/src/` | 浏览器侧可复用的类型化接口与纯函数，按消费方需要扩展 | 不引入桌面壳和 Node 文件接口 |
| `src-tauri/` | 窗口、打开文件事件、平台权限、IPC 参数与调用方校验 | 不堆放工作区、工具和审查规则 |
| `crates/eddie-core/` | 与界面无关的身份、策略、合并、事务与命令规则 | 不启动服务或后台线程，不读真实账号配置 |
| `crates/eddie-host/` | 文件、索引、存储、Git、权限、PTY、面板进程和运行状态 | 不解析 CLI 对话，不读取其凭据与历史 |
| `apps/otto-host/` | 使用固定发布包，注册有限工具，托管模型会话、审批和关闭 | 不复制内核，不从用户打开的项目加载宿主执行代码 |
| `contracts/` | 两端实际共享的数据结构与版本，变更时提交双方契约测试 | 不为尚无调用者的系统预建通用协议 |
| `tests/`、`benchmarks/` | 跨组件、实机、故障与资源测量 | 不提交真实仓库、用户历史、令牌和未脱敏日志 |

## 关键链路

1. **阅读。** 系统打开事件交给窗口，宿主绑定工作区并签发有限访问。当前文件和可见目录优先返回。索引、语法、Git、语义服务各自取消和回收，不能阻塞第一屏。
2. **选区与目录。** 编辑器捕获选区，宿主核对根与范围，把路径或文本写入指定面板的输入框，由用户提交。输出中的路径经宿主解析后打开源行。
3. **改动。** 面板启动时记录基线，CLI 写盘后与基线、当前磁盘和缓冲区比较。每次写入复核权限与版本，结果记入逐文件日志。意外退出后核对已发生的动作再允许用户继续。
4. **设置。** 本地命令先查元数据。自然语言请求按需启动 Otto，从注册目录选动作。导航读回实际焦点，修改先预览再由 Eddie 确认、执行并回读。操作不会自动携带编程助手的聊天。
5. **退出。** 停新任务、落恢复点、撤销授权、注销监听、释放租约并关闭自有进程。仍有 CLI 运行时先提示，确认后结束。

## 数据和依赖

| 数据或服务 | 目标所有者与位置 | 不可用时 |
|---|---|---|
| 文件正文、边界和版本 | 用户磁盘与[唯一可写窗口的编辑缓冲](decisions/0003-document-ownership.md)，恢复记录在受保护的应用数据目录 | 保留最后完整内容，允许对比和另存 |
| 设置 | Eddie 类型化配置，用户与项目分层，见[Otto 操作](specs/otto.md) | 显示无效项和来源，保留上次有效快照与修复入口 |
| 布局、面板启动方式、改动基线、恢复记录 | 本地按用户和工作区隔离，SQLite 为候选。正文最少留存，敏感副本需保护和清理 | 存储失败明确提示无法保证恢复，原件不覆盖初始化 |
| 模型账号与密钥 | 使用官方授权机制，Eddie 自有凭据只经环境或系统钥匙串传递 | 关闭受影响能力，本地编辑可用 |
| 语言工具、Git、调试器、终端 | 宿主按需发现，按工作区与信任域管理进程 | 说明缺失组件和影响，提供本地阅读、搜索或只读差异 |
| Claude Code、Codex 等官方 CLI | 账号、历史、权限和工具配置都由 CLI 保存，Eddie 只保存启动方式与工作目录 | 面板显示缺失或退出原因，本地编辑不受影响 |
| Otto | 固定版本与 SHA-256 的发布包，独立会话、模型策略与命令权限 | 保留本地搜索、设置、资源页和所有手工入口 |

开发采用 Tauri、CodeMirror、直接 DOM 和 xterm.js。桌面技术栈、存储和提供方入口仍需通过[开发计划](plans/editor.md)的实测验收。决策依据见[桌面底座](decisions/0001-desktop-stack.md)与[助手接入](decisions/0002-agent-integration.md)。
