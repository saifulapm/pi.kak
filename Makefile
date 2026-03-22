PREFIX ?= $(HOME)/.local

.PHONY: build install clean

build:
	cargo build --release

install: build
	install -d $(PREFIX)/bin
	install -m 755 target/release/kak-pi $(PREFIX)/bin/kak-pi

clean:
	cargo clean
