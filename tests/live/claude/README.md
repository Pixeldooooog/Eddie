# T721 Claude Code 产品走查

状态为未验。仅本人在明确同意产生少量请求时操作。不会自动打开 CLI 或将日志写进仓库。

## 准备

在根目录运行 `bun benchmarks/fixtures/run.ts generate S7`。从 `make desktop` 的产品窗口只打开刚生成的 `S7/shop`，确认已有暂存的 Region、未暂存的 Retries 和未跟踪草稿。打开前确认这是新的合成根，后续“继续”只允许复用本轮该目录的新会话。遇到其他历史或权限提示先取消。

先运行 `sheet=$(mktemp)`，再运行 `bun tests/live/experience.ts claude blank > "$sheet"` 保存空表。在本地填写本机 CLI 版本和 Eddie 提交。用 `bun tests/live/experience.ts claude check < "$sheet"` 仅统计人工勾选。有效值为 `pass`、`fail`、`blocked`、`untested`，未全过时退出码 2。不要附加对话、环境、路径、账号、令牌或截图。表格不验证真人观察的真实性。

## 操作

1. 仅信任此合成根。新建 Claude Code，确认界面告知 `--permission-mode manual`。登录不可用情形只在独立无登录的测试环境操作，确认取消后仍能阅读，不要注销日常账号。
2. 保持目录展开，选 `api/orders/handler.go` 第 42–61 行，⌘L。核对只有相对路径与行范围，未发送。修改未保存时测试取消和 ⌥⌘L。撤销试改。拖入 `web/orders/client.ts` 与 `api/orders/testdata`，核对目标、引用和零自动提交。
3. 在 CLI 输入框用中文候选和多行粘贴，缩放、滚动并恢复。只由用户提交一次，要求它解释重复调用并指出 `api/orders/handler.go:52`。⌘ 点按或 ⌥⌘O 跳转，检查目录、行和焦点，⇧⌘L 返回核对输入与滚动。
4. 仅请求给合成 handler 的第 59 行改注释，第一次拒绝，核对磁盘未改。再次请求后人工核对授权范围，只允许本次目标。若实际没有询问，记录失败或受阻。用“改动”核对前像、手改相隔的另一行、只撤销注释块。复核早先的暂存区、其他行与草稿。
5. 用户在请求中手动中断，然后通过面板停止，确认无自动重放。在另一次独立运行中只结束该测试面板的 CLI 进程，核对退出提示与编辑可用。确认同一合成目录仍为当前项目后，显式“继续 Claude Code 最近会话”，由用户核对后退出。无法隔离故障注入或继续目标时保留未验。
