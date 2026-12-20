# SciDraw 1.4 · Editor de figuras científicas

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <strong>Español</strong> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Descargar para macOS (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Notas de la versión](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Ejemplo con cuatro mesas de trabajo](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw es un editor de 23,27 MB desarrollado en **Rust y Tauri 2**. Puedes dibujar un protocolo experimental, añadir ecuaciones en LaTeX y combinar varios paneles para una publicación. La edición y la exportación funcionan sin conexión y sin cuenta de IA.

**Instalación.** Necesitas un Mac con chip de Apple y macOS 13 o posterior. La interfaz está en chino simplificado. Abre el DMG, arrastra `SciDraw.app` a Aplicaciones y expulsa la imagen de disco. Esta versión tiene una firma ad hoc y carece de notarización de Apple. macOS puede impedir que se abra.

## Pedir a la IA un cambio concreto

Selecciona la banda azul del ejemplo inicial y pulsa el icono de la cadena. En **外部 Agent**, activa **启用本机桥接**. Usa **复制配置** para copiar la configuración a tu asistente compatible con MCP. Al autorizar la conexión, elige **预览后确认** para revisar las propuestas. También puedes usar la línea de comandos (CLI).

> Conserva las 25 celdas de la banda seleccionada y resalta solo las 10 últimas. Muéstrame una vista previa sin mover los títulos ni las flechas.

Para añadir o quitar nodos, concede el permiso **局部重绘**. [Compara ambas versiones](../verification/build17/review.png) antes de aprobar cada cambio. Con ⌘Z deshaces todo el lote. La conexión externa está desactivada de forma predeterminada. El asistente puede enviar a su proveedor los datos que le permitas leer, incluidas las tablas guardadas.

## Herramientas del menú 科研

- **AI 论文识图** permite [seleccionar una zona de un PDF o una imagen](../verification/build17/recognition.png). El reconocimiento local detecta texto en chino e inglés, recuadros y conexiones. Revisa las etiquetas y el sentido de las flechas.
- **数据图表** convierte una tabla [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) o [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) en un gráfico de líneas, de dispersión, de cajas y bigotes o en un mapa de calor.
- **实验照片与显微图** permite introducir la calibración original para añadir [una barra de escala, un detalle ampliado y flechas](../verification/build17/photo.png).

Guarda todas las mesas de trabajo en un proyecto editable `.scidraw` con ⌘S. Usa ⇧⌘E para exportar la mesa activa a PDF, SVG o PNG. Las imágenes y mediciones de ejemplo son simuladas.
