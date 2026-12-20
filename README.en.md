# SciDraw 1.4 · English quick start

[Overview and other languages](README.md) · [简体中文](README.zh-CN.md) · [Download for Apple Silicon](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Release and checksum](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0)

SciDraw uses Simplified Chinese menus. This guide pairs those labels with the actions you need for a first figure. The DMG requires an Apple Silicon Mac with macOS 13 or later. The app has an ad hoc signature and has not been notarized by Apple. macOS may block it.

## Install the app

1. Download the [DMG](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) and [checksum file](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) to the same directory. In Terminal, run the command below in that directory. Check that it prints `OK`.
2. Open the DMG and drag **SciDraw.app** to **Applications**. Copy the samples to a writable folder. Eject the disk image.
3. Open SciDraw. You can use the editor and export figures offline without connecting an assistant.

~~~sh
shasum -a 256 -c SciDraw-1.4.0-macOS-arm64.dmg.sha256
~~~

## Try one edit

Select the blue sampling strip (**区间采样带**) in the startup example. In the inspector, leave **总格数** (total cells) at 25. Change **末端高亮数** (highlighted cells at the end) from 12 to 10 and press Return. The bracket shortens. You should see 15 light cells and 10 dark cells. Press **⌘Z** to undo.

[Edited project](resources/examples/handoff.scidraw) · [PDF](docs/verification/handoff.pdf) · [SVG](docs/verification/handoff.svg) · [PNG](docs/verification/handoff.png)

## Find a tool

| Chinese label | Action |
| --- | --- |
| 文件 → 打开 | Open a project with ⌘O. Use the tabs at the bottom to switch boards. |
| 文件 → 保存 | Save all boards in an editable `.scidraw` file with ⌘S. |
| 文件 → 保存独立副本 | Create a separate project with its own history. |
| 文件 → 历史版本 | Name a version, preview a board or restore a previous state. |
| 视图 → 紧凑窗口 | Toggle the compact window with ⌥⌘0. |
| 智能对齐 · 网格对齐 | Toggle smart snapping and grid snapping independently. Hold Option while dragging to suspend both. |
| 科研 → AI 论文识图 | Reconstruct a flowchart from a selected region of a PDF page or image. |
| 科研 → 数据图表 · CSV / Excel | Plot columns from a spreadsheet or pasted table. |
| 科研 → 实验照片与显微图 | Add a calibrated image, scale bar, magnified inset and arrows. |
| 科研 → 投稿前检查 | Check type size, strokes and image resolution at the intended print width. |
| 文件 → 导出 | Export the **active board** as PDF, SVG or PNG with ⇧⌘E. |

## Try the four-board example

Open the [practice project](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw) in version 1.4. The images, measurements and calibration are synthetic.

- **Heatmap.** Select the chart on the third board. Click **编辑数据与图表** to edit the table. Choose **折线图** (line), **散点图** (scatter), **箱线图** (box plot) or **热力图** (heatmap). For a numeric x-axis, try the **时间序列** sheet of the [sample workbook](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx). Excel formulas use cached values. Recalculate the workbook before importing.
- **Micrograph.** Select the photo on the fourth board and open **比例尺、放大与标注**. The sample uses 0.25 µm per original pixel, so a 50 µm bar spans 200 original pixels. Use your own instrument calibration for real images. [See the controls](docs/verification/build17/photo.png).
- **Flowchart.** The second board shows a recognition result. To try another, choose **AI 论文识图**, open a PDF or image, drag to select a region and click **本机识别**. Review text and arrow directions before **添加为新画板** (add as a new board). Simple boxes and straight connections work best. The optional **发送选区** button sends the crop to a configured local vision service. With no crop it sends the entire current page.

## Connect an assistant

1. Select the blue strip in the startup sample. Click the chain icon (**外部 Agent**), then **启用本机桥接** to enable the local bridge. Click **复制配置** and add the copied configuration to an MCP client.
2. Ask the assistant to call `scidraw_context`. In SciDraw select **预览后确认** (review before applying) and click **允许本次连接**. Have the client retry in the same session.
3. Try the prompt below. Inspect the preview, then choose **应用修改** (apply) or **拒绝** (reject). After applying, ⌘Z undoes the batch.

> Keep all 25 cells in the selected strip. Preview a change to the highlight parameter so only the last 10 cells are dark. Keep the existing layout.

## Control what the assistant can change

**只读** grants read access. **预览后确认** requires approval. **受限直改** allows a restricted set of direct changes. To add or remove parts of a nonempty drawing, select the relevant nodes and links and grant **局部重绘**. Every such redraw requires a separate approval. In the [comparison](docs/verification/build17/review.png), green marks additions, blue marks changes, red marks removals and purple marks rerouted links.

Changing the selection requires a fresh grant. **撤销授权** revokes an individual grant. **断开全部连接** disconnects all clients. An external assistant may forward authorized data to a provider. A chart read includes its saved table, including any extra columns kept with **保存未绘制的列**. Only share material you have permission to disclose.

For a reusable paper template, open **插件** and find **从论文制作模板**. Optionally enter figure numbers and click **复制给 AI**. The button copies a prompt. You decide whether to share the paper with a compatible assistant. Check its `.scidrawpack` before choosing **从文件安装**.

## Build on Apple Silicon

Follow the [source build instructions](README.md#build-from-source). To test the CLI with the bridge enabled, run the following from the repository root. For a DMG installation, set `SCIDRAW` to `/Applications/SciDraw.app/Contents/MacOS/scidraw` instead. The first `context` call requests pairing. Approve it, then repeat that command in the same terminal.

~~~sh
SCIDRAW="$PWD/dist/SciDraw.app/Contents/MacOS/scidraw"
"$SCIDRAW" doctor --json
"$SCIDRAW" context --json
~~~

## How it works

The Rust document engine checks the selection, locks and revision before applying changes. Rust compiled to WebAssembly handles snapping and routing. Tauri 2 uses the system WebKit view. The [selection tests](Tests/scene-wasm.test.cjs) compare each incremental update with a full redraw.

[Full Chinese guide](GUIDE.md) · [MCP and CLI](docs/bridge.md) · [Storage](docs/storage.md) · [Verification](docs/acceptance.md)
