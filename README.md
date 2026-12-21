<p align="center"><img src="docs/icon.png" width="72" alt="SciDraw"></p>

<h1 align="center">SciDraw</h1>

<p align="center"><strong>Draw a scientific figure. Select what you want AI to change.</strong><br>
An offline editor for Apple Silicon Macs and Windows x64, built with Rust and Tauri 2.</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="docs/i18n/zh-Hant.md">繁體中文</a> · <a href="docs/i18n/fr.md">Français</a> · <a href="docs/i18n/ja.md">日本語</a> · <a href="docs/i18n/de.md">Deutsch</a> · <a href="docs/i18n/es.md">Español</a>
</p>

<p align="center">
  <a href="https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg"><strong>Download for macOS · 17.25 MB</strong></a> ·
  <a href="https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0">Release notes</a> ·
  <a href="README.en.md">Quick start</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

SciDraw helps you turn a method, a table or a micrograph into an editable figure for a paper. Arrange the panels by hand, then ask an AI assistant through **MCP or the CLI** to revise a selected branch of your diagram. Compare the proposed change with your original, approve it and keep editing the same objects. Press **⌘Z** on Mac or **Ctrl+Z** on Windows to undo the whole change.

**SciDraw 1.6.0 for Mac** · 24.71 MB including the CLI · 12,759 library entries · 13 MCP tools · Apple Silicon, macOS 13 or later

