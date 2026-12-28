# Chrust

Navegador de escritorio para Windows, sencillo y con bloqueador de anuncios
integrado. La interfaz está escrita en Rust con [egui](https://github.com/emilk/egui)
y las páginas las muestra [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/),
a través de [wry](https://github.com/tauri-apps/wry).

Chrust no tiene un motor web propio: la compatibilidad y la seguridad de las
páginas son las de WebView2 (Chromium).

![Página de inicio en modo oscuro](docs/inicio-oscuro.png)

![Ajustes en modo claro](docs/ajustes-claro.png)

## Funciones

- **Pestañas:** abrir, cerrar, reordenar y reabrir las cerradas. Las ventanas
  emergentes se abren como pestaña, así que funcionan los inicios de sesión.
- **Sesión:** al abrir se recuperan las pestañas de la última vez.
- **Chrust Shield:** bloquea anuncios y rastreadores y, si quieres, rechaza los
  avisos de cookies. Se puede apagar en general o solo en un sitio.
- **Historial y marcadores**, con barra de marcadores y sugerencias en la barra
  de direcciones. Las sugerencias salen solo de tus datos.
- **Página de inicio** con buscador y los sitios que más visitas.
- **Descargas** con carpeta a elegir.
- **Contraseñas y autorrelleno**, gestionados por WebView2.
- **Borrado de datos** de navegación por periodo y por tipo.
- **Buscador a elegir:** Google, DuckDuckGo, Bing o Brave Search.
- **Tema claro y oscuro**, según Windows o fijado en ajustes.
- **Actualizaciones automáticas** de las copias instaladas.
- Zoom, buscar en la página, imprimir y permisos de cámara, micrófono y
  ubicación.

## Requisitos

- Windows 10 u 11 de 64 bits.
- [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/),
  incluido en las versiones actualizadas de Windows.

## Instalación

Descarga `Chrust-win-Setup.exe` de la
[última release](https://github.com/Jokeeer1312/chrust/releases/latest) y
ejecútalo. Se instala en `%LOCALAPPDATA%\Chrust` sin pedir permisos de
administrador y se actualiza solo: busca versiones nuevas al abrirse, las
descarga y ofrece reiniciar. El ejecutable no está firmado, así que Windows
puede avisar la primera vez.

## Compilar

Con [Rust](https://www.rust-lang.org/tools/install) en Windows:

```sh
git clone https://github.com/Jokeeer1312/chrust.git
cd chrust
cargo build --release
```

El resultado queda en `target/release/`, con `WebView2Loader.dll` copiada al lado.

Desde Linux se puede compilar para Windows con
[cargo-xwin](https://github.com/rust-cross/cargo-xwin) (necesita `llvm-rc` para
el icono):

```sh
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Las pruebas se ejecutan en Windows con `cargo test`.

## Publicar una versión

Sube el número en `Cargo.toml`, haz commit y sube una etiqueta igual:

```sh
git tag v0.6.0
git push origin main v0.6.0
```

GitHub Actions compila, prueba, empaqueta con
[Velopack](https://velopack.io/) y publica la release.

## Atajos de teclado

| Atajo | Acción |
|---|---|
| `Ctrl+T` / `Ctrl+W` | Abrir / cerrar pestaña |
| `Ctrl+Mayús+T` | Reabrir la pestaña cerrada |
| `Ctrl+Tab` / `Ctrl+Mayús+Tab` | Pestaña siguiente / anterior |
| `Ctrl+1` … `Ctrl+8`, `Ctrl+9` | Ir a esa pestaña / a la última |
| `Ctrl+L` | Barra de direcciones |
| `Ctrl+D` | Añadir o quitar marcador |
| `Ctrl+Mayús+B` | Mostrar u ocultar la barra de marcadores |
| `Ctrl+Mayús+O` | Marcadores |
| `Ctrl+H` | Historial |
| `Ctrl+J` | Descargas |
| `Ctrl+Mayús+Supr` | Borrar datos de navegación |
| `Ctrl` `+` / `-` / `0` | Zoom |
| `Ctrl+F` / `Ctrl+P` | Buscar en la página / imprimir |

## Privacidad

Los ajustes, el historial, los marcadores y el perfil de WebView2 se guardan en
`%LOCALAPPDATA%\ChrustBrowser`. Chrust no envía telemetría ni tiene servidores
propios. Las webs que visitas, el buscador elegido y WebView2 se rigen por sus
propias políticas.

## Estructura

```text
src/
  main.rs, app.rs, app_data.rs   aplicación y datos
  engine.rs, profile.rs          WebView2
  blocker.rs                     Chrust Shield
  tabs.rs, session.rs, data.rs   pestañas, sesión, historial y marcadores
  pages.rs                       página de inicio
  ui/                            interfaz
filters/chrust-shield.txt        lista de filtros (sintaxis de uBlock Origin)
assets/                          iconos
vendor/                          WebView2Loader.dll
```

## Licencia

[MIT](LICENSE). `vendor/WebView2Loader.dll` es de Microsoft y se distribuye con
sus propias condiciones, las del SDK de WebView2.
