#!/bin/sh
# One-click installer for releases published by this repository.
set -eu

REPO="${ALACRITTY_REPO:-KevinYouu/alacritty}"
VERSION=""
# Keep in sync with the glibc version of the release runner in
# .github/workflows/release.yml (ubuntu-22.04).
MIN_GLIBC_VERSION="2.35"

log() {
  printf '%s\n' "$*"
}

fail() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

usage() {
  cat <<EOF
Install Alacritty from https://github.com/$REPO/releases.

Usage:
  install.sh [--version <tag>]
  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | sh

Options:
  -v, --version <tag>   Install a specific release tag (default: latest release)

Environment:
  ALACRITTY_VERSION     Same as --version
  ALACRITTY_REPO        GitHub repository (default: KevinYouu/alacritty)
  ALACRITTY_APP_DIR     macOS application directory (default: /Applications)
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    -v|--version)
      [ "$#" -ge 2 ] || fail "Missing value for $1"
      VERSION="$2"
      shift 2
      ;;
    --version=*)
      VERSION="${1#*=}"
      shift
      ;;
    -*)
      fail "Unknown option: $1"
      ;;
    *)
      [ -z "$VERSION" ] || fail "Unexpected argument: $1"
      VERSION="$1"
      shift
      ;;
  esac
done

if [ -z "$VERSION" ] && [ -n "${ALACRITTY_VERSION:-}" ]; then
  VERSION="$ALACRITTY_VERSION"
fi

have curl || fail "curl is required"
have mktemp || fail "mktemp is required"

OS="$(uname -s)"
case "$OS" in
  Darwin) PLATFORM="macos" ;;
  Linux) PLATFORM="linux" ;;
  MINGW*|MSYS*|CYGWIN*)
    fail "Windows is not supported by install.sh; download the MSI installer from https://github.com/$REPO/releases"
    ;;
  *) fail "Unsupported operating system: $OS" ;;
esac

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/alacritty-install.XXXXXX")"
MOUNT_DIR=""

cleanup() {
  trap - 0 1 2 15
  if [ -n "$MOUNT_DIR" ] && [ -d "$MOUNT_DIR" ]; then
    hdiutil detach "$MOUNT_DIR" >/dev/null 2>&1 || true
  fi
  rm -rf "$TMP_DIR"
}
trap cleanup 0 1 2 15

download() {
  url="$1"
  dest="$2"
  log "Downloading $url"
  curl -fL --retry 3 --retry-delay 2 --connect-timeout 15 -o "$dest" "$url"
}

download_or_fail() {
  download "$1" "$2" || fail "Failed to download $1"
}

if [ -z "$VERSION" ]; then
  release_json="$(curl -fsSL --connect-timeout 15 \
    "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null)" ||
    fail "Could not determine the latest release for $REPO. Specify a tag with --version or ALACRITTY_VERSION."
  VERSION="$(printf '%s\n' "$release_json" |
    sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  [ -n "$VERSION" ] || fail "Could not parse the latest release tag for $REPO"
fi

as_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  else
    have sudo || fail "Administrator privileges are required, but sudo is not available"
    sudo "$@"
  fi
}

install_macos() {
  have hdiutil || fail "hdiutil is required on macOS"

  case "$(uname -m)" in
    arm64) macos_arch="arm64" ;;
    x86_64)
      # Detect Apple Silicon running under Rosetta translation.
      if [ "$(sysctl -in sysctl.proc_translated 2>/dev/null || true)" = "1" ]; then
        macos_arch="arm64"
      else
        macos_arch="x86_64"
      fi
      ;;
    *) fail "Unsupported macOS architecture: $(uname -m)" ;;
  esac

  asset="Alacritty-${VERSION}-macos-${macos_arch}.dmg"
  if ! download "https://github.com/$REPO/releases/download/$VERSION/$asset" "$TMP_DIR/$asset"; then
    # Older releases only provide a single universal DMG.
    asset="Alacritty-${VERSION}.dmg"
    download_or_fail "https://github.com/$REPO/releases/download/$VERSION/$asset" "$TMP_DIR/$asset"
  fi

  MOUNT_DIR="$TMP_DIR/mnt"
  mkdir -p "$MOUNT_DIR"
  hdiutil attach -nobrowse -noautoopen -mountpoint "$MOUNT_DIR" "$TMP_DIR/$asset" >/dev/null ||
    fail "Failed to mount $asset"

  app_src="$MOUNT_DIR/Alacritty.app"
  if [ ! -d "$app_src" ]; then
    app_src="$(find "$MOUNT_DIR" -maxdepth 1 -name '*.app' -print | head -n 1)"
  fi
  [ -n "$app_src" ] && [ -d "$app_src" ] || fail "Alacritty.app not found in $asset"

  install_dir="${ALACRITTY_APP_DIR:-/Applications}"
  dest="$install_dir/Alacritty.app"

  if ! mkdir -p "$install_dir" 2>/dev/null; then
    as_root mkdir -p "$install_dir"
  fi

  if [ -w "$install_dir" ]; then
    rm -rf "$dest"
    cp -R "$app_src" "$dest"
    xattr -dr com.apple.quarantine "$dest" >/dev/null 2>&1 || true
  else
    log "Installing to $dest (administrator privileges required)..."
    as_root rm -rf "$dest"
    as_root cp -R "$app_src" "$dest"
    as_root xattr -dr com.apple.quarantine "$dest" >/dev/null 2>&1 || true
  fi

  log "Installed Alacritty to $dest"
}