**Windows 11 x64** · [Build the unsigned test package from main](#build-from-source). The v1.6.0 release includes the Mac app and examples.

**1.7 development builds** · [Sketch the structure in your existing AI chat](docs/bridge.md#sketch-in-the-current-chat) and [check for desktop updates](docs/updates.md#check-for-updates). Install the first version with update reminders manually.

![SciDraw in English with a 25-cell sampling band selected and the component settings open.](docs/verification/build20/en.png)

## What’s new in 1.6

**Draw at the size you need.** Double-click a library shape to insert one copy at its default size. Click once, then click the artboard to place it or drag to set its size. Circles, squares, photos and most icons keep their proportions. Rectangles, ellipses and flowchart boxes stretch freely. Hold **Shift** to switch temporarily, or change **Lock aspect ratio** in Properties.

**Edit a shape in place.** Use the floating toolbar or right-click to rotate, skew, flip or edit points. Apply gradients, shadows, opacity and rounded corners. Press **I** to sample a color or **F4** to repeat an edit. Customize 30 actions in **Settings → Shortcuts**.

Keep a copy of your original project for older versions. New transforms, explicit aspect locks and appearance effects require SciDraw 1.6 or later. [Drawing and editing guide](docs/design-1.6.md) · [Release checks](docs/verification/build21/regression.md)

## Set up SciDraw

- **Control what AI can do.** [Four optional permissions](README.en.md#assistant-permissions) let an assistant read a preview, create a project, save your work or export the active artboard. Each starts off. If you use MCP, copy the configuration from this version and reconnect.
- **Set up your workspace.** Press **⌘,** or click the gear to open [Settings](README.en.md#settings). Choose a theme, start with a blank drawing, adjust snapping, set your preferred size and export format, and configure local models.
- **Work in seven languages.** Use **SciDraw → Language** or the globe in the lower right. The app follows macOS when supported and falls back to English. [Sampling band labels and text recognition](README.en.md#choose-a-language) have their own language controls. Changing the interface preserves the text in your figures.

## Install and try a figure

1. Download the [DMG](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) and its [SHA-256 file](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) from the GitHub release. The app has an ad hoc signature and has not been notarized by Apple. macOS may block it from opening.
2. Open the disk image, drag **SciDraw.app** to **Applications** and eject the image. Download the [examples ZIP](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) separately for two editable projects, a CSV file and an Excel workbook.
3. Open the [four-board project](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw). Try changing a value in the heatmap or moving the magnified inset on the micrograph. All sample measurements, images and calibrations are synthetic.

| To make a figure | Try this in SciDraw |
| --- | --- |
| Reconstruct a flowchart from a PDF | [Select a region](docs/verification/build17/recognition.png). Choose the language printed in the figure. Offline recognition detects labels, boxes and connections. Check arrow directions and text before creating an editable board. |
| Graph a table | Load the [Excel workbook](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx) or [CSV](resources/examples/measurements.csv). Switch between [line](docs/verification/build17/line.png), [scatter](docs/verification/build17/scatter.png), [box](docs/verification/build17/box.png) and [heatmap](docs/verification/build17/heat.png) views. Edit the data copy in the figure. |
| Annotate a micrograph | Enter the instrument calibration for the original pixels. Add a [scale bar, magnified inset and arrows](docs/verification/build17/micrograph.png). Check the effective resolution of both the image and the inset at print size. |
| Prepare a paper | Combine boards with automatic panel labels, edit LaTeX, set the final width in millimetres and check type size, strokes and resolution. Export the active board as PDF, SVG or PNG. Save the `.scidraw` project to keep all boards editable. |

[Model diagram with an equation](docs/verification/v08/result.png) · [Editable project](docs/verification/v08/publication.scidraw) · [Vector PDF](docs/verification/v08/publication.pdf) · [Multi-panel project](docs/verification/v10/composition.scidraw)

## Give AI one edit to make

Suppose a reviewer asks for a shorter forecast interval. In the startup example, select the blue sampling strip, open the chain icon and [connect an MCP client](README.en.md#connect-an-assistant). Choose **Confirm after preview** to review proposals. Try this request in your assistant.

> Preview a change to the selected strip. Keep all 25 cells and highlight only the last 10. Leave the positions, captions and connectors alone.

The preview should show 15 light cells, 10 dark cells and a shorter bracket. You can accept, reject or continue manually. [See the expected result](docs/verification/handoff.png) or [open the edited project](resources/examples/handoff.scidraw).

For structural changes, select the affected nodes and connections and grant **Partial redraw**. Each redraw requires approval. [Compare a proposal with the original](docs/verification/build17/review.png). Green marks additions, blue marks edits, dashed red marks removals and dashed purple marks rerouted connections. Changing the selection requires fresh authorization. SciDraw rejects a proposal if the drawing has changed since it was prepared.

**Data sharing.** The bridge is disabled by default. The app runs the MCP server locally over stdio. A connected client may send authorized content to its model provider, including the table stored in a chart. Review the saved columns before granting access. An optional save grant covers the entire project. An export grant covers the active artboard, including unselected photos. The app requires you to choose a destination for new files and prevents overwriting existing exports. Only you can unlock objects and install plugins in the desktop app. SciDraw includes no large language model.

[English walkthrough](README.en.md) · [MCP and CLI reference in Chinese](docs/bridge.md) · [Example redraw request](resources/examples/redraw.json)

## How SciDraw fits your workflow

- **Existing diagrams.** Import SVG or draw.io, then fine-tune alignment, routing and panel dimensions on the canvas. Some complex shapes and effects are simplified during exchange. Keep the native project for future edits. [Format support](crates/interop/README.md)
- **Repeated figures.** Turn a selection into a local template with its internal connections. For a paper-specific component pack, copy the prompt from the plugin manager, review the generated pack and import it locally.
- **Lightweight editing.** Rust handles the document, layout, typography and export. Rust compiled to WebAssembly calculates snapping and routing during a drag. The React and TypeScript interface runs in the system WebKit view. Press **⌥⌘0** to toggle the compact window.
- **Earlier performance measurements.** On a [300-node drawing](docs/verification/build17/linked.scidraw) with 285 links, median memory across all app processes during repeated selections fell from 300.5 MB in 1.0 to 254.1 MB in 1.4. The small startup example used 141.7 MB idle, up from 139.4 MB. [Test methods and results](docs/acceptance.md) · [Raw measurements](docs/verification/build17/memory.json)

## Build from source

[Project handoff](PROJECT_CONTEXT.md) · [Platform feature matrix](FEATURE_MATRIX.md) · [Roadmap](ROADMAP.md) · [macOS and Windows checks](https://github.com/Huan-Xee/SciDraw/actions/workflows/desktop.yml)

Both platforms use `main`. For a quick local preview and focused tests, see the [desktop development guide](apps/desktop/README.md). From v1.7 onward, new features target Simplified Chinese and English. Existing projects retain their original text.

**Windows 11 x64** · Follow the [Windows setup and test plan](WINDOWS_PORTING.md). From PowerShell 7, run `./Scripts/build-windows.ps1 -Package` to create a local test ZIP. Run `./Scripts/test-windows.ps1 -NoGui` for the same checks as CI.

**macOS** · Use an Apple Silicon Mac with Xcode and the macOS SDK, stable Rust via rustup, Node.js 22.13 or newer and npm. The first build downloads dependencies.

~~~sh
git clone https://github.com/Huan-Xee/SciDraw.git
cd SciDraw
rustup target add wasm32-unknown-unknown
./Scripts/build.sh
open dist/SciDraw.app
~~~

Run `./Scripts/test.sh --no-gui` for the automated checks or `./Scripts/test.sh` in a macOS desktop session with Python 3, rustfmt and Clippy. The build uses a local ad hoc signature. Run `./Scripts/package-macos.sh` to make a disk image and a separate examples ZIP. Packaging requires Python 3, pip and `rsvg-convert` from librsvg.

[Developer notes](apps/desktop/README.md) · [Architecture](docs/decisions.md) · [Project format](docs/storage.md) · [Export and preflight](docs/render.md) · [Compatibility](docs/migration.md) · [Original specification](科研绘图软件开发说明书.md)

## Assets and notices

The library includes native components, common shapes and vector outlines converted from the draw.io sidebar. A converted outline can lose interactive behaviour, gradients and internal text. See the individual notices for usage terms.

[Shape sources](resources/ShapeNotices.txt) · [MathJax](resources/mathjax/README.md) · [Geometry libraries](resources/GeometryNotices.txt) · [Geology example](resources/examples/geology/LICENSE.txt)
