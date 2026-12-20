# SciDraw

[简体中文](README.md) · [User guide in Chinese](GUIDE.md) · [CLI and MCP examples](docs/bridge.md)

SciDraw is a desktop editor for scientific figures. You can draw a model architecture, typeset equations and assemble panels for a paper offline. If you use an AI assistant, you can let it propose edits to the figure you already have open. You review the changes on the canvas and keep editing the same objects.

![A scoped redraw awaiting approval, with added, changed and removed items marked on the canvas](docs/verification/build17/review.png)

## Try the four-board example

[Open the editable project](resources/examples/science.scidraw) in SciDraw 1.4. It includes a synthetic micrograph, a heatmap, a reconstructed flowchart and a sampling diagram. All measurements and calibrations are for practice.

- **Start from a figure.** Under 科研, choose AI 论文识图. Crop a PDF page or image and run offline recognition. Check the Chinese or English labels and arrow directions before committing a [new board](docs/verification/build17/recognition.png). Simple boxes and straight connections work best. You can explicitly send the crop to a compatible local vision model. With no crop this sends the whole page.
- **Plot a table.** Open 数据图表 and load the [Excel workbook](resources/examples/measurements.xlsx) or [CSV](resources/examples/measurements.csv). Switch between [line](docs/verification/build17/line.png), [scatter](docs/verification/build17/scatter.png), [box](docs/verification/build17/box.png) and [heatmap](docs/verification/build17/heat.png) views. Check missing values and cached formula results. A new chart stores the plotted columns by default. Any columns you keep in the document are included in authorized reads of that chart.
- **Annotate a photo.** In 实验照片与显微图, enter the physical length of one original pixel from your instrument. Add a [scale bar, magnified inset and arrows](docs/verification/build17/photo.png). Check the image resolution at the target print size. Keep the original measurement file for analysis.
- **Review a redraw.** Select the relevant objects and links. Grant 局部重绘 to allow structural edits. Check new objects in green, changes in blue, deletions in dashed red and rerouted links in dashed purple. Each redraw requires approval. Press ⌘Z to undo the batch.

[Two-branch model with editable equation](docs/verification/v08/result.png) · [Model project](docs/verification/v08/publication.scidraw)

## Try one edit

The desktop interface is in Simplified Chinese. Select the blue sampling strip (区间采样带) in the sample figure. Its last 12 cells are highlighted. Click the chain icon to enable the local bridge and copy the MCP configuration into your client. Ask your assistant to make one change.

> Preview a change to the selected strip. Highlight the last 10 of its 25 cells. Leave the rest of the figure alone.

Approve **preview** (预览) access for the requesting client in SciDraw. Have the assistant retry `scidraw_context` in the same session and propose the change to the strip’s `highlight` parameter. Check that you see 15 light cells, 10 dark cells and a shorter bracket. Accept the preview or reject it. After accepting, press **⌘Z** to undo the whole edit.

[Editable example](resources/examples/handoff.scidraw) · [PDF](docs/verification/handoff.pdf) · [SVG](docs/verification/handoff.svg) · [PNG](docs/verification/handoff.png)

## Control what the assistant can change

The bridge starts disabled. You can grant read-only, preview, restricted direct editing or reviewed redraw access. Changing the selection requires fresh authorization. If you edit the figure while a proposal is pending, SciDraw rejects the stale revision. Saving, exporting, installing plugins and unlocking objects stay in the desktop app.

The bundled CLI also runs an MCP server over stdio. Its [nine tools](docs/bridge.md#mcp-stdio) cover context, component search, reading objects, tracking changes, proposing edits, checking results, preflight, undo and cancellation. The bridge runs locally. An external client may send the content it reads to its model provider.

## Build on Apple Silicon

Install Xcode with the macOS SDK, stable Rust via rustup, Node.js 22.13 or newer and npm. Run these commands from the repository root. The first build downloads dependencies.

```sh
rustup target add wasm32-unknown-unknown
./Scripts/build.sh
open dist/SciDraw.app
```

With the bridge enabled, check connectivity from the same directory. The first `context` call requests pairing. Approve it in SciDraw and repeat that command in the same terminal.

```sh
SCIDRAW="$PWD/dist/SciDraw.app/Contents/MacOS/scidraw"
"$SCIDRAW" doctor --json
"$SCIDRAW" context --json
```

## How it works

Rust handles the document, layout, text and export. Rust compiled to WebAssembly handles snapping and routing during a drag. Tauri 2 hosts the React interface in [macOS’s WKWebView](https://v2.tauri.app/reference/webview-versions/).

The editor uses strict TypeScript throughout. Selecting a different object keeps the underlying SVG shapes mounted. [The regression tests](Tests/scene-wasm.test.cjs) compare each update with a full redraw. The [migration notes](docs/migration.md) cover older projects and plug-in snapshots.

The [verified 1.4.0 build 17](docs/acceptance.md) measured **23.27 MB** across the files in the app bundle, including the CLI. Press ⌥⌘0 for a compact window. The editor reuses connector routes when you select or zoom and records incremental changes between recovery checkpoints. The build uses a local ad hoc signature and has not been notarized. To run the test suite, use `./Scripts/test.sh` in a macOS desktop session with Python 3, rustfmt and Clippy installed.
