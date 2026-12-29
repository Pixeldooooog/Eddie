# 在本地检查 Eddie

状态：生效　　最后更新：2026-12-29

在 macOS 上执行 `make desktop` 启动本地产品窗口，`make desktop-assets` 仅打包 `apps/desktop/src/main.ts` 和静态资源。`make build` 同时构建 `target/debug/eddie-desktop`、模板包与 Rust 库。`cargo run --locked -p eddie-desktop -- --check-assets` 验证内嵌资源。单独用 Cargo 前先构建桌面资源。常规检查不启动桌面窗口或官方 CLI，不需要登录。

## 日常使用

在仓库根运行 `open target/internal/Eddie.app`。⌘O 选项目，⌘P 查文件，⇧⌘F 查全文，⇧⌘P 查命令。右侧选择本机 Claude Code 或 Codex，先检查目标根。⌃⌘L 切换插入目标，⌘L 预览路径和行号，⌥⌘L 预览所选正文，手动提交，⇧⌘L 返回。两类终端均可在命令面板搜索“读屏”，按会话开启或关闭。

⌥⌘P 输入“字体大小”定位设置。查跳转问题时先打开对应文件，在语言工具里看安装、信任、连接和最近失败。Swift 复测已能跳转，诊断仍缺，见[各语言实测](../research/language-evidence.md)。在命令面板搜“恢复中心”核对未保存内容，搜“资源”查看进程。

## 准备环境

在仓库根目录执行。需要 macOS 开发工具（Git、Make、C 编译器与 SDK）、Python 3、Bun（版本见 `.bun-version`）、Node.js（tsc 与 Biome 启动脚本）、Cargo、Rust、rustfmt 和 Clippy。CI 固定版本见[发布边界](release.md)。已验证环境见[模板验收](../research/template-evidence.md)。

```sh
cat .bun-version
bun --version
cargo --version
make help
make setup
git config --local core.hooksPath
make check
make build
```

首次安装需要能访问 npm 和 crates.io 或已有完整缓存。`make setup` 只启用本仓库钩子，按各目录的锁文件安装 Bun 依赖（禁用安装脚本）和拉取本机目标的 Cargo 依赖。实验用到 Tauri、CodeMirror 与 xterm.js。不要求 Otto、Claude Code、Codex、私有仓库令牌或 API 密钥。已备齐缓存时可运行 `CARGO_NET_OFFLINE=true make check`。Make 默认共用根目录 `target/`，直接在子目录调用 Cargo 时沿用 Cargo 自身的输出目录规则。

工作区测试 `cargo test --locked -p eddie-host --test workspace` 只使用临时目录。宿主使用 AppKit 系统文件选择器，测试不需要访问个人项目。

布局的本地状态测试为 `bun test tests/e2e/layout`。在已安装 Playwright 和浏览器的图形环境运行 `make desktop-assets`、`bun tests/e2e/layout/build.ts`、`python3 tests/e2e/layout/keyboard.py`，使用相同的布局模块和静态页面检查键盘。此脚本不调用 Tauri，也不能确认系统输入法表现。

## 桌面操作

运行 `make desktop`。⌘O 用系统对话框选择单文件或目录，⇧⌘O 添加根，点底部项目名切换当前根。初次打开默认只读，点击状态栏的「信任」后才允许写入与按需启动工具。⇧⌘P 查找命令或设置，⌘, 打开设置。⌘B、⌥⌘B 与 ⌘J 切换项目、助手和底部面板。设置预览会显示目标文件、当前值及生效来源。

阶段 2 本地证据包括 `tests/e2e/layout` 的状态用例、`apps/desktop/test/commands.test.ts`、`crates/eddie-core/tests/trust.rs`、宿主 `workspace` 和 `settings` 集成测试、Tauri 内嵌资源检查。实际离线重新启动、系统选择文件、前后台焦点、读屏和窄屏交互均待验。原生选择器的取消不应清空当前视图。

编辑、分屏、恢复和大文件的验证命令与待验步骤见[阶段 4 证据](../research/editor-evidence.md)。

## 本机内部构建

