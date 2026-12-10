.PHONY: help build release test fmt fmt-check lint check run web relay install clean

help:
	@echo "InTouch v0.01"
	@echo ""
	@echo "  make build      Build debug binaries"
	@echo "  make release    Build optimised binaries"
	@echo "  make test       Run the test suite"
	@echo "  make fmt        Format the workspace"
	@echo "  make lint       Run clippy with warnings denied"
	@echo "  make check      Run fmt-check, lint and test"
	@echo "  make run        Show CLI help"
	@echo "  make web        Start the local web client"
	@echo "  make relay      Start a local relay"
	@echo "  make clean      Remove build output"

build:
	cargo build --workspace

release:
	cargo build --release --workspace

test:
	cargo test --workspace

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

lint:
	cargo clippy --workspace --all-targets -- -D warnings

check: fmt-check lint test

run:
	cargo run -p intouch-cli -- --help

web:
	cargo run -p intouch-cli -- web

relay:
	cargo run -p intouch-relay -- --addr 127.0.0.1:8788

install:
	./install.sh

clean:
	cargo clean
