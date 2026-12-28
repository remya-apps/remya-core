# Remya Core

[English](../README.md) | **简体中文** | [繁體中文](README.zh-TW.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [日本語](README.ja.md)

Remya Core 是 Hyprland/Linux 上 [Bar](https://github.com/remya-apps/remya-bar)、[Launcher](https://github.com/remya-apps/remya-launcher)、[Screen Capture](https://github.com/remya-apps/remya-screen-capture) 和 [Settings](https://github.com/remya-apps/remya-settings) 的共享后端。各应用在 Remya 套件中只依赖 Core，可独立安装。

> [!CAUTION]
> 当前为 Beta 版，不同版本之间的接口可能会有变化。

## 组件

- `remyad` 是常驻的 Rust 守护进程，在会话总线上提供 `top.remya.Core1` 服务，由用户单元 `top.remya.core.service` 启动或由 D-Bus 激活。
- `remya` 是命令行工具，支持 D-Bus API 的全部操作。
- `remya-core-update` 是系统更新工具，通过 pkexec 以 root 身份执行一次固定命令 `pacman -Syu`。
- `packages/remya_client` 是纯 Dart 客户端。
- `packages/remya_ui` 提供共享的 Flutter 主题、设置控件和文件预览。
- [`packages/remya_file_icons`](../packages/remya_file_icons) 提供 Material Icon Theme 图标资源、文件匹配功能和适配主题的 Flutter 列表项。

## 设置分层

| 层级 | 管理方式或内容 | 存储位置 |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| 系统 | 由 `crates/` 下各功能对应的 crate 管理 | `$XDG_CONFIG_HOME/remya/system/` |
| 共享 | 主题、字体、语言、格式、强调色和 AI 服务提供商 | `$XDG_CONFIG_HOME/remya/shared/` |
| 应用 | 由各应用的 `remya/apps/<id>.json` 注册文件声明 | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Remya 应用共用一种界面语言，默认跟随系统。你可以从 20 种语言中选择，无需更改系统区域设置。详见[界面语言](public-api.md#interface-language)。

[键盘快捷键](input.md)可以在按下或松开按键时触发。你也可以单独绑定左侧或右侧 Super 键，在松开时执行操作。

显式调用 Manage（包括在 Settings 中打开相应页面时的调用），或成功执行 Set 或 Resolve 后，Core 才会接管对应的系统功能。仅安装 Bar 不会让 Core 接管系统设置。

如果你在 Remya 之外修改了已接管的设置，Core 会在刷新时验证新值。验证通过后，Core 只更新保存的副本，不会回写系统。待确认的更改和写入失败的记录都会保留。详见 [XDG 目录布局](xdg-layout.md)、[公共 API](public-api.md) 和[应用偏好设置](app-preferences.md)。

[自动亮度](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md)会单独调节每台受支持的显示器，默认关闭。Core 使用环境光传感器或估算的日光强度，只有你主动选择摄像头后才会使用它。摄像头采样间隔可设为 1 至 120 分钟。检测到摄像头被遮挡时，Core 会暂停定时采样。

## 安装

Core 提供会话级 D-Bus API `top.remya.Core1` 和用户单元 `top.remya.core.service`。在 Arch Linux 上，请先安装 Core，再安装其他 Remya 应用。

### Arch Linux（AUR）

选择 `remya-core` 从源码构建，或选择 `remya-core-bin` 安装预编译的 x86_64 软件包。以下命令安装预编译包。

```bash
paru -S remya-core-bin
```

AUR 软件包包含 Settings 使用的授权辅助程序、系统更新工具及其 polkit 规则。详见[系统更新](updates.md#system-setup)。

### NixOS（x86_64）

要单独安装 Core，请将发行包添加为 flake 输入，将 `inputs.remya-core.nixosModules.default` 加入 NixOS 模块列表，然后重新构建系统。

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

该模块会安装命令行工具和用户服务，并配置 D-Bus 激活。各 Remya 应用的 NixOS 模块已包含匹配版本的 Core。请通过 NixOS 更新系统。

### Arch Linux（手动安装发行包）

从 [Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) 下载 Linux x86_64 压缩包和 `SHA256SUMS`，保存到同一个空目录中。

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

管理员命令会安装供 Settings 在获得授权后修改系统的辅助程序。升级 Core 时，请再次执行该命令。用户安装程序会添加 `remya` 命令、配置 D-Bus 激活，并安装随图形会话启动的用户服务。Core 源码中还提供了可选的 Arch 系统更新工具安装脚本。详见[系统更新](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup)和[构建、安装与迁移说明](xdg-layout.md)。

## 开发

[开发指南](https://apps.remya.top/docs/core/development)介绍构建、检查和 NixOS shell 的使用方法。

[基准测试](https://apps.remya.top/docs/core/benchmark)介绍重新加载时的内存检查，以及 Bar、Launcher 和 Screen Capture 共用的测量方法。

## 许可证

[PolyForm Noncommercial License 1.0.0](../LICENSE)。
