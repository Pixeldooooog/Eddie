# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Toggle screen reader support independently for each terminal and coding assistant from the command palette.
- Inspect project trust, language tool availability, connection state and the last sanitized service failure for the current document.

- Added cross-project recovery, read-only interrupted batch checks, local record cleanup and numeric diagnostic exports.
- Added local settings lookup, an optional pinned Otto adapter, window terminal placement, format on save and process inspection.
- Reviewed insertion of selected change blocks, Git text, commit summaries, individual diagnostics and terminal selections into the active assistant.

- Launch previews, conditional breakpoints, stepping, stack and variable views for DAP adapters. The LLDB C fixture passed. Delve and Python checks remain open.

- Independent zsh terminals with directory tracking, source links, clipboard checks and running-job prompts.

- Git history, line attribution, guarded local branch switching, conflict review, partial staging and commits from a frozen index.

- Reviewed formatting, symbol renaming and code actions for language servers that provide text edits.

- On-demand language servers with negotiated navigation, hover, call hierarchy, plain text completion and versioned diagnostics.

- Local outlines, project symbols, selection expansion and embedded stream highlighting.

- Local, ad-hoc signed macOS application bundle, ZIP, license inventory and checksums via `make internal`.
- Finder file handling, keyboard zoom controls and a local verification guide for macOS.
- Project-wide plain text and regex replacement with per-block previews and recoverable local operation records.
- Session snapshots, directory-grouped changes, inline and side-by-side review, selected reversals and conflict merging.
- Git badges in the tree and separate read-only comparisons for HEAD, the index and the working tree.
- Source links in visible terminal output, ambiguous-file selection and keyboard return to the original panel.
- On-demand Claude Code, Codex and custom executable panels, with explicit resume, stop and split controls.
- Shared path and selection insertion with explicit unsaved-file choices and sensitive-text confirmation.
- Bounded text and hexadecimal pages, byte jumps, progressive line seeking and opt-in full editing.
- Local recovery checkpoints, disk comparison, guarded window close and additional editor windows.
- Version-checked saves, export to a new file, encoding preview and three-way conflict comparison.
- Multi-cursor editing, find and replace, folding and lazy code and markup highlighting.
- Shared CodeMirror documents, previews, pinned tabs, split views, navigation history and one writer per file.
- Quick Open by relative path and line, incremental content search, cancellation and regex filters.
- Create, rename, move, copy relative paths and move to the local Trash with conflict checks.
- A virtualized project explorer with breadcrumbs, natural sorting, selection ranges and branch refresh.
- Local command search, menus and scoped settings with previews, readback and undo.
- Resizable panels, keyboard focus navigation, shortcut conflict detection and light or dark themes.
- File and multi-root grants, session-only trust, recent workspaces and cancellation on switch.
- Offline macOS application with a separate, local-only desktop entry point.
- Read-only S7 trial with a project tree, explicit selection insertion, terminal path navigation and disk comparisons.

- Interactive terminal probe for the locally installed Claude Code and Codex CLIs in a synthetic project.
- Local macOS reading and input probe for generated samples, including split views and cancellable large file reads.
