# 内置助手面板证据

状态：合成终端通过，官方输入框待验　　最后更新：2026-12-25

## 当前体验

`make desktop` 后打开项目文件夹并确认信任。右侧可新建 Claude Code、Codex 或指定本机程序。⌃⌘L 选择面板。⌘L 将选区范围或树节点加入目标 CLI，⌥⌘L 选择正文。终端窗口需要先进入可输入状态，Eddie 不知道当前 CLI 是否处于审批或输入状态。确认焦点与内容后再自行提交。⌥⌘O 从可见输出选择源码位置，⇧⌘L 返回。双面板可移到底部。根切换、窗口关闭和会话恢复规则见[助手规格](../specs/agent-runtime.md)。

| 能力 | 本地证据 | 仍需检查 |
|---|---|---|
| 默认权限、继续 | `cargo test -p eddie-host --lib` 覆盖四组参数及执行路径边界，阶段 1 对官方帮助的记录见[终端调查](runtime-probes.md) | 真实版本、账号、模型、继续和拒绝审批 |
| 吞吐与退出 | `cargo test -p eddie-host --test panels` 真实 PTY 和系统程序，10 MiB 完整输出、尺寸、宽字符、退出码 23、两个进程隔离及撤权 | xterm.js 实际渲染、回滚与整棵进程树 |
| 插入 | `cargo test -p eddie-host --test agent-panels` 通过产品的启动与插入路径向临时回声程序写入 `src/order.go:1-2` 和中文两行加 🍎。收到的内容和粘贴外框逐字节一致，额外 CR 数 0，另一个 PTY 收到 0 字节 | 回声程序没有自己的对话提交逻辑，不能证明官方 CLI 的提交次数 |
| 键位与定位 | `bun test apps/desktop/test/insertion tests/e2e/agent-panels` 覆盖键位和 Unicode 折行。原生测试包含 100 次定位未向终端写入、同名、链接边界与过期面板 | 真实键盘路径、输入法、焦点与读屏 |

## 不支持与待验

T518 没有满足前提。Claude Code 的 `--ide` 未证实有可供 Eddie 使用的第三方接口，Codex 同样未启用自动同步。没有伪造 IDE 或建立后台联动。面板只提供基于用户动作的显式插入。敏感内容提示为辅助检查，无法识别所有秘密。普通 CLI 也可能保存自己的历史，Eddie 不复制或清理这些记录。

[T721 Claude Code 产品走查](../../tests/live/claude/README.md)、[T722 Codex 走查](../../tests/live/codex/README.md)与[真人步骤](../../tests/e2e/agent-panels/README.md)均与本地自动检查分开。未测试真实聊天、费用、账号失效、后台任务和模型行为。
