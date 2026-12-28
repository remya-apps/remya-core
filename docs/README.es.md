# Remya Core

[English](../README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | **Español** | [日本語](README.ja.md)

Backend compartido de las aplicaciones de Remya en Hyprland/Linux. [Bar](https://github.com/remya-apps/remya-bar), [Launcher](https://github.com/remya-apps/remya-launcher), [Screen Capture](https://github.com/remya-apps/remya-screen-capture) y [Settings](https://github.com/remya-apps/remya-settings) solo dependen de Remya Core, por lo que puedes instalar cada aplicación por separado.

> [!CAUTION]
> Esta es una versión beta. Las interfaces pueden cambiar de una versión a otra.

## Componentes

- `remyad` es el demonio residente escrito en Rust. Está disponible en el bus de sesión con el nombre `top.remya.Core1` y se inicia mediante la unidad de usuario `top.remya.core.service` o por activación de D-Bus.
- `remya` ofrece todas las funciones de la API de D-Bus desde la línea de comandos.
- `remya-core-update` actualiza el sistema como root mediante pkexec. Ejecuta una sola vez el comando fijo `pacman -Syu`.
- `packages/remya_client` es el cliente escrito íntegramente en Dart.
- `packages/remya_ui` contiene temas de Flutter, controles de configuración y vistas previas de archivos compartidos entre las aplicaciones.
- [`packages/remya_file_icons`](../packages/remya_file_icons) incluye los iconos de Material Icon Theme, los asocia a los archivos y proporciona mosaicos de Flutter que se adaptan al tema.

## Niveles de configuración

| Nivel | Responsable | Ubicación |
| ------ | --------------------------------------------------------- | -------------------------------------------- |
| Sistema | Crates de cada función en `crates/` | `$XDG_CONFIG_HOME/remya/system/` |
| Compartido | Tema, fuentes, idioma, formatos, color de acento y proveedores de IA | `$XDG_CONFIG_HOME/remya/shared/` |
| Aplicación | Registro de cada aplicación en `remya/apps/<id>.json` | `$XDG_CONFIG_HOME/remya/<app>/settings.toml` |

Las aplicaciones de Remya comparten el idioma de la interfaz. Por defecto usan el idioma del sistema. Puedes elegir entre 20 idiomas sin cambiar la configuración regional del sistema. Consulta [Idioma de la interfaz](public-api.md#interface-language).

Los [atajos de teclado](input.md) pueden activar una acción al pulsar o soltar una tecla. Puedes asignar una acción a la tecla Super izquierda o derecha por sí sola para que se ejecute al soltarla.

Core empieza a gestionar una función del sistema tras una llamada explícita a Manage, como la que se realiza al abrir su página en Settings, o cuando una llamada a Set o Resolve se completa con éxito. Instalar únicamente Bar deja los ajustes del sistema sin gestionar.

Cuando un ajuste gestionado cambia fuera de Remya, Core actualiza su copia guardada en la siguiente lectura si puede verificar el nuevo valor. Durante este proceso no escribe en el sistema. Core conserva las confirmaciones pendientes y las operaciones de escritura fallidas. Consulta la [estructura de directorios XDG](xdg-layout.md), la [API pública](public-api.md) y las [preferencias de las aplicaciones](app-preferences.md).

El [brillo automático](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/auto-brightness.md) ajusta cada pantalla compatible de forma independiente. Está desactivado por defecto. Core utiliza un sensor de luz ambiental o una estimación de la luz diurna. Solo usa una cámara si seleccionas una. Puedes configurar el intervalo entre mediciones de la cámara de 1 a 120 minutos. Si Core detecta que la cámara está cubierta, pausa las mediciones programadas.

## Instalación

Core proporciona la API de D-Bus `top.remya.Core1` en el bus de sesión y la unidad de usuario `top.remya.core.service`. En Arch Linux, instala Core antes que las demás aplicaciones de Remya.

### Arch Linux (AUR)

Elige `remya-core` para compilar desde el código fuente o `remya-core-bin` para instalar el paquete precompilado para x86_64. Por ejemplo, puedes instalar el paquete precompilado con este comando.

```bash
paru -S remya-core-bin
```

Los paquetes de AUR incluyen el asistente de autorización de Settings, el actualizador del sistema y la regla de polkit del actualizador. Consulta [Actualizaciones del sistema](updates.md#system-setup) para más información.

### NixOS (x86_64)

Para instalar Core por separado, añade esta versión como entrada de tu flake. Incluye `inputs.remya-core.nixosModules.default` en la lista de módulos de NixOS y vuelve a compilar el sistema.

```nix
inputs.remya-core.url = "tarball+https://github.com/remya-apps/remya-core/releases/download/v0.7.0/remya-core-0.7.0-nix-x86_64.tar.gz";
```

El módulo instala la interfaz de línea de comandos, el servicio de usuario y la activación de D-Bus. El módulo de NixOS de cada aplicación de Remya ya incluye el paquete de Core correspondiente. Usa NixOS para actualizar el sistema.

### Arch Linux (instalación manual desde el archivo de la versión)

Descarga el archivo para Linux x86_64 y `SHA256SUMS` desde [Core 0.7.0](https://github.com/remya-apps/remya-core/releases/tag/v0.7.0) en un directorio vacío.

```bash
sha256sum -c SHA256SUMS --ignore-missing
tar --zstd -xf ./remya_core-0.7.0-linux-x86_64.tar.zst
cd ./remya_core-0.7.0-linux-x86_64
sudo python tool/install.py --privileged-helper
python tool/install.py
```

El comando con privilegios de administrador instala el asistente que usa Settings para efectuar cambios autorizados en el sistema. Vuelve a ejecutarlo al actualizar Core. El instalador de usuario añade el comando `remya`, la activación de D-Bus y un servicio de usuario que se inicia con la sesión gráfica. El script de configuración del actualizador opcional de Arch está en el árbol de código fuente de Core. Consulta [Actualizaciones del sistema](https://github.com/remya-apps/remya-core/blob/v0.7.0/docs/updates.md#system-setup) y las [instrucciones de compilación, instalación y migración](xdg-layout.md).

## Desarrollo

La sección [Desarrollo](https://apps.remya.top/docs/core/development) explica la compilación, las comprobaciones y el entorno de shell de NixOS.

Las [pruebas de rendimiento](https://apps.remya.top/docs/core/benchmark) describen la comprobación del consumo de memoria al recargar y el método de medición común a Bar, Launcher y Screen Capture.

## Licencia

[PolyForm Noncommercial License 1.0.0](../LICENSE).
