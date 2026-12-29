# macOS 构建、升级与发布边界

状态：生效　　最后更新：2026-12-29

普通检查与本机内部包按 macOS 混合工作区运行。当前没有已发布的 Eddie 桌面版本。

| 文件 | 当前作用 |
|---|---|
| `.github/workflows/ci.yml` | 主分支推送和 PR 在 macOS 15 运行 `make setup`、`make check` 与 `make build`。PR 另在 Ubuntu 24.04 检查标题 |
| `.github/workflows/release.yml` | 仅手动触发的只读 macOS 检查，核对内部包、签名和校验和，不上传或发布 |
| `.github/dependabot.yml` | 每月检查根目录与独立实验的 Bun、Cargo 依赖以及 GitHub Actions |

CI 使用 `.bun-version` 中的 Bun 1.4.4、Node.js 22.23.2、Python 3.13.7 和 Rust 1.98.1（含 rustfmt、Clippy）。Action 使用完整版本标签。检出不保留凭据，仓库权限仅内容只读。缓存 Bun 和 Cargo 公开依赖，键含系统、架构及锁文件。检查和构建禁止 Cargo 联网。未运行远端工作流，本地复核见 [T109](../research/template-evidence.md#t109-混合检查)。

根目录 `dist/` 仅包含开发用浏览器模块。桌面应用从 `target/internal/` 取得。工作流不读取分发凭据，也不在打标签时自动运行。

T723 的[本机内部构建](development.md#本机内部构建)用本地 ad hoc 签名，最初仅生成 `target/internal/Eddie.app`，T1404 增加 ZIP 和摘要。无需开发者证书、Apple 账号或签名令牌，未安装到系统目录。它与分发签名、公证和发布流程分开。

## 交付桌面应用前

1. 根据[开发计划](../plans/editor.md)复核版本、平台、依赖、签名与校验。发布任务仅处理已验证的版本标签。
2. 分开测试干净安装、覆盖升级、回退和卸载保留数据。为每项附设备、提交、产物摘要和证据。
3. 核对私有包和外部服务的再分发条件。普通 PR 不接收发布令牌和签名凭据。
4. 真实发布单独授权。构建成功、安装通过、用户验收、发布是不同状态。

## T1401 版本与更新契约

[平台与数据清单](../../contracts/update/policy.json)声明 macOS 15.0 以上 arm64 为本期目标，当前仅在 27.3.1 arm64 开发机核验。Intel、Windows、Linux 未承诺。根 package.json 的稳定三段版本为版本源，Cargo 工作区、模板包、应用 Info.plist 和内嵌清单必须一致。应用内含 Rust 宿主、离线界面、图标与许可清单。WebKit 来自系统。Git、用户选择的原版 CLI、语义服务、调试适配器和可选 Otto 所需的 Bun 由用户环境提供。未配置时独立编辑功能仍可使用。

1. 不自动更新。内部构建只供本机验证，临时签名不提供发行者身份保证。分发候选需固定应用标识、Developer ID 团队、严格签名、Gatekeeper、公证票据和可信渠道的包摘要。拒绝非预期架构、版本、运行时清单、签名、旧版与同版本替换。回退仅允许显式选用重新验证的旧构建。
2. 退出所有窗口并核对副本。更新只交换同卷应用目录，不改用户项目或本地数据库。保留旧应用和独立私有备份，置换中断后只从已验证的完整版本重启。卸载移除应用本身，默认保留 Application Support 下的应用目录、用户和项目设置、CLI 数据。清除仅从应用内按记录执行。
3. 当前数据格式为 v1，无跨代改写。遇到未来版本或损坏保留原件，不自动初始化或降级。先在隔离副本中只读核对，使用支持相应格式的版本打开。若未来引入迁移，必须在副本迁移并验证后切换，旧版只读不兼容数据。应用回退不覆盖后来产生的编辑。

## 内部包与验证工具

`make internal` 生成可直接打开的 Eddie.app、Eddie-local-arm64.zip 和 SHA256SUMS。执行 `python3 scripts/release/manifest.py --internal target/internal/Eddie.app` 与 `(cd target/internal && shasum -a 256 -c SHA256SUMS)`。内部包带 Alternate 文档类型，未抢占默认编辑器。构建时实际运行包内资源自检，核对版本及 Otto 选择，并将 ZIP 解包复验。Resources/ThirdParty.json 包含构建依赖、运行依赖和可取得的许可文件，缺完整文本的条目在对外分发前另行审查。

`scripts/release/sign.py` 只在获批的独立签名环境使用指定 Developer ID 生成候选，拒绝带私有 Otto 的候选，不负责发送公证或发布。普通 CI 及本地内部包不使用签名身份。独立获得可信团队标识和包摘要后先核对归档，再用 `manifest.py --team` 核验应用。分发更新工具 `scripts/release/update.py` 要求同卷、已退出、版本方向正确，且新旧两份均通过身份和公证检查；成功后旧应用留在候选位置。显式回退使用 `--rollback`。本轮只验证了模拟应用交换、内部包和失败路径，未执行实际签名、公证或分发升级。
