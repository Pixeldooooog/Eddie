<h1 align="center">Eddie</h1>

<p align="center">A lightweight desktop code editor for developers who read and review code with coding agents.</p>
<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

## Local macOS app

After `make internal`, run `open target/internal/Eddie.app` on Apple Silicon. [Platform verification](docs/research/platform-evidence.md) and the [user walkthrough](docs/research/user-acceptance.md) track outstanding checks. Use ⇧⌘P and search for VoiceOver to enable screen reader mode separately in an assistant or terminal.

Search ⇧⌘P for **恢复中心** to review unsaved work across projects or **本机数据与隐私** to inspect local records and preview numeric diagnostics. See [verification limits](docs/research/performance-evidence.md).

Use ⌥⌘P for offline settings lookup. Model suggestions require an explicit click and the optional [Otto adapter](docs/research/otto-evidence.md).

Eddie is in development. Use `make desktop` for the local macOS app. This repository contains a working TypeScript and Rust project template, the development plan and acceptance criteria. A [macOS measurement probe](docs/research/desktop-probes.md) runs only on generated samples. The [terminal probe](docs/research/runtime-probes.md) starts a local CLI on request. Run `make trial` for the [read-only S7 trial](docs/research/desktop-trial.md). Run `make internal` for a local, ad-hoc signed [application bundle](docs/guides/development.md#本机内部构建). It has no distribution signature or notarization. Checking the template requires no AI account or private Otto package.

The local app opens files and folders through the macOS picker (⌘O). Use ⇧⌘P to find commands and ⌘, to preview a setting. Project trust expires on reopen. Browse the left-hand tree, press ⌘P to find a path or ⇧⌘F to search text in the current root.

Trust the selected root to edit, split with ⌘\\, save with ⌘S and export a new copy with ⇧⌘S. [Editor evidence](docs/research/editor-evidence.md) covers recovery, encodings and large-file mode.

Use ⌘T for the local outline and ⌥⌘T for approximate project symbols. Change language mode from the status bar. Use **语言工具** to inspect local language tools and connect a trusted project on demand. F12 goes to a definition and ⇧⌘M shows diagnostics. See the [per-language verification results](docs/research/language-evidence.md) for known limits.

Start a local Claude Code or Codex session from the right panel. Use ⌘L for a path and line range, ⌥⌘L for text and ⇧⌘L to return. Review and submit in the CLI yourself. [Panel evidence](docs/research/panel-evidence.md) lists the limits.

Open **改动** in the sidebar to compare the current project with a session or manual snapshot. Review selected blocks before reverting. Local and external changes can be merged in the editor before saving. Use ⇧⌘F for project-wide replacement with a preview and a local undo record.

Select change blocks, a diagnostic, a terminal selection or a commit summary to insert into an assistant. Check the destination and text in the preview.

Open **Git** in the sidebar for local branches, history and line attribution. Stage or unstage selected blocks and review the staged diff before committing. See [Git limits](docs/specs/workspace.md) for hooks and signing.

Press Control plus backtick or use a folder’s context menu to open an independent zsh shell. Command-click a source location to open it in the editor.

Toggle breakpoints in the gutter or with F9 and review the launch configuration with F5. Debugging requires an installed adapter and system permission. [Local checks](docs/research/tools-evidence.md) exercised LLDB with a C fixture. Delve rejected launch and debugpy was unavailable.

## Documentation

- [Development plan](docs/plans/editor.md) · [Documentation index](docs/README.md)
- [Working with files and conversations](docs/specs/agent-workspace.md)
- [Architecture](docs/architecture.md) · [Performance targets](docs/specs/performance.md)

## Development

From the repository root, follow the [toolchain instructions](docs/guides/development.md), then run the following commands.

```sh
make setup
make check
make build
```

`make dev` watches the TypeScript tests. `make build` builds a browser module, the native library and the macOS executable. See [AGENTS.md](AGENTS.md) for the contribution workflow and [CHANGELOG.md](CHANGELOG.md) for user-facing changes.

## License

[MIT](LICENSE)
