.DEFAULT_GOAL := help
.PHONY: setup graph trace help install pdfium tesseract dev build test lint ci arch fixtures-check notices

help: ## Show this help
	@awk 'BEGIN{FS=":.*## "} /^[a-zA-Z_-]+:.*## /{printf "  %-12s %s\n",$$1,$$2}' $(MAKEFILE_LIST)

install: ## Install Node dependencies
	npm ci

pdfium: ## Download the pinned pdfium build
	scripts/pdfium/fetch.sh

tesseract: ## Build the Tesseract engine archive into vendor/tesseract/
	scripts/tesseract/vendor.sh

dev: pdfium ## Start the desktop app with hot reload
	npx tauri dev --config src-tauri/tauri.dev.conf.json

build: pdfium ## Build the release installer for this OS
	npx tauri build

test: pdfium ## Run Rust and frontend unit tests
	scripts/ci/test.sh
	npm test

lint: ## Run rustfmt and clippy
	scripts/ci/rust.sh

arch: ## Check crate and frontend layer rules, then regenerate the diagrams
	node scripts/arch/c4.mjs

fixtures-check: ## Verify fixture hashes against fixtures/SHA256SUMS
	cd fixtures && shasum -a 256 -c SHA256SUMS

notices: ## Regenerate the third-party notices from Cargo.lock and package-lock.json
	node scripts/notices/generate.mjs

ci: ## Run frontend, Rust lint and Rust test checks (not arch, lint.sh, audit, conformance)
	scripts/ci/web.sh
	scripts/ci/rust.sh
	scripts/ci/test.sh

setup: ## Install graphify hooks if graphify is on PATH
	@command -v graphify >/dev/null && graphify hook install || echo "Install: uv tool install --python 3.12 graphifyy==0.9.105"

trace: ## Report Implemented requirements without an impl or test citation
	node scripts/ci/req-trace.mjs

graph: ## Rebuild the code graph
	graphify update .
