<p align="center">
    <img width="200" alt="Alacritty Logo" src="https://raw.githubusercontent.com/KevinYouu/alacritty/main/extra/logo/compat/alacritty-macos.png">
</p>

<h1 align="center">Alacritty</h1>

[English](README.md) | 简体中文

## 介绍

[Alacritty](https://github.com/alacritty/alacritty) 是一个快速、跨平台、基于 OpenGL
的终端模拟器，支持 macOS、Linux、BSD 和 Windows。

## Fork 说明

本仓库是 Alacritty 的 fork，包含以下新增功能：

- 统一 Linux、macOS 和 Windows 的 macOS 风格自定义应用图标。
- 动画覆盖式滚动条：支持淡入淡出、悬停展开、滑块平滑移动、点击轨道、拖动滑块，以及悬停在滚动条上时加速滚轮滚动。
- 按住 Shift 点击可扩展现有选区。
- macOS 透明窗口下保留不透明标题栏背景。
- 可通过 `window.maximum_fps` 配置渲染帧率上限（设为 `0` 禁用限制）。
- 窗口长时间被遮挡后释放 GPU 资源。

## 快速安装

### 一键安装

在 macOS 或 Linux 上安装最新版本：

```sh
curl -fsSL https://raw.githubusercontent.com/KevinYouu/alacritty/main/install.sh | sh
```

安装指定发布标签：

```sh
curl -fsSL https://raw.githubusercontent.com/KevinYouu/alacritty/main/install.sh | \
  ALACRITTY_VERSION=<tag> sh
```

安装脚本会在 macOS 上下载 DMG 并安装到 `/Applications/Alacritty.app`，在 Linux
上下载 `.deb` 包或独立二进制文件。Linux 预编译版本要求 glibc 2.35 或更高版本；基于
musl 的发行版需要从源码构建。

Windows 用户可从[发布页面](https://github.com/KevinYouu/alacritty/releases)下载并运行
x64 MSI 安装包。

### 从源码构建

在 macOS 上直接构建并安装应用包：

```sh
make install-app
```

其他平台及手动构建说明请参见 [INSTALL.md](INSTALL.md)。

系统要求：

- 至少支持 OpenGL ES 2.0
- Windows 10 1809 或更高版本，并支持 ConPTY

## 配置

配置说明可通过 `man 5 alacritty` 或访问
[Alacritty 官网](https://alacritty.org/config-alacritty.html) 查看。

Alacritty 不会自动创建配置文件，它会按以下顺序查找：

1. `$XDG_CONFIG_HOME/alacritty/alacritty.toml`
2. `$XDG_CONFIG_HOME/alacritty.toml`
3. `$HOME/.config/alacritty/alacritty.toml`
4. `$HOME/.alacritty.toml`
5. `/etc/alacritty/alacritty.toml`

在 Windows 上，配置文件查找路径为：

- `%APPDATA%\alacritty\alacritty.toml`

## 参考链接

- [功能特性](docs/features.md)
- [安装指南](INSTALL.md)
- [发布页面](https://github.com/KevinYouu/alacritty/releases)
- [上游 Alacritty](https://github.com/alacritty/alacritty)
- [Apache 2.0 许可证](LICENSE-APACHE)
