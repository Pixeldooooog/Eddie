# 模板的持续集成与发布边界

状态：生效　　最后更新：2026-12-25

普通检查按 macOS 混合工作区运行，发布仍是初始化时的模板。没有可发布的 Eddie 桌面版本。

| 文件 | 当前作用 |
|---|---|
| `.github/workflows/ci.yml` | 主分支推送和 PR 在 macOS 15 运行 `make setup`、`make check` 与 `make build`。PR 另在 Ubuntu 24.04 检查标题 |
| `.github/workflows/release.yml` | 模板可由版本标签或手动事件触发，核对根包版本，检查并发布 `dist/` 内容 |
| `.github/dependabot.yml` | 每月检查根目录与独立实验的 Bun、Cargo 依赖以及 GitHub Actions |

CI 使用 `.bun-version` 中的 Bun 1.4.4、Node.js 22.23.2、Python 3.13.7 和 Rust 1.98.1（含 rustfmt、Clippy）。Action 使用完整版本标签。检出不保留凭据，仓库权限仅内容只读。缓存 Bun 和 Cargo 公开依赖，键含系统、架构及锁文件。检查和构建禁止 Cargo 联网。未运行远端工作流，本地复核见 [T109](../research/template-evidence.md#t109-混合检查)。

根目录 `dist/` 仅包含开发用浏览器模块。发布模板的 Ubuntu 环境也不匹配当前 macOS 检查，不能用于交付桌面应用。仓库初始化不触发远程工作流。

T723 的[本机内部构建](development.md#本机内部构建)用本地 ad hoc 签名，仅生成 `target/internal/Eddie.app`。无需开发者证书、Apple 账号或签名令牌，未安装到系统目录。它与分发签名、公证和发布流程分开。

## 交付桌面应用前

1. 根据[开发计划](../plans/editor.md)落实版本源、构建矩阵、Cargo 依赖检查、签名与校验。发布任务仅处理已验证的版本标签。
2. 分开测试干净安装、覆盖升级、回退和卸载保留数据。为每项附设备、提交、产物摘要和证据。
3. 核对私有包和外部服务的再分发条件。普通 PR 不接收发布令牌和签名凭据。
4. 真实发布单独授权。构建成功、安装通过、用户验收、发布是不同状态。
