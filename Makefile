TARGET = alacritty
UNAME_S := $(shell uname -s)

ASSETS_DIR = extra
RELEASE_DIR = target/release
MANPAGE = $(ASSETS_DIR)/man/alacritty.1.scd
MANPAGE-MSG = $(ASSETS_DIR)/man/alacritty-msg.1.scd
MANPAGE-CONFIG = $(ASSETS_DIR)/man/alacritty.5.scd
MANPAGE-CONFIG-BINDINGS = $(ASSETS_DIR)/man/alacritty-bindings.5.scd
MANPAGE-ESCAPES = $(ASSETS_DIR)/man/alacritty-escapes.7.scd
TERMINFO = $(ASSETS_DIR)/alacritty.info
COMPLETIONS_DIR = $(ASSETS_DIR)/completions
COMPLETIONS = $(COMPLETIONS_DIR)/_alacritty \
	$(COMPLETIONS_DIR)/alacritty.bash \
	$(COMPLETIONS_DIR)/alacritty.fish
DESKTOP_FILE = $(ASSETS_DIR)/linux/Alacritty.desktop
APP_DATA_FILE = $(ASSETS_DIR)/linux/org.alacritty.Alacritty.appdata.xml
ICON_FILE = $(ASSETS_DIR)/logo/alacritty.png

PREFIX ?= /usr
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
TERMINFO_DIR ?= $(DATADIR)/terminfo

ifeq ($(shell id -u),0)
SUDO =
else ifneq ($(DESTDIR),)
SUDO =
else
SUDO ?= $(shell if [ -w "$(PREFIX)" ] || { [ ! -e "$(PREFIX)" ] && [ -w "$$(dirname "$(PREFIX)")" ]; }; then :; else echo sudo; fi)
endif

APP_NAME = Alacritty.app
APP_TEMPLATE = $(ASSETS_DIR)/osx/$(APP_NAME)
APP_DIR = $(RELEASE_DIR)/osx
APP_BINARY = $(RELEASE_DIR)/$(TARGET)
ifneq ($(MACOS_TARGET),)
APP_BINARY = target/$(MACOS_TARGET)/release/$(TARGET)
endif
APP_BINARY_DIR = $(APP_DIR)/$(APP_NAME)/Contents/MacOS
APP_EXTRAS_DIR = $(APP_DIR)/$(APP_NAME)/Contents/Resources
APP_COMPLETIONS_DIR = $(APP_EXTRAS_DIR)/completions
APP_INSTALL_DIR ?= /Applications
APP_INSTALL = $(APP_INSTALL_DIR)/$(APP_NAME)

# Ad-hoc signing ties the code requirement to the binary hash, so macOS revokes
# privacy permissions on every rebuild. Prefer a stable Apple identity when present.
SIGN_IDENTITY ?= $(shell security find-identity -v -p codesigning 2>/dev/null | \
	awk -F'"' '/Developer ID Application|Apple Development|Apple Distribution|Mac Developer/ { print $$2; exit }')
CODESIGN_SIGN = --sign "$(if $(strip $(SIGN_IDENTITY)),$(strip $(SIGN_IDENTITY)),-)"

DMG_NAME = Alacritty.dmg
DMG_DIR = $(RELEASE_DIR)/osx

vpath $(TARGET) $(RELEASE_DIR)
vpath $(APP_NAME) $(APP_DIR)
vpath $(DMG_NAME) $(APP_DIR)

all: help

help: ## Print this help message
	@grep -E '^[a-zA-Z._-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-30s\033[0m %s\n", $$1, $$2}'

binary: $(TARGET)-native ## Build a release binary
$(TARGET)-native:
	@if [ "$$(id -u)" -eq 0 ] && [ -n "$$SUDO_USER" ]; then \
		echo "Do not run make under sudo; run 'make install' as a normal user instead." >&2; \
		exit 1; \
	fi
	MACOSX_DEPLOYMENT_TARGET="10.12" cargo build --release $(if $(MACOS_TARGET),--target=$(MACOS_TARGET))

