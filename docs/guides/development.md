# 在本地检查 Eddie

状态：生效　　最后更新：2026-12-25

当前可运行工程模板和独立的样本测量窗口。运行模板不会读取个人 Agent 配置，也不需要登录。

## 准备环境

在仓库根目录执行。需要 Git、Make、Python 3、Bun（版本见 `.bun-version`）、支持版本 4 锁文件的 Cargo、Rust、rustfmt 和 Clippy。已验证环境见[模板验收](../research/template-evidence.md)。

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

首次安装需要可访问 npm 仓库或已缓存锁定依赖。安装只启用本仓库的 `.githooks`，锁定 Bun 与 Cargo 依赖，缺失时失败。模板不依赖 Tauri、Otto、Claude Code、Codex 或任何 API 密钥。

## 测量准备

在[阶段 1 固定场景](../../benchmarks/scenarios.md)核对设备与运行条件、语料版本、计时事件和用户走查步骤。模板检查不产生性能或输入体验结论。T105 的独立依赖、构建顺序与 macOS 走查见[桌面实验](../research/desktop-probes.md#复现)。

用 `bun benchmarks/fixtures/run.ts check` 在系统临时目录全量生成、核验并清理 S0–S7。用 `bun benchmarks/fixtures/run.ts generate S7` 保留独立的合成冲突项目，目录见末行，勿在个人仓库做破坏性试验。磁盘预算和命中见[复核记录](../research/fixture-evidence.md)。

对比 Solid 和 React 时按[虚拟树实验](../research/ui-probes.md#方法)单独安装和构建。两个框架不进入产品依赖。T112 的命令和数据范围见[契约与存储实验](../research/foundation-probes.md)。

## 终端原型

在 `tests/live` 运行 `bun install --frozen-lockfile --ignore-scripts`，回到仓库根执行 `bun tests/live/run.ts claude` 或 `bun tests/live/run.ts codex`。只用新建的 S7 目录，点击窗口中的启动按钮才运行已安装的 CLI。真实账号、用量和审批由官方 CLI 管理。详细步骤和证据见[终端原型](../research/runtime-probes.md#t106-终端原型)。

## 检查结果

| 命令 | 预期 |
|---|---|
| `make dev` | 运行并监听 TypeScript 测试，修改关联文件会重跑。按 Ctrl+C 停止 |
| `make test` | 检查清单版本一致性与 Rust 库的公开版本 |
| `make check` | 浏览器与 Bun 分别进行严格 TypeScript 检查、浏览器包导入检查、两端测试、Rust 格式和 Clippy、文档索引和链接检查 |
| `make build` | 生成 `dist/eddie.js` 和 Cargo 的开发库，未生成桌面安装包 |
| `make clean` | 清理当前项目的 Cargo 输出、前端构建目录和项目级编译缓存，保留锁文件、已安装包和个人缓存 |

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
| Rust 工具缺失 | 核对当前工具链的 rustfmt 和 Clippy。模板没有 Cargo 第三方依赖 |
| 开发命令没有打开窗口 | 当前命令提供测试监听。桌面入口交付时再同步命令、文档和测试 |

`make check` 当前未包含 Biome 或桌面集成测试。[开发计划](../plans/editor.md)列出了工具链补齐和实机验证任务。
