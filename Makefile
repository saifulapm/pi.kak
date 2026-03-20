PREFIX ?= $(HOME)/.local

.PHONY: build install clean

build:
	cargo build --release
	# macOS code signing for local builds
	codesign --force --sign - target/release/kak-pi 2>/dev/null || true

install: build
	install -d $(PREFIX)/bin
	install -m 755 target/release/kak-pi $(PREFIX)/bin/kak-pi

clean:
	cargo clean