app: $(APP_NAME)-native ## Create an Alacritty.app
$(APP_NAME)-%: $(TARGET)-%
	@mkdir -p $(APP_BINARY_DIR)
	@mkdir -p $(APP_EXTRAS_DIR)
	@mkdir -p $(APP_COMPLETIONS_DIR)
	@if command -v scdoc >/dev/null 2>&1; then \
		scdoc < $(MANPAGE) | gzip -c > $(APP_EXTRAS_DIR)/alacritty.1.gz; \
		scdoc < $(MANPAGE-MSG) | gzip -c > $(APP_EXTRAS_DIR)/alacritty-msg.1.gz; \
		scdoc < $(MANPAGE-CONFIG) | gzip -c > $(APP_EXTRAS_DIR)/alacritty.5.gz; \
		scdoc < $(MANPAGE-CONFIG-BINDINGS) | gzip -c > $(APP_EXTRAS_DIR)/alacritty-bindings.5.gz; \
		scdoc < $(MANPAGE-ESCAPES) | gzip -c > $(APP_EXTRAS_DIR)/alacritty-escapes.7.gz; \
	else \
		echo "scdoc not found; skipping manpage generation"; \
	fi
	@tic -xe alacritty,alacritty-direct -o $(APP_EXTRAS_DIR) $(TERMINFO)
	@cp -fRp $(APP_TEMPLATE) $(APP_DIR)
	@cp -fp $(APP_BINARY) $(APP_BINARY_DIR)
	@cp -fp $(COMPLETIONS) $(APP_COMPLETIONS_DIR)
	@touch -r "$(APP_BINARY)" "$(APP_DIR)/$(APP_NAME)"
	@codesign --remove-signature "$(APP_DIR)/$(APP_NAME)"
	@codesign --force --deep $(CODESIGN_SIGN) "$(APP_DIR)/$(APP_NAME)"
	@echo "Created '$(APP_NAME)' in '$(APP_DIR)'"

dmg: $(DMG_NAME)-native ## Create an Alacritty.dmg
$(DMG_NAME)-%: $(APP_NAME)-%
	@echo "Packing disk image..."
	@ln -sf /Applications $(DMG_DIR)/Applications
	@hdiutil create $(DMG_DIR)/$(DMG_NAME) \
		-volname "Alacritty" \
		-fs HFS+ \
		-srcfolder $(APP_DIR) \
		-ov -format UDZO
	@echo "Packed '$(APP_NAME)' in '$(APP_DIR)'"

install-app: app ## Build and install Alacritty.app into /Applications
	@mkdir -p "$(APP_INSTALL_DIR)"
	@rm -rf "$(APP_INSTALL)"
	@ditto "$(APP_DIR)/$(APP_NAME)" "$(APP_INSTALL)"
	@codesign --verify --deep --strict "$(APP_INSTALL)"
	@echo "Installed '$(APP_NAME)' in '$(APP_INSTALL_DIR)'"

ifeq ($(UNAME_S),Darwin)
INSTALL_TARGET = install-app
else ifeq ($(UNAME_S),Linux)
INSTALL_TARGET = install-linux
else
INSTALL_TARGET = install-unsupported
endif

install: $(INSTALL_TARGET) ## Build and install Alacritty for the current platform

install-unsupported:
	@echo "Unsupported platform: $(UNAME_S)" >&2
	@exit 1

