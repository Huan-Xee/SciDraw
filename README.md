<p align="center"><img src="docs/icon.png" width="72" alt="SciDraw"></p>

<h1 align="center">SciDraw</h1>

<p align="center"><strong>Draw a scientific figure. Select what you want AI to change.</strong><br>
A lightweight, offline editor for Apple Silicon Macs, built with Rust and Tauri 2.</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="docs/i18n/zh-Hant.md">繁體中文</a> · <a href="docs/i18n/ja.md">日本語</a> · <a href="docs/i18n/ko.md">한국어</a> · <a href="docs/i18n/id.md">Bahasa Indonesia</a> · <a href="docs/i18n/vi.md">Tiếng Việt</a> · <a href="docs/i18n/hi.md">हिन्दी</a><br>
  <a href="docs/i18n/es.md">Español</a> · <a href="docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="docs/i18n/fr.md">Français</a> · <a href="docs/i18n/de.md">Deutsch</a> · <a href="docs/i18n/it.md">Italiano</a> · <a href="docs/i18n/ru.md">Русский</a> · <a href="docs/i18n/tr.md">Türkçe</a> · <a href="docs/i18n/ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg"><strong>Download for macOS · 17.31 MB</strong></a> ·
  <a href="https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0">Release notes</a> ·
  <a href="README.en.md">Quick start &amp; menu translations</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

SciDraw helps you turn a method, a table or a micrograph into an editable figure for a paper. Arrange the panels by hand, then ask an AI assistant through **MCP or the CLI** to revise a selected branch of your diagram. Compare the proposed change with your original, approve it and keep editing the same objects. One **⌘Z** undoes the whole change.

**Version 1.4.0** · 23.27 MB installed, including the CLI · 12,759 library entries · 9 MCP tools

**Requirements** · Apple Silicon, macOS 13 or later. The app interface is in **Simplified Chinese**. The language links above switch the documentation. Drawing, editing, saving and exporting work offline without an AI account.

![SciDraw shows an AI proposal beside the original diagram. A red outline marks the removed node and a green outline marks its replacement.](docs/verification/build17/review.png)

## Install and try a figure

1. Download the [DMG](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) and its [SHA-256 file](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) from the GitHub release. The app has an ad hoc signature and has not been notarized by Apple. macOS may block it from opening.
2. Open the disk image, drag **SciDraw.app** to **Applications** and eject the image. Copy either sample project to a writable folder if you want to save changes.
3. Open the [four-board project](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw). Try changing a value in the heatmap or moving the magnified inset on the micrograph. All sample measurements, images and calibrations are synthetic.

| To make a figure | Try this in SciDraw |
| --- | --- |
| Reconstruct a flowchart from a PDF | [Select a region](docs/verification/build17/recognition.png). Offline recognition reads Chinese and English labels, boxes and connections. Check arrow directions and text before creating an editable board. |
| Graph a table | Load the [Excel workbook](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) or [CSV](resources/examples/measurements.csv). Switch between [line](docs/verification/build17/line.png), [scatter](docs/verification/build17/scatter.png), [box](docs/verification/build17/box.png) and [heatmap](docs/verification/build17/heat.png) views. Edit the data copy in the figure. |
| Annotate a micrograph | Enter the instrument calibration for the original pixels. Add a [scale bar, magnified inset and arrows](docs/verification/build17/micrograph.png). Check the effective resolution of both the image and the inset at print size. |
| Prepare a paper | Combine boards with automatic panel labels, edit LaTeX, set the final width in millimetres and check type size, strokes and resolution. Export the active board as PDF, SVG or PNG. Save the `.scidraw` project to keep all boards editable. |

[Model diagram with an equation](docs/verification/v08/result.png) · [Editable project](docs/verification/v08/publication.scidraw) · [Vector PDF](docs/verification/v08/publication.pdf) · [Multi-panel project](docs/verification/v10/composition.scidraw)

## Give AI one edit to make

Suppose a reviewer asks for a shorter forecast interval. In the startup example, select the blue sampling strip, open the chain icon and [connect an MCP client](README.en.md#connect-an-assistant). Choose **预览后确认** to review proposals. Try this request in your assistant.

> Preview a change to the selected strip. Keep all 25 cells and highlight only the last 10. Leave the positions, captions and connectors alone.

The preview should show 15 light cells, 10 dark cells and a shorter bracket. You can accept, reject or continue manually. [See the expected result](docs/verification/handoff.png) or [open the edited project](resources/examples/handoff.scidraw).

For structural changes, select the affected nodes and connections and grant **局部重绘**. Each redraw requires approval. Green marks additions, blue marks edits, dashed red marks removals and dashed purple marks rerouted connections. Changing the selection requires fresh authorization. SciDraw rejects a proposal if the drawing has changed since it was prepared.

**Data sharing.** The bridge starts off. The app runs the MCP server locally over stdio. A connected client may send authorized content to its model provider, including the table stored in a chart. Review the saved columns before granting access. Saving, exporting, unlocking objects and installing plugins stay under your control in the desktop app. SciDraw includes no large language model.

[English walkthrough](README.en.md) · [MCP and CLI reference in Chinese](docs/bridge.md) · [Example redraw request](resources/examples/redraw.json)

## How SciDraw fits your workflow

- **Existing diagrams.** Import SVG or draw.io, then fine-tune alignment, routing and panel dimensions on the canvas. Some complex shapes and effects are simplified during exchange. Keep the native project for future edits. [Format support](crates/interop/README.md)
- **Repeated figures.** Turn a selection into a local template with its internal connections. For a paper-specific component pack, copy the prompt from the plugin manager, review the generated pack and import it locally.
- **Lightweight editing.** Rust handles the document, layout, typography and export. Rust compiled to WebAssembly calculates snapping and routing during a drag. The React and TypeScript interface runs in the system WebKit view. Press **⌥⌘0** to toggle the compact window.
- **Large diagrams.** On a [300-node drawing](docs/verification/build17/linked.scidraw) with 285 links, median memory across all app processes during repeated selections fell from 300.5 MB in 1.0 to 254.1 MB in 1.4. The small startup example used 141.7 MB idle, up from 139.4 MB. [Test methods and results](docs/acceptance.md) · [Raw measurements](docs/verification/build17/memory.json)

## Build from source

Use an Apple Silicon Mac with Xcode and the macOS SDK, stable Rust via rustup, Node.js 22.13 or newer and npm. The first build downloads dependencies.

~~~sh
git clone https://github.com/Huan-Xee/SciDraw.git
cd SciDraw
rustup target add wasm32-unknown-unknown
./Scripts/build.sh
open dist/SciDraw.app
~~~

Run `./Scripts/test.sh` in a macOS desktop session with Python 3, rustfmt and Clippy. The build uses a local ad hoc signature. Run `./Scripts/package-macos.sh` to make a disk image.

[Developer notes](apps/desktop/README.md) · [Architecture](docs/decisions.md) · [Project format](docs/storage.md) · [Export and preflight](docs/render.md) · [Compatibility](docs/migration.md) · [Original specification](科研绘图软件开发说明书.md)

## Assets and notices

The library includes native components, common shapes and vector outlines converted from the draw.io sidebar. A converted outline can lose interactive behaviour, gradients and internal text. See the individual notices for usage terms.

[Shape sources](resources/ShapeNotices.txt) · [MathJax](resources/mathjax/README.md) · [Geometry libraries](resources/GeometryNotices.txt) · [Geology example](resources/examples/geology/LICENSE.txt)
