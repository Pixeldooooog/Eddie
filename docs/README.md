# Eddie 文档

状态：生效　　最后更新：2026-12-25

当前有工程模板、开发计划和本地验证原型。尚无可安装的编辑器。所有产品规格都是将来需要通过的验收约定。

**评审建议**　先读[完整使用过程与阶段表](plans/editor.md)，再看[目录如何与助手面板配合](specs/agent-workspace.md)。想知道最后怎么判断产品好不好用，直接看[验收场景](specs/product.md)。已确认的选择见[评审决定](plans/editor.md#评审时需要决定)，下一步见[阶段 1 通过条件](plans/editor.md#阶段-1-先验证最影响选型的风险)。准备接手任务时核对[进度](plans/editor.md#进度)与[模板证据](research/template-evidence.md)。

## 计划与架构

| 文档 | 状态 | 解决的问题 |
|---|---|---|
| [开发计划](plans/editor.md) | 产品开发中，阶段 1 部分验收 | 需求、风险、阶段、任务、依赖、门禁、验证缺口与接手位置 |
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
| [多语言与服务](specs/languages.md) | 草稿 | 各语言能做到哪一层、工具何时启动和释放 |
| [官方 CLI 助手面板](specs/agent-runtime.md) | 草稿 | CLI 与 Eddie 的职责、能力表、进程和安全边界 |
| [改动查看与撤销](specs/review.md) | 草稿 | 会话基线、来源判断、冲突与安全撤销 |
| [Otto 与编辑器命令](specs/otto.md) | 草稿 | 设置定位、有效值、权限、撤销和资源诊断 |
| [性能与可靠性](specs/performance.md) | 草稿 | 目标预算、计时口径、进程树、语料和故障验证 |

## 指南与证据

| 文档 | 状态 | 用途 |
|---|---|---|
| [本地开发](guides/development.md) | 生效 | 按锁文件准备、测试与构建现有模板 |
| [发布边界](guides/release.md) | 生效 | 现有模板工作流与桌面发布前的差距 |
| [T114 合成项目试用](research/desktop-trial.md) | 自动检查通过，真人待验 | 目录、选区引用、终端跳转与只读差异 |
| [T112 契约与存储](research/foundation-probes.md) | 本机实验完成 | 类型生成、跨端拒绝向量和真实中断恢复 |
| [T111 界面比较](research/ui-probes.md) | 静态渲染与构建已测 | 同一目录树的输出、依赖与客户端验证缺口 |
| [T105 桌面实验](research/desktop-probes.md) | 首轮诊断，验收暂缓 | 加载、真实按键、分屏、长行与内存缺口 |
| [T103 合成语料复核](research/fixture-evidence.md) | 本机夹具通过 | S0–S7 的重新生成、内容与 Git 断言 |
| [阶段 1 固定场景](../benchmarks/scenarios.md) | 输入与判定已定义 | 设备、语料、计时、用户走查和失败用例 |
| [本地接入调查](research/integration-baseline.md) | 已记录 | 版本、源码与协议证据，以及不具备的证明力 |
| [阶段 1 官方 CLI 接入核查](research/runtime-probes.md) | T102 已核查，T106 和 T107 部分验证 | 第三方终端、登录与订阅、主动插入和 Claude 编辑器联动的证据边界 |
| [模板验收与 T109 混合检查](research/template-evidence.md) | 本地通过 | 干净副本、无私有令牌检查和远端 CI 缺口 |