install-linux: binary ## Build and install Alacritty for Linux
	@if [ -n "$(SUDO)" ]; then \
		echo "Installing '$(TARGET)' into '$(PREFIX)' (sudo password required)..."; \
		$(SUDO) true || exit 1; \
	fi
	@$(SUDO) mkdir -p "$(DESTDIR)$(BINDIR)"
	@$(SUDO) install -m 755 "$(RELEASE_DIR)/$(TARGET)" "$(DESTDIR)$(BINDIR)/$(TARGET)"
	@if [ -z "$(DESTDIR)" ]; then \
		for legacy in /usr/local/bin/$(TARGET) "$${HOME:-/nonexistent}/.local/bin/$(TARGET)"; do \
			if [ "$$legacy" != "$(BINDIR)/$(TARGET)" ] && { [ -e "$$legacy" ] || [ -L "$$legacy" ]; }; then \
				$(SUDO) rm -f "$$legacy" || echo "Warning: failed to remove stale binary '$$legacy'" >&2; \
			fi; \
		done; \
	fi
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/applications"
	@$(SUDO) install -m 644 "$(DESKTOP_FILE)" "$(DESTDIR)$(DATADIR)/applications/Alacritty.desktop"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/pixmaps"
	@$(SUDO) install -m 644 "$(ICON_FILE)" "$(DESTDIR)$(DATADIR)/pixmaps/Alacritty.png"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/icons/hicolor/512x512/apps"
	@$(SUDO) install -m 644 "$(ICON_FILE)" "$(DESTDIR)$(DATADIR)/icons/hicolor/512x512/apps/Alacritty.png"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/metainfo"
	@$(SUDO) install -m 644 "$(APP_DATA_FILE)" "$(DESTDIR)$(DATADIR)/metainfo/org.alacritty.Alacritty.appdata.xml"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/bash-completion/completions"
	@$(SUDO) install -m 644 "$(COMPLETIONS_DIR)/$(TARGET).bash" "$(DESTDIR)$(DATADIR)/bash-completion/completions/$(TARGET)"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/fish/vendor_completions.d"
	@$(SUDO) install -m 644 "$(COMPLETIONS_DIR)/$(TARGET).fish" "$(DESTDIR)$(DATADIR)/fish/vendor_completions.d/$(TARGET).fish"
	@$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/zsh/site-functions"
	@$(SUDO) install -m 644 "$(COMPLETIONS_DIR)/_$(TARGET)" "$(DESTDIR)$(DATADIR)/zsh/site-functions/_$(TARGET)"
	@if command -v tic >/dev/null 2>&1; then \
		$(SUDO) mkdir -p "$(DESTDIR)$(TERMINFO_DIR)"; \
		$(SUDO) tic -xe alacritty,alacritty-direct -o "$(DESTDIR)$(TERMINFO_DIR)" "$(TERMINFO)"; \
	else \
		echo "tic not found; skipping terminfo installation"; \
	fi
	@if command -v scdoc >/dev/null 2>&1; then \
		mkdir -p "$(RELEASE_DIR)/man/man1" "$(RELEASE_DIR)/man/man5" "$(RELEASE_DIR)/man/man7"; \
		scdoc < "$(MANPAGE)" | gzip -9n > "$(RELEASE_DIR)/man/man1/$(TARGET).1.gz"; \
		scdoc < "$(MANPAGE-MSG)" | gzip -9n > "$(RELEASE_DIR)/man/man1/$(TARGET)-msg.1.gz"; \
		scdoc < "$(MANPAGE-CONFIG)" | gzip -9n > "$(RELEASE_DIR)/man/man5/$(TARGET).5.gz"; \
		scdoc < "$(MANPAGE-CONFIG-BINDINGS)" | gzip -9n > "$(RELEASE_DIR)/man/man5/$(TARGET)-bindings.5.gz"; \
		scdoc < "$(MANPAGE-ESCAPES)" | gzip -9n > "$(RELEASE_DIR)/man/man7/$(TARGET)-escapes.7.gz"; \
		$(SUDO) mkdir -p "$(DESTDIR)$(DATADIR)/man/man1" "$(DESTDIR)$(DATADIR)/man/man5" "$(DESTDIR)$(DATADIR)/man/man7"; \
		$(SUDO) install -m 644 "$(RELEASE_DIR)/man/man1/$(TARGET).1.gz" "$(DESTDIR)$(DATADIR)/man/man1/$(TARGET).1.gz"; \
		$(SUDO) install -m 644 "$(RELEASE_DIR)/man/man1/$(TARGET)-msg.1.gz" "$(DESTDIR)$(DATADIR)/man/man1/$(TARGET)-msg.1.gz"; \
		$(SUDO) install -m 644 "$(RELEASE_DIR)/man/man5/$(TARGET).5.gz" "$(DESTDIR)$(DATADIR)/man/man5/$(TARGET).5.gz"; \
		$(SUDO) install -m 644 "$(RELEASE_DIR)/man/man5/$(TARGET)-bindings.5.gz" "$(DESTDIR)$(DATADIR)/man/man5/$(TARGET)-bindings.5.gz"; \
		$(SUDO) install -m 644 "$(RELEASE_DIR)/man/man7/$(TARGET)-escapes.7.gz" "$(DESTDIR)$(DATADIR)/man/man7/$(TARGET)-escapes.7.gz"; \
	else \
		echo "scdoc not found; skipping manpage installation"; \
	fi
	@if [ -z "$(DESTDIR)" ] && command -v update-desktop-database >/dev/null 2>&1; then \
		$(SUDO) update-desktop-database "$(DATADIR)/applications"; \
	fi
	@if [ -z "$(DESTDIR)" ] && command -v gtk-update-icon-cache >/dev/null 2>&1 && \
		[ -f "$(DATADIR)/icons/hicolor/index.theme" ]; then \
		$(SUDO) gtk-update-icon-cache -f -t "$(DATADIR)/icons/hicolor"; \
	fi
	@echo "Installed '$(TARGET)' in '$(DESTDIR)$(BINDIR)'"

.PHONY: app binary clean dmg install install-app install-linux install-unsupported $(TARGET) $(TARGET)-native

clean: ## Remove all build artifacts
	@cargo clean