依赖就绪后执行 `CARGO_NET_OFFLINE=true make internal`，将优化版和 256 像素图标组装为 `target/internal/Eddie.app`。用 `open target/internal/Eddie.app` 在本机启动，也可退出后将应用复制到自己用户目录下的 Applications。不要覆盖自己安装的其他版本。脚本只更新带内部构建标志的旧产物，不写系统目录，不接触分发凭据。该命令不执行手动验收，不会安装任何外部 CLI。

在本机可通过 `/usr/bin/codesign --verify --strict --verbose=2 target/internal/Eddie.app` 和 `target/internal/Eddie.app/Contents/MacOS/Eddie --check-assets` 复核。临时签名只用于本地运行。构建时声明最低系统 15.0，当前只在 macOS 27.3.1 arm64 构建过，其他系统与架构待核对。普通检查不生成此包，`make clean` 会删除构建目录，已安装的副本与应用数据保留。

## 测量准备

在[阶段 1 固定场景](../../benchmarks/scenarios.md)核对设备与运行条件、语料版本、计时事件和用户走查步骤。自动检查不产生性能或输入体验结论。T105 的独立依赖、构建顺序与 macOS 走查见[桌面实验](../research/desktop-probes.md#复现)。

用 `bun benchmarks/fixtures/run.ts check` 在系统临时目录全量生成、核验并清理 S0–S7。用 `bun benchmarks/fixtures/run.ts generate S7` 保留独立的合成冲突项目，目录见末行，勿在个人仓库做破坏性试验。磁盘预算和命中见[复核记录](../research/fixture-evidence.md)。

对比 Solid 和 React 的独立命令见[虚拟树实验](../research/ui-probes.md#方法)。两个框架不进入产品依赖。T112 的命令和数据范围见[契约与存储实验](../research/foundation-probes.md)。

## 十万文件诊断

`bun benchmarks/fixtures/run.ts generate S3` 会生成并核对专用样本。将下面的 `SAMPLES` 指向命令输出末行的目录。诊断只读该合成目录，最近项目记录写到独立临时位置。

```sh
cargo run --locked --release -p eddie-host --example tree-measure -- "$SAMPLES/S3" | bun benchmarks/tree/report.ts
```

计时从宿主接收请求开始，不包含 WebView、输入法或窗口绘制。

## 合成项目试用

从根目录执行 `make trial`（默认 Claude Code），或 `make trial PROVIDER=codex`。目录和只读差异先可用。启动、插入、回跳与停止见 [T114](../research/desktop-trial.md)。`make check` 另运行 `bun tests/live/run.ts --check-trial`，只核对原生资源和合成文件，不开窗口或启动 CLI。

[阶段基线](../research/runtime-probes.md#t110-阶段基线)与[选型决定](../decisions/0001-desktop-stack.md#t115-建议与授权)区分了可运行代码和实际体验结论。

## 产品助手面板

右侧新建或继续，⌃⌘L 选面板，⌘L 插入选区引用，⌥⌘L 插入正文。仅手动提交。与原型的区别、测试和边界见[面板证据](../research/panel-evidence.md)。

## 改动与撤销

在左侧“改动”里选择已有会话，或用“记录当前基线”开始手动比较。用 ⇧⌘F 找到待替换文本，确认结果未截断，再预览并选取要写入的块。操作记录包含已完成和中断的本地事务。验证命令与未验步骤见[改动证据](../research/review-evidence.md)。

## Git、终端与调试

信任专用临时目录后在左侧 Git 页选择仓库。确认预览前不更新索引。⌃ 加反引号或右键目录打开终端，⌘ 点击报错返回源文件。F9 切换断点，F5 核对本机调试适配器。执行 `cargo run --offline --locked -p eddie-host --example debug-check -- --synthetic` 只能验证临时程序的调试链路。LLDB 合成 C 工程已跑通，Delve 启动被拒，Python 未找到适配器。结果和额外权限要求见[本机工具证据](../research/tools-evidence.md)。

## 语言工具

在面包屑上选“语言工具”查看发现结果。⌘T 可查离线声明。确认信任并连接语义服务后，用 F12 跳到定义，⇧F12 查引用，⌥Escape 补全，⇧⌘M 看诊断。⌥⇧F 格式化、F2 重命名、⌘. 代码动作均先展示修改。按[合成目录实测步骤](../../tests/live/languages/README.md)核对已装的本机语言服务。

## 终端原型

完成 `make setup` 后在仓库根执行 `bun tests/live/run.ts claude` 或 `bun tests/live/run.ts codex`。只用新建的 S7 目录，点击窗口中的启动按钮才运行已安装的 CLI。真实账号、用量和审批由官方 CLI 管理。详细步骤和证据见[终端原型](../research/runtime-probes.md#t106-终端原型)。

## 检查结果

| 命令 | 预期 |
|---|---|
| `make dev` | 运行并监听 TypeScript 测试，修改关联文件会重跑。按 Ctrl+C 停止 |
| `make check-types` | 检查浏览器、Bun、各实验及测试的类型和模板包导入边界 |
| `make probe-assets` | 构建桌面、目录树和终端的本地网页资源，不启动窗口 |
| `make check-rust` | 先构建实验资源，再逐个检查 Rust 工作区的格式与 Clippy，警告视作错误 |
| `make test` | 构建实验资源，运行本地 Bun 和 Rust 测试（含真实临时 Git、PTY、写入中断）、生成契约检查和静态渲染比对 |
| `make check` | 执行上述类型、Rust 与测试目标，另运行 Biome 格式、静态检查与导入排序，检查文档索引及链接 |
| `make build` | 生成 `dist/eddie.js`、Cargo 开发库与桌面可执行文件 |
| `make internal` | 生成本机 `target/internal/Eddie.app`，不打开窗口 |
| `make clean` | 清理 Make 使用的 Cargo 输出、前端构建目录和项目级编译缓存，保留锁文件和已安装包。独立调用 Cargo 所建的子目录 target 需另行处理 |

单独检查某一项可运行下列命令。

```sh
bun test packages/eddie/test/index.test.ts
cargo test --locked -p eddie-core --test version
bun run scripts/checkDeps.ts
python3 scripts/check-docs
```

## 常见问题

| 现象 | 检查与处理 |
|---|---|
| 不能写入 Bun 全局缓存 | 仅对本次命令设置 `BUN_INSTALL_CACHE_DIR` 指向可写的缓存目录。断网时需已有锁定包，空目录不能代替离线包 |
| 冻结安装失败 | 核对 Bun 版本、锁文件、依赖可达性和缓存。不要手改锁文件或关闭冻结检查 |
| Rust 工具缺失 | 核对当前工具链的 rustfmt、Clippy、系统 SDK 和实验依赖缓存 |
| 开发命令没有打开窗口 | 当前命令提供测试监听。桌面入口交付时再同步命令、文档和测试 |

`make check` 不执行全量 S0–S7 生成、官方 CLI 交互、窗口手测或性能验收。参见[开发计划](../plans/editor.md)和[本地工具链证据](../research/template-evidence.md#t109-混合检查)。

## 可选的 Otto 运行时

取得 [锁定清单](../../otto.lock.json) 指定的已授权发布包，按原名放在根目录 `.otto/`。执行 `python3 apps/otto-host/prepare.py`、`bun apps/otto-host/verify.mjs` 后重新构建。归档、适配器及摘要均留在本地。构建目录未准备时只启用离线功能。更换发布包或适配器后重新准备。

在启动应用的环境中单独提供 `EDDIE_OTTO_PROTOCOL`（openai-chat、openai-responses、claude-messages 或 gemini）、`EDDIE_OTTO_MODEL`、`EDDIE_OTTO_URL`（HTTPS 或回环 HTTP）与 `EDDIE_OTTO_KEY`。使用安全的进程环境注入，不把值提交或写进命令参数。双击启动的应用未必继承终端环境。未配置时回车仍能本机查找。

## 恢复、隐私和资源

⇧⌘P 输入“恢复中心”按项目核对副本与中断批次。重新授权项目后，对照磁盘和保存记录。应用不会自动重放。输入“本机数据与隐私”逐项查看和清理本地记录，删除后不能撤销。清理不修改项目、设置文件、系统剪贴板、第三方 CLI 账号或历史。诊断包显示完整六字段 JSON 预览，确认后另存新文件。“资源与语言服务”查看采样、休眠及重连。复测见[资源证据](../research/performance-evidence.md)。
