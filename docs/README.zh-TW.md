# Remya Core

[English](../README.md) | [简体中文](README.zh-CN.md) | **繁體中文** | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [日本語](README.ja.md)

Remya Core 是 Hyprland/Linux 上 [Bar](https://github.com/remya-apps/remya-bar)、[Launcher](https://github.com/remya-apps/remya-launcher)、[Screen Capture](https://github.com/remya-apps/remya-screen-capture) 和 [Settings](https://github.com/remya-apps/remya-settings) 的共用後端。各應用程式在 Remya 套件中只相依於 Core，可獨立安裝。

> [!CAUTION]
> 目前為 Beta 版，不同版本之間的介面可能會有變動。

## 元件

- `remyad` 是以 Rust 撰寫的常駐背景程式，在工作階段匯流排上提供 `top.remya.Core1` 服務，由使用者單元 `top.remya.core.service` 啟動或由 D-Bus 啟用。
- `remya` 是命令列工具，支援 D-Bus API 的所有操作。
- `remya-core-update` 是系統更新工具，透過 pkexec 以 root 身分執行一次固定指令 `pacman -Syu`。
- `packages/remya_client` 是純 Dart 用戶端。
- `packages/remya_ui` 提供共用的 Flutter 佈景主題、設定控制項和檔案預覽。
- [`packages/remya_file_icons`](../packages/remya_file_icons) 提供 Material Icon Theme 圖示資源、檔案比對功能，以及配合佈景主題的 Flutter 清單項目。

## 設定分層

| 層級 | 管理方式或內容 | 儲存位置 |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| 系統 | 由 `crates/` 下各功能對應的 crate 管理 | `$XDG_CONFIG_HOME/remya/system/` |
| 共用 | 佈景主題、字型、語言、格式、強調色和 AI 服務供應商 | `$XDG_CONFIG_HOME/remya/shared/` |
| 應用程式 | 由各應用程式的 `remya/apps/<id>.json` 註冊檔宣告 | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Remya 應用程式共用同一種介面語言，預設跟隨系統。你可以從 20 種語言中選擇，無須變更系統地區設定。詳見[介面語言](public-api.md#interface-language)。

[鍵盤快速鍵](input.md)可在按下或放開按鍵時觸發。你也可以單獨指定左側或右側 Super 鍵，在放開時執行動作。

明確呼叫 Manage（包括在 Settings 中開啟對應頁面時的呼叫），或成功執行 Set 或 Resolve 後，Core 才會接管對應的系統功能。只安裝 Bar 不會讓 Core 接管系統設定。

如果你在 Remya 以外的地方變更了已接管的設定，Core 會在重新整理時驗證新值。驗證通過後，Core 只更新已儲存的副本，不會寫回系統。待確認的變更和寫入失敗的紀錄都會保留。詳見 [XDG 目錄配置](xdg-layout.md)、[公開 API](public-api.md) 和[應用程式偏好設定](app-preferences.md)。

[自動亮度](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md)會分別調整每台支援的顯示器，預設關閉。Core 使用環境光感測器或估算的日光強度，只有你主動選取攝影機後才會使用它。攝影機取樣間隔可設為 1 至 120 分鐘。偵測到攝影機遭遮擋時，Core 會暫停定時取樣。

## 安裝

Core 提供工作階段層級的 D-Bus API `top.remya.Core1` 和使用者單元 `top.remya.core.service`。在 Arch Linux 上，請先安裝 Core，再安裝其他 Remya 應用程式。

### Arch Linux（AUR）

選擇 `remya-core` 從原始碼建置，或選擇 `remya-core-bin` 安裝預先編譯的 x86_64 套件。以下指令會安裝預先編譯的套件。

```bash
paru -S remya-core-bin
```

AUR 套件包含 Settings 使用的授權輔助程式、系統更新工具及其 polkit 規則。詳見[系統更新](updates.md#system-setup)。

### NixOS（x86_64）

若要單獨安裝 Core，請將發行套件加入 flake 的輸入項目，將 `inputs.remya-core.nixosModules.default` 加入 NixOS 模組清單，然後重新建置系統。

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

此模組會安裝命令列工具和使用者服務，並設定 D-Bus 啟用機制。各 Remya 應用程式的 NixOS 模組已包含相符版本的 Core。請透過 NixOS 更新系統。

### Arch Linux（手動安裝發行套件）

從 [Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) 下載 Linux x86_64 壓縮檔和 `SHA256SUMS`，存放在同一個空目錄中。

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

管理員指令會安裝供 Settings 在取得授權後變更系統的輔助程式。升級 Core 時，請再次執行該指令。使用者安裝程式會加入 `remya` 指令、設定 D-Bus 啟用機制，並安裝隨圖形工作階段啟動的使用者服務。Core 原始碼中也提供選用的 Arch 系統更新工具安裝指令碼。詳見[系統更新](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup)和[建置、安裝與移轉說明](xdg-layout.md)。

## 開發

[開發指南](https://apps.remya.top/docs/core/development)介紹建置、檢查和 NixOS shell 的使用方式。

[效能基準測試](https://apps.remya.top/docs/core/benchmark)介紹重新載入時的記憶體檢查，以及 Bar、Launcher 和 Screen Capture 共用的量測方式。

## 授權條款

[PolyForm Noncommercial License 1.0.0](../LICENSE)。
