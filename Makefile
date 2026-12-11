.PHONY: help build release test fmt fmt-check lint check run relay android android-apk install clean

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
	@echo "  make relay      Start a local relay"
	@echo "  make android    Build the Android debug APK (requires Android SDK/NDK)"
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


relay:
	cargo run -p intouch-relay -- --addr 127.0.0.1:8788

android:
	cd mobile && ANDROID_HOME=$${ANDROID_HOME:-/opt/android-sdk} ./gradlew :app:assembleDebug

android-apk: android
	@ls -lh mobile/app/build/outputs/apk/debug/*.apk

install:
	./install.sh

clean:
	cargo clean
