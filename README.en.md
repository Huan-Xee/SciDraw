# SciDraw

[简体中文](README.md) · [User guide in Chinese](GUIDE.md) · [CLI and MCP examples](docs/bridge.md)

SciDraw is a desktop editor for scientific figures. You can draw a model architecture, typeset equations and assemble panels for a paper offline. If you use an AI assistant, you can let it propose edits to the figure you already have open. You review the changes on the canvas and keep editing the same objects.

![SciDraw editing a two-branch model diagram with a LaTeX equation selected](docs/verification/v08/result.png)

## Try one edit

The desktop interface is in Simplified Chinese. Select the blue sampling strip (区间采样带) in the sample figure. Its last 12 cells are highlighted. Click the chain icon to enable the local bridge and copy the MCP configuration into your client. Ask your assistant to make one change.

> Preview a change to the selected strip. Highlight the last 10 of its 25 cells. Leave the rest of the figure alone.

Approve **preview** (预览) access for the requesting client in SciDraw. Have the assistant retry `scidraw_context` in the same session and propose the change to the strip’s `highlight` parameter. Check that you see 15 light cells, 10 dark cells and a shorter bracket. Accept the preview or reject it. After accepting, press **⌘Z** to undo the whole edit.

[Editable example](resources/examples/handoff.scidraw) · [PDF](docs/verification/handoff.pdf) · [SVG](docs/verification/handoff.svg) · [PNG](docs/verification/handoff.png)

## Control what the assistant can change

The bridge starts disabled. You can grant read-only, preview or restricted direct editing access. Changing the selection requires fresh authorization. If you edit the figure while a proposal is pending, SciDraw rejects the stale revision. Saving, exporting, installing plugins and unlocking objects stay in the desktop app.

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

The [verified 1.0.0 build 13](docs/acceptance.md) measured **21.89 MB** across the files in the app bundle, including the CLI. To run the test suite, use `./Scripts/test.sh` in a macOS desktop session with Python 3, rustfmt and Clippy installed.