version_at_least() {
  awk -v actual="$1" -v minimum="$2" 'BEGIN {
    n = split(actual, a, ".");
    m = split(minimum, b, ".");
    count = n > m ? n : m;
    for (i = 1; i <= count; i++) {
      ai = a[i] + 0;
      bi = b[i] + 0;
      if (ai > bi) exit 0;
      if (ai < bi) exit 1;
    }
    exit 0;
  }'
}

check_linux_runtime() {
  glibc_version=""
  if have getconf; then
    glibc_version="$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{print $2}')"
  fi

  if [ -z "$glibc_version" ] && have ldd; then
    ldd_version="$(ldd --version 2>&1 || true)"
    case "$ldd_version" in
      *musl*)
        fail "musl-based Linux systems are not supported by prebuilt releases. Build Alacritty from source instead."
        ;;
    esac
    glibc_version="$(printf '%s\n' "$ldd_version" | awk 'NR == 1 {print $NF}')"
  fi

  if [ -z "$glibc_version" ]; then
    if [ -f /etc/alpine-release ]; then
      fail "musl-based Linux systems are not supported by prebuilt releases. Build Alacritty from source instead."
    fi
    fail "Could not determine the glibc version. Prebuilt Linux packages require glibc >= $MIN_GLIBC_VERSION."
  fi

  case "$glibc_version" in
    *[!0-9.]*)
      fail "Could not determine the glibc version. Prebuilt Linux packages require glibc >= $MIN_GLIBC_VERSION."
      ;;
  esac

  if ! version_at_least "$glibc_version" "$MIN_GLIBC_VERSION"; then
    fail "glibc $glibc_version is too old. Prebuilt Linux packages require glibc >= $MIN_GLIBC_VERSION."
  fi
}

install_linux() {
  if [ "$(uname -m)" != "x86_64" ]; then
    fail "Linux release installers are only available for x86_64"
  fi

  check_linux_runtime

  if have apt-get && have dpkg; then
    asset="Alacritty-${VERSION}-linux-x86_64.deb"
    if download "https://github.com/$REPO/releases/download/$VERSION/$asset" "$TMP_DIR/$asset"; then
      log "Installing $asset..."
      if as_root apt-get install -y "$TMP_DIR/$asset"; then
        cleanup_legacy_linux_binaries
        log "Installed Alacritty"
        return
      fi
      log "Failed to install $asset; falling back to the standalone binary."
    else
      log "Failed to download $asset; falling back to the standalone binary."
    fi
  fi

  asset="Alacritty-${VERSION}-linux-x86_64"
  download_or_fail "https://github.com/$REPO/releases/download/$VERSION/$asset" "$TMP_DIR/$asset"
  log "Installing $asset to /usr/bin/alacritty..."
  install_linux_binary "$TMP_DIR/$asset"
  cleanup_legacy_linux_binaries

  log "Installed Alacritty"
}

cleanup_legacy_linux_binaries() {
  for legacy in /usr/local/bin/alacritty; do
    if [ -e "$legacy" ] || [ -L "$legacy" ]; then
      as_root rm -f "$legacy" || log "Warning: failed to remove stale binary '$legacy'"
    fi
  done

  if [ -n "${HOME:-}" ]; then
    legacy="$HOME/.local/bin/alacritty"
    if [ -e "$legacy" ] || [ -L "$legacy" ]; then
      as_root rm -f "$legacy" || log "Warning: failed to remove stale binary '$legacy'"
    fi
  fi
}

install_linux_binary() {
  destination_dir="/usr/bin"
  destination="$destination_dir/alacritty"
  temporary="$destination_dir/.alacritty-install.$$"

  as_root mkdir -p "$destination_dir"
  as_root rm -f "$temporary"
  if ! as_root cp "$1" "$temporary" ||
    ! as_root chmod 0755 "$temporary"; then
    as_root rm -f "$temporary" >/dev/null 2>&1 || true
    fail "Failed to stage Alacritty binary in $destination_dir"
  fi

  if [ -L "$destination" ] || [ -d "$destination" ]; then
    as_root rm -rf "$destination"
  fi
  if ! as_root mv -f "$temporary" "$destination"; then
    as_root rm -f "$temporary" >/dev/null 2>&1 || true
    fail "Failed to install Alacritty to $destination"
  fi
}

if [ "$PLATFORM" = "macos" ]; then
  install_macos
else
  install_linux
fi
