.DEFAULT_GOAL := help
.PHONY: internal desktop desktop-assets help setup dev check check-types check-rust probe-assets test build clean trial

BUN_ROOTS := . benchmarks/desktop benchmarks/ui tests/live
RUST_ROOTS := . benchmarks/desktop benchmarks/foundation tests/live
export PROVIDER ?= claude
export CARGO_TARGET_DIR ?= $(CURDIR)/target

help: ## List targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z_-]+:.*## / {printf "  make %-14s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install locked public dependencies and enable git hooks
	git config core.hooksPath .githooks
	@set -e; for dir in $(BUN_ROOTS); do (cd "$$dir" && bun install --frozen-lockfile --ignore-scripts); done
	@set -e; for dir in $(RUST_ROOTS); do cargo fetch --locked --manifest-path "$$dir/Cargo.toml" --target "$$(rustc -vV | sed -n 's/^host: //p')"; done

desktop-assets: ## Bundle the offline editor interface
	bun apps/desktop/build.ts

desktop: desktop-assets ## Open Eddie on macOS
	cargo run --locked -p eddie-desktop

internal: desktop-assets ## Build an ad-hoc signed Eddie.app for local use only
	cargo build --locked --release -p eddie-desktop
	python3 scripts/release/internal.py

dev: ## Watch TypeScript tests while developing the template
	bun run dev

trial: ## Open the read-only S7 trial (PROVIDER=claude or codex). CLI starts on click
	bun tests/live/run.ts "$$PROVIDER" --trial

check-types: ## Check browser, Bun and experiment types and package boundaries
	bun run typecheck
	bun run scripts/checkDeps.ts
	@set -e; for project in benchmarks/fixtures benchmarks/desktop benchmarks/ui tests/live apps/desktop; do \
		node_modules/.bin/tsc -p "$$project/tsconfig.json"; \
	done
	node_modules/.bin/tsc -p tsconfig.probes.json

probe-assets: desktop-assets ## Build local WebView and browser probes without opening windows
	bun benchmarks/desktop/build.ts
	bun benchmarks/ui/build.ts
	bun tests/live/build.ts

check-rust: probe-assets ## Check all Rust workspaces with the pinned dependency graph
	@set -e; for dir in $(RUST_ROOTS); do \
		cargo fmt --all --manifest-path "$$dir/Cargo.toml" -- --check; \
		cargo clippy --workspace --all-targets --locked --manifest-path "$$dir/Cargo.toml" -- -D warnings; \
	done

check: check-types check-rust test ## Validate code, experiments and docs. No accounts or live sessions
	node_modules/.bin/biome ci --error-on-warnings .
	python3 scripts/check-docs

test: probe-assets ## Run local tests including real temporary files, PTYs and interrupted writes
	python3 tests/upgrade/exchange_test.py
	bun test
	cargo run --locked -p eddie-desktop -- --check-assets
	@set -e; for dir in $(RUST_ROOTS); do cargo test --workspace --locked --manifest-path "$$dir/Cargo.toml"; done
	bun benchmarks/foundation/contract.ts
	bun tests/live/run.ts --check-trial
	NODE_ENV=production bun benchmarks/ui/staticRender.ts

build: desktop-assets ## Build the browser module and the Rust development library
	bun run build
	cargo build --workspace --locked

clean: ## Remove build outputs and project caches
	cargo clean
	rm -rf apps/desktop/dist dist packages/*/dist node_modules/.cache benchmarks/desktop/dist benchmarks/ui/dist tests/live/dist
