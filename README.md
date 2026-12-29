<p align="center">
  <img src="assets/eddie.svg" width="100%" alt="Eddie for macOS. Illustration of two selected lines becoming a file reference in Claude Code.">
</p>

<h3 align="center">Keep the file tree in sight while you work with Claude Code and Codex.</h3>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a> &nbsp; / &nbsp;
  <a href="#run-locally">Run locally</a> · <a href="docs/README.md">Docs</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

Eddie is a lightweight code editor for Apple Silicon Macs. Browse a project on the left, edit in the middle and run the official CLI of your choice on the right. Reading, searching and editing work without an AI account.

## From a selection to a review

Suppose an order loads twice. You’ve found the handler and want a second opinion.

1. **Find the handler.** Open the folder with <kbd>⌘O</kbd>, then use <kbd>⌘P</kbd> to find `handler.go`. You can browse before granting project trust.
2. **Choose what to share.** Start Claude Code in the right panel. Select lines 42–43 and press <kbd>⌘L</kbd> for a file reference or <kbd>⌥⌘L</kbd> for the selected text. Check the destination and preview, then submit in the CLI yourself.
3. **Follow the answer.** Command-click a source location in the terminal to open it. Press <kbd>⇧⌘L</kbd> to return to the assistant.
4. **Review the change.** In **改动** (Changes), select the relevant diff blocks. Choose Codex with <kbd>⌃⌘L</kbd> and insert the blocks for review. You can also preview a revert or stage individual blocks in Git.

Eddie uses installed CLIs in embedded terminals. You control sign-in, approvals and submission. Selection sharing is explicit. Eddie does not continuously stream your selection or press Enter for you.

## Run locally

**Development preview** · macOS 15+ target · Apple Silicon · [MIT](LICENSE)

Install the Xcode command line tools, Python 3, Node.js, Bun 1.4.4 and Rust with rustfmt and Clippy. See the [toolchain guide](docs/guides/development.md) for details.

```sh
git clone https://github.com/Pixeldooooog/Eddie.git
cd Eddie
make setup
make desktop
```

To build a local app, run `make internal`, then `open target/internal/Eddie.app`. The bundle is ad hoc signed for local use. There is no notarized release yet.

Install and sign in to Claude Code or Codex separately if you want to use those panels. The public build includes offline settings lookup. Optional model suggestions require access to the [private Otto package](docs/research/otto-evidence.md) and an explicit click.

## Around the editor

| Task | Where to start |
| --- | --- |
| Read unfamiliar code | <kbd>⌘T</kbd> for the file outline, <kbd>⌥⌘T</kbd> for project symbols. Connect a [language server](docs/research/language-evidence.md) on demand for <kbd>F12</kbd> navigation. |
| Edit across files | <kbd>⇧⌘F</kbd> to search, preview replacements and select blocks. [Compare and recover changes](docs/research/review-evidence.md) before saving. |
| Trace a failure | Open a zsh terminal from a folder. Set a breakpoint with <kbd>F9</kbd> and review the launch with <kbd>F5</kbd>. [Debug adapter support](docs/research/tools-evidence.md) varies. |
| Find a setting | <kbd>⌥⌘P</kbd> and try `字体大小` (font size). Check the value and scope before applying a change. |
| Recover work | <kbd>⇧⌘P</kbd> → **恢复中心** for unsaved copies and interrupted operations. Search **读屏** to enable screen reader support per terminal. |

## Development

Run `make check` for the local suite and `make build` for the native and web targets. The editor uses Rust, Tauri, TypeScript, CodeMirror and xterm.js.

[Platform checks](docs/research/platform-evidence.md) distinguish local tests from [user acceptance](docs/research/user-acceptance.md). Live CLI workflows, Chinese input, accessibility and full-session memory targets still need verification.

[Architecture](docs/architecture.md) · [Roadmap](docs/plans/editor.md) · [Performance targets](docs/specs/performance.md) · [Contributing](AGENTS.md)
