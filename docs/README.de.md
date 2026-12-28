# Remya Core

[English](../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [Русский](README.ru.md) | **Deutsch** | [Español](README.es.md) | [日本語](README.ja.md)

Gemeinsames Backend für die Remya-Anwendungen unter Hyprland/Linux. [Bar](https://github.com/remya-apps/remya-bar), [Launcher](https://github.com/remya-apps/remya-launcher), [Screen Capture](https://github.com/remya-apps/remya-screen-capture) und [Settings](https://github.com/remya-apps/remya-settings) benötigen jeweils nur Remya Core und lassen sich unabhängig voneinander installieren.

> [!CAUTION]
> Dies ist eine Betaversion. Die Schnittstellen können sich von Version zu Version ändern.

## Bestandteile

- `remyad` ist der in Rust geschriebene Hintergrunddienst. Er ist auf dem Sitzungsbus unter `top.remya.Core1` erreichbar und startet über die Benutzer-Unit `top.remya.core.service` oder per D-Bus-Aktivierung.
- `remya` stellt alle Funktionen der D-Bus-API auf der Kommandozeile bereit.
- `remya-core-update` führt für Systemaktualisierungen über pkexec als root den fest vorgegebenen Befehl `pacman -Syu` einmal aus.
- `packages/remya_client` ist der reine Dart-Client.
- `packages/remya_ui` enthält gemeinsame Flutter-Designs, Bedienelemente für Einstellungen und Dateivorschauen.
- [`packages/remya_file_icons`](../packages/remya_file_icons) enthält die Symbole von Material Icon Theme, ordnet sie Dateien zu und bietet Flutter-Kacheln, die sich dem Design anpassen.

## Einstellungsebenen

| Ebene | Zuständigkeit | Speicherort |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| System | Funktionsspezifische Crates in `crates/` | `$XDG_CONFIG_HOME/remya/system/` |
| Gemeinsam | Design, Schriftarten, Sprache, Formate, Akzentfarbe, KI-Anbieter | `$XDG_CONFIG_HOME/remya/shared/` |
| Anwendung | Registrierung der jeweiligen Anwendung in `remya/apps/<id>.json` | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Alle Remya-Anwendungen verwenden dieselbe Sprache für die Benutzeroberfläche. Standardmäßig übernehmen sie die Systemsprache. Sie können eine von 20 Sprachen auswählen, ohne die Gebietseinstellungen des Systems zu ändern. Siehe [Sprache der Benutzeroberfläche](public-api.md#interface-language).

[Tastenkürzel](input.md) können beim Drücken oder Loslassen einer Taste eine Aktion auslösen. Auch die linke oder rechte Super-Taste lässt sich einzeln so belegen, dass die Aktion beim Loslassen ausgelöst wird.

Core übernimmt die Verwaltung einer Systemfunktion nach einem ausdrücklichen Manage-Aufruf, etwa beim Öffnen der zugehörigen Seite in Settings, oder nach einem erfolgreichen Set- oder Resolve-Aufruf. Die alleinige Installation von Bar aktiviert die Verwaltung der Systemeinstellungen nicht.

Ändert sich eine verwaltete Einstellung außerhalb von Remya, aktualisiert Core beim nächsten Einlesen die gespeicherte Kopie, sofern sich der neue Wert überprüfen lässt. Dabei schreibt Core nichts ins System zurück. Ausstehende Bestätigungen und fehlgeschlagene Schreibvorgänge bleiben erhalten. Siehe [XDG-Verzeichnisstruktur](xdg-layout.md), [öffentliche API](public-api.md) und [Anwendungseinstellungen](app-preferences.md).

Die [automatische Helligkeitsregelung](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md) regelt jeden unterstützten Bildschirm einzeln. Sie ist standardmäßig ausgeschaltet. Core verwendet einen Umgebungslichtsensor oder schätzt das Tageslicht. Eine Kamera kommt nur zum Einsatz, wenn Sie eine auswählen. Das Messintervall der Kamera lässt sich auf 1 bis 120 Minuten einstellen. Erkennt Core eine abgedeckte Kamera, pausiert es die geplanten Messungen.

## Installation

Core stellt die D-Bus-API `top.remya.Core1` auf dem Sitzungsbus und die Benutzer-Unit `top.remya.core.service` bereit. Installieren Sie unter Arch Linux zunächst Core und danach die anderen Remya-Anwendungen.

### Arch Linux (AUR)

Wählen Sie `remya-core` für den Bau aus dem Quellcode oder `remya-core-bin` für das vorgefertigte x86_64-Paket. So installieren Sie das Binärpaket.

```bash
paru -S remya-core-bin
```

Die AUR-Pakete enthalten das Hilfsprogramm für die Autorisierung in Settings, das Programm für Systemaktualisierungen und die zugehörige polkit-Regel. Einzelheiten finden Sie unter [Systemaktualisierungen](updates.md#system-setup).

### NixOS (x86_64)

Um Core einzeln zu installieren, fügen Sie diese Version als Flake-Input hinzu. Nehmen Sie `inputs.remya-core.nixosModules.default` in Ihre NixOS-Modulliste auf und bauen Sie das System neu.

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

Das Modul installiert das Kommandozeilenprogramm, den Benutzerdienst und die D-Bus-Aktivierung. Das NixOS-Modul jeder Remya-Anwendung enthält bereits das passende Core-Paket. Verwenden Sie für Systemaktualisierungen NixOS.

### Arch Linux (manuelle Installation aus dem Release-Archiv)

Laden Sie das Linux-Archiv für x86_64 und `SHA256SUMS` von [Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) in ein leeres Verzeichnis herunter.

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

Der Befehl mit Administratorrechten installiert das Hilfsprogramm, mit dem Settings autorisierte Systemänderungen durchführt. Führen Sie ihn bei jeder Aktualisierung von Core erneut aus. Die Installation für den aktuellen Benutzer richtet den Befehl `remya`, die D-Bus-Aktivierung und einen Benutzerdienst ein, der mit der grafischen Sitzung startet. Das Einrichtungsskript für das optionale Arch-Aktualisierungsprogramm finden Sie im Quellbaum von Core. Siehe [Systemaktualisierungen](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup) und [Anleitung zu Build, Installation und Migration](xdg-layout.md).

## Entwicklung

Die Hinweise zu Build, Prüfungen und NixOS-Shell finden Sie unter [Entwicklung](https://apps.remya.top/docs/core/development).

Der [Benchmark](https://apps.remya.top/docs/core/benchmark) beschreibt die Prüfung des Speicherverbrauchs beim Neuladen und das gemeinsame Messverfahren für Bar, Launcher und Screen Capture.

## Lizenz

[PolyForm Noncommercial License 1.0.0](../LICENSE).
