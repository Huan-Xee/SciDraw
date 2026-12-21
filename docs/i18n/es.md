# SciDraw · Editor de figuras científicas

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="zh-Hant.md">繁體中文</a> · <a href="fr.md">Français</a> · <a href="ja.md">日本語</a> · <a href="de.md">Deutsch</a> · <strong>Español</strong>
</p>

[**Descargar para macOS (DMG, 17,25 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [Notas de la versión](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [Ejemplos y datos (ZIP)](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) · [Ejemplo con cuatro mesas de trabajo](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)

SciDraw es un editor de 24,71 MB desarrollado en **Rust y Tauri 2**. Puedes dibujar un protocolo experimental, añadir ecuaciones en LaTeX y combinar varios paneles para una publicación. La edición y la exportación funcionan sin conexión y sin cuenta de IA.

**Instalación.** Necesitas un Mac con chip de Apple y macOS 13 o posterior. Abre el DMG, arrastra `SciDraw.app` a Aplicaciones y expulsa la imagen de disco. Esta versión tiene una firma ad hoc y carece de notarización de Apple. macOS puede impedir que se abra.

En la **versión 1.6.0 (compilación 21)**, pulsa el globo de la esquina inferior derecha o abre **SciDraw → Idioma**. Puedes elegir chino simplificado, chino tradicional, inglés, francés, japonés, alemán o español. SciDraw recuerda tu elección y conserva el texto del dibujo. El idioma de las etiquetas de las bandas de muestreo y el del reconocimiento de texto se eligen por separado.

Pulsa **⌘,** o haz clic en el engranaje de la esquina inferior derecha para abrir **SciDraw → Ajustes…**. Elige la apariencia y el dibujo que se abre al iniciar la aplicación. También puedes configurar la cuadrícula, el ajuste, la exportación y los modelos de IA locales. SciDraw guarda los cambios en este Mac.

**Herramientas de IA** · La versión 1.6 ofrece 13 herramientas MCP. Vuelve a copiar la configuración desde esta versión. Consultar vistas previas, crear proyectos, guardarlos y exportar la mesa de trabajo activa son permisos independientes, desactivados de forma predeterminada. Se guardan todas las mesas de trabajo. La exportación incluye las figuras y fotos sin seleccionar.

![SciDraw en español con una banda de 25 celdas seleccionada y sus ajustes a la derecha.](../verification/build20/es.png)

## Novedades de la versión 1.6

Haz doble clic en una figura para insertarla con el tamaño predeterminado. Si haces un solo clic, puedes colocarla con otro clic en el lienzo o arrastrar para definir el tamaño. Los círculos, cuadrados, fotos y la mayoría de los iconos conservan sus proporciones. Los rectángulos y las elipses se ajustan libremente. Mantén pulsada la tecla Mayús para cambiar de modo temporalmente.

Usa la barra flotante o el menú contextual para girar, inclinar o voltear una figura, editar sus vértices y aplicar degradados y sombras. En Ajustes puedes personalizar 30 atajos. Los proyectos con nuevas transformaciones, un bloqueo de proporciones configurado manualmente o efectos requieren SciDraw 1.6 o posterior. [Guía ilustrada](../design-1.6.md)

## Pedir a la IA un cambio concreto

Selecciona la banda azul del ejemplo inicial y pulsa el icono de la cadena. En **Agente externo**, activa **Activar puente local**. Usa **Copiar configuración** para copiar la configuración a tu asistente compatible con MCP. Al autorizar la conexión, elige **Confirmar tras la vista previa** para revisar las propuestas. También puedes usar la línea de comandos (CLI).

> Conserva las 25 celdas de la banda seleccionada y resalta solo las 10 últimas. Muéstrame una vista previa sin mover los títulos ni las flechas.

Para añadir o quitar nodos, concede el permiso **Redibujo parcial**. [Compara ambas versiones](../verification/build17/review.png) antes de aprobar cada cambio. Con ⌘Z deshaces todo el lote. La conexión externa está desactivada de forma predeterminada. El asistente puede enviar a su proveedor los datos que le permitas leer, incluidas las tablas guardadas.

## Herramientas del menú Ciencia

- **Reconocimiento de figuras con IA** permite [seleccionar una zona de un PDF o una imagen](../verification/build17/recognition.png). Elige el idioma del texto. El reconocimiento local detecta etiquetas, recuadros y conexiones. Revisa las etiquetas y el sentido de las flechas.
- **Gráficos** convierte una tabla [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.6.0/resources/examples/measurements.csv) o [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx) en un gráfico de líneas, de dispersión, de cajas y bigotes o en un mapa de calor.
- **Fotos de laboratorio y micrografías** permite introducir la calibración original para añadir [una barra de escala, un detalle ampliado y flechas](../verification/build17/photo.png).

Guarda todas las mesas de trabajo en un proyecto editable `.scidraw` con ⌘S. Usa ⇧⌘E para exportar la mesa activa a PDF, SVG o PNG. Las imágenes y mediciones de ejemplo son simuladas.
