.PHONY: help install dev dev-backend dev-frontend build test lint format clean

LIBRARY ?= ./library

help: ## Show the available targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  %-14s %s\n", $$1, $$2}'

install: ## Install the frontend dependencies
	cd frontend && npm ci

dev: ## Run the server (:8080) and the Vite dev server (:5173) together
	@trap 'kill 0' INT TERM; \
	$(MAKE) --no-print-directory dev-backend & \
	$(MAKE) --no-print-directory dev-frontend & \
	wait

dev-backend: ## Run the server on :8080 with the library in $(LIBRARY)
	cargo run -- --library $(LIBRARY) serve

dev-frontend: ## Run the Vite dev server on :5173
	cd frontend && npm run dev

build: ## Build the web interface, then the release binary that embeds it
	cd frontend && npm run build
	cargo build --release --locked

test: ## Run the backend and frontend tests
	cargo test --locked
	cd frontend && npm test

lint: ## Check formatting, lints and types
	cargo fmt --all --check
	cargo clippy --all-targets --locked -- -D warnings
	cd frontend && npm run lint -- --deny-warnings && npm run format:check && npm run typecheck

format: ## Format the Rust and TypeScript code
	cargo fmt --all
	cd frontend && npm run format

clean: ## Remove build outputs
	cargo clean
	rm -rf frontend/dist
