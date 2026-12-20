<p align="center">
    <img width="200" alt="Alacritty Logo" src="https://raw.githubusercontent.com/KevinYouu/alacritty/main/extra/logo/compat/alacritty-macos.png">
</p>

<h1 align="center">Alacritty</h1>

English | [简体中文](README.zh-CN.md)

## Introduction

[Alacritty](https://github.com/alacritty/alacritty) is a fast, cross-platform,
OpenGL terminal emulator for macOS, Linux, BSD and Windows.

## Fork

This repository is a fork of Alacritty with the following additions:

- Custom macOS-style application icon unified across Linux, macOS, and Windows.
- Animated overlay scrollbar with fade, hover expansion, smooth thumb motion, track
  clicking, thumb dragging, and faster wheel scrolling over the scrollbar.
- Shift-click to extend an existing selection.
- Opaque macOS titlebar backdrop for transparent windows.
- Configurable rendering framerate limit via `window.maximum_fps` (`0` disables the
  limit).
- GPU resources are released for windows that remain occluded.

## Quick Installation

### One-click installer

Install the latest release on macOS or Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/KevinYouu/alacritty/main/install.sh | sh
```

To install a specific release tag:

```sh
curl -fsSL https://raw.githubusercontent.com/KevinYouu/alacritty/main/install.sh | \
  ALACRITTY_VERSION=<tag> sh
```

The installer downloads the macOS DMG into `/Applications/Alacritty.app`, or the
Linux `.deb` package or standalone binary. Linux release builds require glibc
2.35 or newer; musl-based distributions must build from source.

Windows users can download and run the x64 MSI installer from the
[releases page](https://github.com/KevinYouu/alacritty/releases).

### Build from source

On macOS, build and install the application bundle directly:

```sh
make install-app
```

For other platforms and manual build instructions, see [INSTALL.md](INSTALL.md).

Requirements:

- At least OpenGL ES 2.0
- Windows 10 version 1809 or higher with ConPTY support

## Configuration

Configuration is documented in `man 5 alacritty` or on the
[Alacritty website](https://alacritty.org/config-alacritty.html).

Alacritty does not create a configuration file automatically. It looks for one
in the following locations:

1. `$XDG_CONFIG_HOME/alacritty/alacritty.toml`
2. `$XDG_CONFIG_HOME/alacritty.toml`
3. `$HOME/.config/alacritty/alacritty.toml`
4. `$HOME/.alacritty.toml`
5. `/etc/alacritty/alacritty.toml`

On Windows, the configuration file is looked up at:

- `%APPDATA%\alacritty\alacritty.toml`

## References

- [Features](docs/features.md)
- [Installation guide](INSTALL.md)
- [Releases](https://github.com/KevinYouu/alacritty/releases)
- [Upstream Alacritty](https://github.com/alacritty/alacritty)
- [Apache License, Version 2.0](LICENSE-APACHE)
