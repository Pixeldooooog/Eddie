.DEFAULT_GOAL := help
.PHONY: help setup dev check test build clean

help: ## List targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z_-]+:.*## / {printf "  make %-8s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install dependencies and enable git hooks
	git config core.hooksPath .githooks
	bun install --frozen-lockfile
	cargo fetch --locked

dev: ## Watch TypeScript tests while developing the template
	bun run dev

check: ## Check both workspaces and the documentation
	bun run check
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	python3 scripts/check-docs

test: ## Run tests only
	bun test
	cargo test --workspace --locked

build: ## Build the browser module and the Rust development library
	bun run build
	cargo build --workspace --locked

clean: ## Remove build outputs and caches
	cargo clean
	rm -rf dist packages/*/dist node_modules/.cache
