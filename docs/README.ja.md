# Remya Core

[English](../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | **日本語**

Hyprland/Linux 上で動作する Remya アプリ（[Bar](https://github.com/remya-apps/remya-bar)、[Launcher](https://github.com/remya-apps/remya-launcher)、[Screen Capture](https://github.com/remya-apps/remya-screen-capture)、[Settings](https://github.com/remya-apps/remya-settings)）の共通バックエンドです。各アプリが必要とする Remya コンポーネントは Remya Core だけなので、使いたいアプリを個別にインストールできます。

> [!CAUTION]
> これはベータ版です。リリースごとにインターフェースが変わる場合があります。

## 構成

- `remyad` は Rust 製の常駐デーモンです。セッションバス上で `top.remya.Core1` として動作し、ユーザーユニット `top.remya.core.service` または D-Bus アクティベーションによって起動します。
- `remya` は D-Bus API の全機能を利用できるコマンドラインツールです。
- `remya-core-update` は root 権限でシステムを更新するツールです。pkexec を介して固定のコマンド `pacman -Syu` を 1 回実行します。
- `packages/remya_client` は Dart のみで実装したクライアントです。
- `packages/remya_ui` は Flutter アプリで共通のテーマ、設定用の UI 部品、ファイルプレビューを提供します。
- [`packages/remya_file_icons`](../packages/remya_file_icons) は Material Icon Theme のアイコン、ファイルに応じたアイコンの選択機能、テーマに合わせて表示が変わる Flutter のタイルを提供します。

## 設定の階層

| 階層 | 管理元 | 保存先 |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| システム | `crates/` 内の機能別クレート | `$XDG_CONFIG_HOME/remya/system/` |
| 共通 | テーマ、フォント、言語、表示形式、アクセントカラー、AI プロバイダー | `$XDG_CONFIG_HOME/remya/shared/` |
| アプリ | 各アプリの登録ファイル `remya/apps/<id>.json` | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Remya アプリの表示言語は共通です。既定ではシステムの言語に従いますが、システムのロケールを変更せずに 20 言語から選ぶこともできます。詳しくは[表示言語](public-api.md#interface-language)をご覧ください。

[キーボードショートカット](input.md)は、キーを押したときにも離したときにも実行できます。左または右の Super キーを単独で押し、離したときに動作するように設定することもできます。

Core がシステムの各機能を管理し始めるのは、Manage が明示的に呼び出されたとき（Settings で該当ページを開いたときを含む）、または Set か Resolve が成功したときです。Bar をインストールしただけではシステム設定の管理は始まりません。

管理対象の設定が Remya の外部で変更されると、Core は次の更新時に新しい値を検証できた場合に限り、保存済みのコピーを更新します。このとき、システムへの書き戻しは行いません。確認待ちの変更や書き込みに失敗した設定は保持されます。詳しくは [XDG のディレクトリ構成](xdg-layout.md)、[公開 API](public-api.md)、[アプリ設定](app-preferences.md)をご覧ください。

[明るさの自動調整](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md)は、対応するディスプレイごとに独立して動作します。既定では無効です。Core は環境光センサーまたは日照の推定値を使い、カメラはユーザーが選択した場合にのみ使用します。カメラによる測定間隔は 1～120 分に設定できます。カメラが覆われていることを検出すると、Core は定期測定を一時停止します。

## インストール

Core はセッションバス上の D-Bus API `top.remya.Core1` と
ユーザーユニット `top.remya.core.service` を提供します。Arch Linux では、
ほかの Remya アプリより先に Core をインストールしてください。

### Arch Linux (AUR)

ソースからビルドする場合は `remya-core` を、ビルド済みの x86_64 パッケージを使う場合は `remya-core-bin` を選びます。
ビルド済みパッケージのインストール例を以下に示します。

```bash
paru -S remya-core-bin
```

AUR パッケージには、Settings の認可ヘルパー、システム更新ツール、
更新ツール用の polkit ルールが含まれています。
詳しくは[システムの更新](updates.md#system-setup)をご覧ください。

### NixOS (x86_64)

Core を単独でインストールするには、このリリースを flake の入力に追加します。
NixOS のモジュール一覧に `inputs.remya-core.nixosModules.default` を追加し、システムを再ビルドしてください。

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

このモジュールは CLI とユーザーサービスをインストールし、D-Bus アクティベーションを設定します。
各 Remya アプリの NixOS モジュールには、対応するバージョンの Core パッケージがすでに含まれています。
システムの更新には NixOS の仕組みを使用してください。

### Arch Linux（リリースアーカイブから手動でインストール）

[Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) から Linux x86_64 用のアーカイブと `SHA256SUMS` を空のディレクトリにダウンロードします。

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

管理者権限で実行するコマンドは、Settings が認可を受けてシステム設定を変更する際に使うヘルパーをインストールします。
Core のアップグレード時にもこのコマンドを再実行してください。ユーザー向けインストーラーは、
`remya` コマンド、D-Bus アクティベーション、グラフィカルセッションの開始時に起動する
ユーザーサービスを追加します。Arch 用の更新ツールを任意で設定するスクリプトは、Core のソースツリーにあります。[システムの更新](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup)と
[ビルド、インストール、移行の手順](xdg-layout.md)もご覧ください。

## 開発

ビルド、検証、NixOS シェルについては[開発](https://apps.remya.top/docs/core/development)をご覧ください。

再読み込み時のメモリ使用量の確認方法と、Bar、Launcher、Screen Capture で共通の測定方法については[ベンチマーク](https://apps.remya.top/docs/core/benchmark)をご覧ください。

## ライセンス

[PolyForm Noncommercial License 1.0.0](../LICENSE)。
