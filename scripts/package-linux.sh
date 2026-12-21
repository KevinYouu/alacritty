#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  echo "Usage: $0 <tag> [output-dir]" >&2
  exit 1
fi

TAG="$1"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${2:-$ROOT/target/package}"
BINARY="$ROOT/target/release/alacritty"

if [ ! -f "$BINARY" ]; then
  echo "error: $BINARY not found; run 'cargo build --release' first" >&2
  exit 1
fi

for tool in scdoc gzip install dpkg-deb readelf; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "error: required tool '$tool' was not found" >&2
    exit 1
  fi
done

case "$(uname -m)" in
  x86_64) DEB_ARCH="amd64" ;;
  aarch64|arm64) DEB_ARCH="arm64" ;;
  *)
    echo "error: unsupported Linux architecture: $(uname -m)" >&2
    exit 1
    ;;
esac

MACHINE_ARCH="$(uname -m)"
VERSION="${TAG#v}"
if [ -z "$VERSION" ]; then
  echo "error: could not derive a package version from tag '$TAG'" >&2
  exit 1
fi
REPO="${GITHUB_REPOSITORY:-KevinYouu/alacritty}"

# Derive the declared libc6 minimum from the highest GLIBC_* symbol version
# actually required by the built binary.
REQUIRED_GLIBC="$(readelf --version-info "$BINARY" |
  sed -n 's/.*Name: GLIBC_\([0-9][0-9.]*\).*/\1/p' |
  sort -V | tail -n 1)"
if [ -z "$REQUIRED_GLIBC" ]; then
  echo "error: could not determine the minimum glibc version required by $BINARY" >&2
  exit 1
fi

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/alacritty-package.XXXXXX")"
cleanup() {
  rm -rf "$STAGE"
}
trap cleanup EXIT

PKG_ROOT="$STAGE/root"
mkdir -p "$PKG_ROOT"

install -Dm755 "$BINARY" "$PKG_ROOT/usr/bin/alacritty"
install -Dm644 "$ROOT/extra/linux/Alacritty.desktop" \
  "$PKG_ROOT/usr/share/applications/Alacritty.desktop"
install -Dm644 "$ROOT/extra/linux/org.alacritty.Alacritty.appdata.xml" \
  "$PKG_ROOT/usr/share/metainfo/org.alacritty.Alacritty.appdata.xml"
install -Dm644 "$ROOT/extra/logo/alacritty.png" \
  "$PKG_ROOT/usr/share/pixmaps/Alacritty.png"
install -Dm644 "$ROOT/extra/logo/alacritty.png" \
  "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/Alacritty.png"
install -Dm644 "$ROOT/LICENSE-APACHE" "$PKG_ROOT/usr/share/doc/alacritty/LICENSE-APACHE"
install -Dm644 "$ROOT/LICENSE-MIT" "$PKG_ROOT/usr/share/doc/alacritty/LICENSE-MIT"

install -Dm644 "$ROOT/extra/completions/alacritty.bash" \
  "$PKG_ROOT/usr/share/bash-completion/completions/alacritty"
install -Dm644 "$ROOT/extra/completions/alacritty.fish" \
  "$PKG_ROOT/usr/share/fish/vendor_completions.d/alacritty.fish"
install -Dm644 "$ROOT/extra/completions/_alacritty" \
  "$PKG_ROOT/usr/share/zsh/vendor-completions/_alacritty"

install_manpage() {
  local section="$1"
  local source="$2"
  local name="$3"
  install -d "$PKG_ROOT/usr/share/man/man$section"
  scdoc < "$ROOT/$source" | gzip -9n > "$PKG_ROOT/usr/share/man/man$section/$name.gz"
}

install_manpage 1 extra/man/alacritty.1.scd alacritty.1
install_manpage 1 extra/man/alacritty-msg.1.scd alacritty-msg.1
install_manpage 5 extra/man/alacritty.5.scd alacritty.5
install_manpage 5 extra/man/alacritty-bindings.5.scd alacritty-bindings.5
install_manpage 7 extra/man/alacritty-escapes.7.scd alacritty-escapes.7

# Terminfo entries are provided by ncurses-term to avoid conflicting distro files.
INSTALLED_SIZE="$(du -sk "$PKG_ROOT" | cut -f1)"
mkdir -p "$PKG_ROOT/DEBIAN"
cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: alacritty
Version: $VERSION
Architecture: $DEB_ARCH
Maintainer: KevinYouu <zdy295@gmail.com>
Installed-Size: $INSTALLED_SIZE
Depends: libc6 (>= $REQUIRED_GLIBC), libegl1, libfontconfig1, libfreetype6, libgl1, libwayland-client0, libwayland-egl1, libx11-6, libxcb1, libxcb-shape0, libxcb-xfixes0, libxcb-xkb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libxrandr2, ncurses-term
Section: x11
Priority: optional
Homepage: https://github.com/$REPO
Description: A fast, cross-platform, OpenGL terminal emulator
 Alacritty is a terminal emulator focused on simplicity and performance.
 This package is built from https://github.com/$REPO.
EOF

mkdir -p "$OUT_DIR"
DEB_PATH="$OUT_DIR/Alacritty-${TAG}-linux-${MACHINE_ARCH}.deb"
BINARY_PATH="$OUT_DIR/Alacritty-${TAG}-linux-${MACHINE_ARCH}"

dpkg-deb --root-owner-group --build "$PKG_ROOT" "$DEB_PATH" >/dev/null
install -m755 "$BINARY" "$BINARY_PATH"

echo "Built $DEB_PATH"
echo "Built $BINARY_PATH"
