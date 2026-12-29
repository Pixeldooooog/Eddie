# Eddie 文档

状态：生效　　最后更新：2026-12-29

当前有可本地构建的 macOS 桌面程序、工程模板和独立验证原型。各项产品规格保留原验收约定，完成程度按计划和证据分别标注。

**评审建议**　先读[完整使用过程与阶段表](plans/editor.md)，再看[目录如何与助手面板配合](specs/agent-workspace.md)。想知道最后怎么判断产品好不好用，直接看[验收场景](specs/product.md)。已确认的选择见[评审决定](plans/editor.md#评审时需要决定)，执行范围见[开发计划](plans/editor.md)。准备接手任务时核对[进度](plans/editor.md#进度)与[模板证据](research/template-evidence.md)。

## 计划与架构

| 文档 | 状态 | 解决的问题 |
|---|---|---|
| [开发计划](plans/editor.md) | 本机包已交付，实机与用户验收待补 | 需求、风险、阶段、任务、依赖、门禁、验证缺口与接手位置 |
| [架构总览](architecture.md) | 草稿 | 当前仓库和目标分层，数据归属、进程及关键调用 |
| [0001 桌面底座](decisions/0001-desktop-stack.md) | 开发路线已选，验收待补 | 轻量启动、原生交互、开发成本与扩展兼容之间的选择 |
| [0002 助手接入](decisions/0002-agent-integration.md) | 已接受 | 为什么用内置终端运行官方 CLI，以及 Otto 的边界 |
| [0003 文档归属](decisions/0003-document-ownership.md) | 开发规则 | 单一编辑窗口、恢复确认与跨窗口交接 |

## 产品规格

| 文档 | 状态 | 查阅场景 |
|---|---|---|
| [产品与验收场景](specs/product.md) | 草稿 | 从用户操作检查是否完成 |
| [文件目录与助手面板联动](specs/agent-workspace.md) | 草稿 | 布局、引用插入、选区联动、路径回跳 |
| [工作区与编辑](specs/workspace.md) | 草稿 | 文件、编码、预览、分屏、搜索、保存、Git、终端和调试 |
| [多语言与服务](specs/languages.md) | 开发中，部分语义实测 | 各语言能做到哪一层、工具何时启动和释放 |
| [官方 CLI 助手面板](specs/agent-runtime.md) | 草稿 | CLI 与 Eddie 的职责、能力表、进程和安全边界 |
| [改动查看与撤销](specs/review.md) | 宿主已验，窗口待验 | 会话基线、来源判断、冲突与安全撤销 |
| [Otto 与编辑器命令](specs/otto.md) | 草稿 | 设置定位、有效值、权限、撤销和资源诊断 |
| [性能与可靠性](specs/performance.md) | 宿主部分实测 | 目标预算、计时口径、进程树、语料和故障验证 |

## 指南与证据

| 文档 | 状态 | 用途 |
|---|---|---|
| [本地开发](guides/development.md) | 生效 | 准备、检查与运行本地产品及独立实验 |
| [发布边界](guides/release.md) | 生效 | 内部包、清单、签名和更新策略 |
| [目录与检索证据](research/tree-evidence.md) | 原生实测，窗口待验 | S2 搜索与 S3 目录、索引和内存诊断 |
| [T114 合成项目试用](research/desktop-trial.md) | 自动检查通过，真人待验 | 目录、选区引用、终端跳转与只读差异 |
| [T112 契约与存储](research/foundation-probes.md) | 本机实验完成 | 类型生成、跨端拒绝向量和真实中断恢复 |
| [T111 界面比较](research/ui-probes.md) | 静态渲染与构建已测 | 同一目录树的输出、依赖与客户端验证缺口 |
| [T105 桌面实验](research/desktop-probes.md) | 首轮诊断，验收暂缓 | 加载、真实按键、分屏、长行与内存缺口 |
| [T103 合成语料复核](research/fixture-evidence.md) | 本机夹具通过 | S0–S7 的重新生成、内容与 Git 断言 |
| [编辑、恢复与大文件证据](research/editor-evidence.md) | 原生与状态测试通过，桌面待验 | 复现、结果与未验项 |
| [改动与撤销证据](research/review-evidence.md) | 宿主与状态测试通过，桌面待验 | 复现、结果与未验项 |
| [内部构建和日常自用记录](research/dogfood-evidence.md) | 本地包验证通过，自用未开始 | 复现、结果与未验项 |
| [多语言阅读与语义服务证据](research/language-evidence.md) | 部分完成，Go、Clang 与 Swift 有本机结果 | 复现、结果与未验项 |
| [Git、终端与调试证据](research/tools-evidence.md) | 部分完成，LLDB 实测通过，其他适配器待验 | 复现、结果与未验项 |
| [Otto 操作证据](research/otto-evidence.md) | 部分完成，桌面未验 | 复现、结果与未验项 |
| [资源、恢复与隐私证据](research/performance-evidence.md) | 宿主实测，整机未验 | 复现、结果与未验项 |
| [独立使用者验收](research/user-acceptance.md) | 未执行 | 阅读、助手、设置、恢复和手感 |
| [macOS 平台与交付证据](research/platform-evidence.md) | 开发机内部包已核验，干净设备未验 | 复现、结果与未验项 |
| [内置助手面板证据](research/panel-evidence.md) | 合成终端通过，官方输入框待验 | 复现、结果与未验项 |
| [阶段 1 固定场景](../benchmarks/scenarios.md) | 输入与判定已定义 | 设备、语料、计时、用户走查和失败用例 |
| [本地接入调查](research/integration-baseline.md) | 已记录 | 版本、源码与协议证据，以及不具备的证明力 |
| [阶段 1 官方 CLI 接入核查](research/runtime-probes.md) | T102 已核查，T106 和 T107 部分验证 | 第三方终端、登录与订阅、主动插入和 Claude 编辑器联动的证据边界 |
| [模板验收与 T109 混合检查](research/template-evidence.md) | 本地通过 | 干净副本、无私有令牌检查和远端 CI 缺口 |
