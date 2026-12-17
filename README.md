# Atajo

Atajo es una alternativa visual y moderna a AutoHotkey para Windows, con un motor propio escrito en Rust y una interfaz hecha con Tauri 2, React y TypeScript. Todo funciona de forma local y sin internet: no usa AutoHotkey ni servicios externos.

## Características

- **Atajos globales de teclado**
  - Tecla sola o combinación de teclas.
  - Teclas especiales (funciones, navegación, multimedia, etc.).
  - Grabador de atajos que bloquea las teclas mientras escucha.
  - Selector de teclas estilo PowerToys, con búsqueda y chips de modificadores.
- **Automatizaciones visuales**
  - Disparadores por atajo global, expansión de texto o ejecución manual.
  - Acciones para escribir texto, enviar teclas, pegar texto, ejecutar programas, abrir URLs, esperar y transformar texto.
  - Transformar el texto seleccionado a MAYÚSCULAS o minúsculas, conservando el portapapeles.
  - Pausar o reanudar todo desde el panel o el icono de la bandeja.
- **Corrector ortográfico offline**
  - Usa el corrector nativo de Windows.
  - Modo **automático**: corrige palabras dudosas con la sugerencia más probable según frecuencia, contexto y ortografía.
  - Modo **revisar sugerencias**: muestra las palabras dudosas y deja elegir qué aplicar o cancelar.
  - Modo **predecir palabras**: completa la última palabra que estás escribiendo (`plasti` → `plástico`, `almoha` → `almohada`, `grana` → `granada`). Si hay varias opciones viables, abre un modal para elegir (`plas` → `plástico` o `plasma`).
  - Conserva mayúsculas, acentos, puntuación y espacios; guarda y restaura todos los formatos del portapapeles.
- **Scripts Rhai propios**
  - Pestaña **Scripts** para crear, editar, importar y exportar archivos `.rhai`.
  - Límites de seguridad: 100 000 operaciones y 30 segundos de ejecución máxima.

## Requisitos

- Windows 10 u 11.
- Microsoft Edge WebView2 (Windows 11 lo incluye; el instalador puede descargarlo si falta).
- No necesitás tener AutoHotkey instalado.

## Descarga e instalación

Las descargas están disponibles en la página de [Releases](https://github.com/FloresAnders/atajo/releases/latest). La versión actual es [Atajo 0.1.0](https://github.com/FloresAnders/atajo/releases/tag/v0.1.0).

### Instalador NSIS

1. Descargá `Atajo_0.1.0_x64-setup.exe` desde la Release.
2. Ejecutalo y seguí los pasos del instalador.
3. Se instala para el usuario actual y crea los accesos de Atajo.

### Versión portable

1. Descargá `Atajo_0.1.0_portable.exe` desde la Release.
2. Ejecutalo directamente desde la carpeta donde lo guardes.

El ejecutable no está firmado con un certificado de código, así que Windows SmartScreen puede mostrar un aviso la primera vez. La configuración se guarda localmente en `%APPDATA%\com.atajo.desktop\config.json`.

## Compilar desde el código

Requisitos de desarrollo: Rust, Node.js y las herramientas de compilación de Tauri para Windows.

```bash
npm install
npm run tauri build -- --bundles nsis
```

Comandos útiles:

```bash
npm run lint
npm run build
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Estructura del proyecto

- `src/`: interfaz React y TypeScript.
- `src-tauri/`: aplicación Tauri y comandos para el escritorio.
- `crates/atajo-core/`: modelo, validación, claves y transformaciones.
- `crates/atajo-platform/`: motor de ejecución, Rhai, corrector y predicción.
- `crates/atajo-platform-windows/`: integración con Windows (hooks, portapapeles, corrector nativo).
- `crates/atajo-platform/data/`: datos lingüísticos embebidos y comprimidos.

## Datos lingüísticos y atribución

Los modos de corrección y predicción usan listas de frecuencia y bigramas del español empaquetadas dentro del binario:

- Frecuencias de palabras: **FrequencyWords / OpenSubtitles 2018**, licencia CC BY-SA 4.0.
- Bigramas: **wmkeyboard-data**, licencia CC BY-SA 4.0.

Estos datos se usan para desempatar y predecir palabras sin conexión a internet.
