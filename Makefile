.DEFAULT_GOAL := help
.PHONY: help setup dev check check-types check-rust probe-assets test build clean

BUN_ROOTS := . benchmarks/desktop benchmarks/ui tests/live
RUST_ROOTS := . benchmarks/desktop benchmarks/foundation tests/live
export CARGO_TARGET_DIR ?= $(CURDIR)/target

help: ## List targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z_-]+:.*## / {printf "  make %-14s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install locked public dependencies and enable git hooks
	git config core.hooksPath .githooks
	@set -e; for dir in $(BUN_ROOTS); do (cd "$$dir" && bun install --frozen-lockfile --ignore-scripts); done
	@set -e; for dir in $(RUST_ROOTS); do cargo fetch --locked --manifest-path "$$dir/Cargo.toml" --target "$$(rustc -vV | sed -n 's/^host: //p')"; done

dev: ## Watch TypeScript tests while developing the template
	bun run dev

check-types: ## Check browser, Bun and experiment types and package boundaries
	bun run typecheck
	bun run scripts/checkDeps.ts
	@set -e; for project in benchmarks/fixtures benchmarks/desktop benchmarks/ui tests/live; do \
		node_modules/.bin/tsc -p "$$project/tsconfig.json"; \
	done
	node_modules/.bin/tsc -p tsconfig.probes.json

probe-assets: ## Build local WebView and browser probes without opening windows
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
	bun test
	@set -e; for dir in $(RUST_ROOTS); do cargo test --workspace --locked --manifest-path "$$dir/Cargo.toml"; done
	bun benchmarks/foundation/contract.ts
	NODE_ENV=production bun benchmarks/ui/staticRender.ts

build: ## Build the browser module and the Rust development library
	bun run build
	cargo build --workspace --locked

clean: ## Remove build outputs and project caches
	cargo clean
	rm -rf dist packages/*/dist node_modules/.cache benchmarks/desktop/dist benchmarks/ui/dist tests/live/dist
