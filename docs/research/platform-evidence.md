# macOS 平台与交付证据

状态：开发机内部包已核验，干净设备未验　　最后更新：2026-12-29

## 版本和复现

T1405 对照[用户场景](../specs/product.md)。Mac16,6、36 GiB、macOS 27.3.1 arm64，开发机本地 0.1.0，Bun 1.4.4、Rust 1.98.1。未使用分发证书，未在其他设备安装。以下是分项结果，整条场景必须在指定条件满足后另判。

- 从 `9819e3d` 导出独立源码，初始化空 Git 仓库，复用公开包缓存，依次执行 `make setup`、`make check`、`make build`、`make internal` 和下方清单检查，均通过。更新独立目录到 `b136727` 后重复检查、构建、打包与清单验证通过。无私有包，内嵌资源检查为 `otto=false`。
- 开发工作树基于 `b136727`，含原有窗口菜单改动和已校验的可选适配器。构建、解包、严格临时签名、内嵌资源、版本和校验和通过，`otto=true`。ZIP 的 SHA-256 为 `7f310d34dfbf23585d80e229013419955e3fce0f7087139e816cec579cfe3b8f`。重打包后以同批 SHA256SUMS 为准。
- 临时副本的 Runtime.json 末尾加一个空格后签名拒绝，系统只报密封资源无效。两次要求错误文本含文件名的附加断言失败。对同一文件做原件、修改、还原对照，清单检查退出码依次为 0、1、0。原包未动。
- 依赖清单共 364 条，14 条只有许可证声明，外部分发前仍需补核通知文本和私有包分发条件。参见[发布边界](../guides/release.md)。

```sh
python3 scripts/release/manifest.py --internal target/internal/Eddie.app
(cd target/internal && shasum -a 256 -c SHA256SUMS)
python3 tests/e2e/platform/walk.py
```

## 场景对照

| 场景 | 已有观察 | 待验或失败 |
|---|---|---|
| A01 | [目录样本](tree-evidence.md)及独立资源构建 | 断网冷启至十万文件可交互 |
| A02 | 文件身份、预览与历史有回归 | 双根外部改名的真实焦点 |
| A03 | [编辑和恢复](editor-evidence.md)有磁盘回归 | 中文候选和窗口崩溃组合 |
| A04 | 取消、长行、编码和二进制分流有测试 | 百兆切换和整机峰值 |
| A05 | [Go、Clang、Swift 定义](language-evidence.md)命中 | Swift 诊断未命中，完整重连未验 |
| A06 | [合成 PTY](panel-evidence.md)核对输入字节和零附加回车 | 真实 Claude 选区、目录、草稿 |
| A07 | 受限链接解析有测试 | 实际滚动和同名文件选择 |
| A08 | 有会话启动和退出控制 | 实际审批、修改、中断与继续 |
| A09 | Codex 入口和主动插入已有实现 | 真实账户交互 |
| A10 | 双 PTY 非目标端未收到文本 | 两种真实 CLI 双向复核 |
| A11 | [前像与中断](review-evidence.md)有真实磁盘结果 | 实际窗口三方恢复 |
| A12 | [临时 Git 仓库](tools-evidence.md)按块暂存与冲突测试通过 | 窗口内完整提交流程 |
| A13 | LLDB 命中、变量、单步与退出通过 | Delve 启动失败，Python 适配器缺失，窗口联动待验 |
| A14 | 隔离进程关闭回归 | 多根三个真实面板同时退出 |
| A15 | [Otto 工具和设置事务](otto-evidence.md)通过合成检查 | 焦点、作用域、实际撤销 |
| A16 | 本地资源与服务状态可查 | 索引进度未知，真实服务重启和离线回退待验 |
| A17 | [假密钥与隔离测试](performance-evidence.md)通过 | 系统日志和剪贴板未验，未检查 CLI 历史 |
| A18 | 三项目宿主 30 轮计量无失败 | 整树预算、休眠与八小时未验 |
| A19 | 临时目录升级强退、回退和卸载保留测试通过 | 干净系统安装与分发签名未验 |
| A20 | 静态夹具的键盘、焦点、布局恢复、680 点窄窗通过 | VoiceOver、中文输入法、高缩放、原生窗口和终端手感 |
| A21 | 独立源码本机检查与构建通过 | 干净设备与远程 CI 未验 |

A20 使用 `bun tests/e2e/layout/build.ts` 和 [键盘脚本](../../tests/e2e/layout/keyboard.py) 的 exercise。Playwright 默认 Chromium 1255 缺失，指定已有的 1248 headless shell，浏览器 156.0.8078.4，初始窗口 1280 × 820。不能据此推断 WebKit 或系统菜单通过。
