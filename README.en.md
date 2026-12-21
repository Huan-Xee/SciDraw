# SciDraw · English quick start

[Overview and other languages](README.md) · [简体中文](README.zh-CN.md) · [Download for Apple Silicon](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [Release and checksum](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0)

SciDraw 1.6.0 (build 21) runs on Apple Silicon Macs with macOS 13 or later. The app uses an ad hoc signature and has not been notarized by Apple. macOS may block it from opening.

[Install the app](#install-the-app) · [Make your first edit](#try-one-edit) · [Connect an assistant](#connect-an-assistant)

## Drawing in SciDraw 1.6

Double-click a library shape to insert one copy. Click a shape once, then click the canvas to place it or drag to set its size. Hold Shift to switch the aspect lock, Option to suspend snapping or Esc to cancel. Change the default for an individual object in Properties. [Editing guide](docs/design-1.6.md)

## Settings

Press **⌘,**, click the gear at the bottom right, or choose **SciDraw → Settings…**. Changes are saved on this Mac. Press Return or leave a text field to save its value.

- **General** lets you choose the appearance, language, window size and startup drawing. The default is a sample. You can start with a blank drawing instead. Opening a file and recovering unsaved work still take priority.
- **Canvas & snapping** controls the size of new drawings, rulers, grid spacing and the two independent snapping switches. Hold Option while dragging to bypass snapping.
- **Shortcuts** lets you customize 30 actions. Select a binding and press a new combination. Backspace clears it and Esc cancels recording.
- **Export** selects PDF, SVG or PNG and a PNG resolution of 300 or 600 ppi for the desktop export dialog. You can change the options for each export.
- **AI & connections** stores local model names and ports. Copying an MCP configuration does not connect a client. Review permissions before enabling access.

Restoring defaults requires confirmation and keeps your language, drawings, favorites and current connections.

## Choose a language

Click the globe in the lower right or use **SciDraw → Language**. Select 简体中文, 繁體中文, English, Français, 日本語, Deutsch or Español. The first launch uses the system language if supported and English otherwise. Your choice is saved on this Mac. Choose **System** in Settings to follow macOS again. Finish a drag or close other dialogs first.

- The workspace, menus, component search and AI instructions change immediately. Existing artwork, data, equations and plugin content keep their original text.
- To change the captions on a sampling band, select the band and set **Label language** in its properties. This edit can be undone. Earlier builds may reject a project containing a band with translated captions. To share with build 17, save a separate copy with the bands set to Simplified Chinese, or export the figure.
- For offline text recognition, select the language printed in the image before starting. The recognition languages available depend on macOS. Always check the text and arrows before adding the figure.

## Install the app

1. Download the [DMG](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) and [checksum file](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) to the same directory. In Terminal, run the command below in that directory. Check that it prints `OK`.
2. Open the DMG and drag **SciDraw.app** to **Applications**. Eject the disk image. Download and unzip the [sample projects and tables](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) separately.
3. Open SciDraw. You can use the editor and export figures offline without connecting an assistant.

~~~sh
shasum -a 256 -c SciDraw-1.6.0-macOS-arm64.dmg.sha256
~~~

## Try one edit

Select the blue **Sampling band** in the startup example. In the inspector, leave **Total cells** at 25. Change **Highlighted at end** from 12 to 10 and press Return. The bracket shortens. You should see 15 light cells and 10 dark cells. Press **⌘Z** to undo.

[Edited project](resources/examples/handoff.scidraw) · [PDF](docs/verification/handoff.pdf) · [SVG](docs/verification/handoff.svg) · [PNG](docs/verification/handoff.png)

## Find a tool

| Menu or control | Action |
| --- | --- |
| File → Open | Open a project with ⌘O. Use the artboard selector at the bottom to switch boards. |
| File → Save | Save all boards in an editable `.scidraw` file with ⌘S. |
| File → Save independent copy | Create a separate project with its own history. |
| File → Version history | Name a version, preview a board or restore a previous state. |
| View → Compact Window | Toggle the compact window with ⌥⌘0. |
| Smart guides · Snap to grid | Toggle smart snapping and grid snapping independently. Hold Option while dragging to suspend both. |
| Research → AI figure recognition | Reconstruct a flowchart from a selected region of a PDF page or image. |
| Research → Charts · CSV / Excel | Plot columns from a spreadsheet or pasted table. |
| Research → Lab photos and micrographs | Add a calibrated image, scale bar, magnified inset and arrows. |
| Research → Pre-submission check | Check type size, strokes and image resolution at the intended print width. |
| File → Export | Export the **active board** as PDF, SVG or PNG with ⇧⌘E. |

## Try the four-board example

Open the [practice project](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw) in SciDraw 1.6. The images, measurements and calibration are synthetic.

- **Heatmap.** Select the chart on the third board. Click **Edit data and chart** to edit the table. Choose **Line**, **Scatter**, **Box plot** or **Heatmap**. For a numeric x-axis, try the **时间序列** (time series) sheet of the [sample workbook](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx). Excel formulas use cached values. Recalculate the workbook before importing.
- **Micrograph.** Select the photo on the fourth board and open **Scale bar, insets and annotations**. The sample uses 0.25 µm per original pixel, so a 50 µm bar spans 200 original pixels. Use your own instrument calibration for real images. [See the controls](docs/verification/build17/photo.png).
- **Flowchart.** The second board shows a recognition result. To try another, choose **AI figure recognition**, open a PDF or image, drag to select a region and click **Recognize locally**. Review text and arrow directions before **Add as new artboard**. Simple boxes and straight connections work best. The optional **Send selection** button sends the crop to a configured local vision service. With no crop it sends the entire current page.

## Connect an assistant

1. Select the blue strip in the startup sample. Click the chain icon (**External agent**), then **Enable local bridge** to enable the local bridge. Click **Copy configuration** and add the copied configuration to an MCP client.
2. Ask the assistant to call `scidraw_context`. In SciDraw select **Confirm after preview** and click **Allow this connection**. Have the client retry in the same session.
3. Try the prompt below. Inspect the preview, then choose **Apply changes** or **Deny**. After applying, ⌘Z undoes the batch.

> Keep all 25 cells in the selected strip. Preview a change to the highlight parameter so only the last 10 cells are dark. Keep the existing layout.

## Control what the assistant can change

**Read only** grants read access. **Confirm after preview** requires approval. **Limited direct editing** allows a restricted set of direct changes. To add or remove parts of a nonempty drawing, select the relevant nodes and links and grant **Partial redraw**. Every such redraw requires a separate approval. In the [comparison](docs/verification/build17/review.png), green marks additions, blue marks changes, red marks removals and purple marks rerouted links.

Changing the selection requires a fresh grant. **Revoke access** revokes an individual grant. **Disconnect all agents** disconnects all clients. An external assistant may forward authorized data to a provider. A chart read includes its saved table, including any extra columns kept with **Keep unused columns**. Only share material you have permission to disclose.

## Assistant permissions

All four permissions below start off. Open SciDraw 1.6 and choose **External agent → Enable local bridge → Copy configuration**. Update your MCP client and restart the connection. The command must point to the CLI inside this copy of SciDraw. The copied configuration includes `--lang` and the current language code. A terminal can run `scidraw help --lang en --json` to list all 13 tools.

| Allow in the pairing dialog | What your assistant can do |
|---|---|
| Read previews | Use `scidraw_preview` for a PNG or SVG of authorized objects or a pending proposal. Requests that include experimental photos are refused. |
| Create projects | Use `scidraw_create` to start a blank draft or use an installed template. Save existing changes first. |
| Save project | Use `scidraw_save` to save every artboard. This can update an existing bound project. |
| Export the active artboard | Use `scidraw_export` to write PDF, SVG or PNG, including objects and photos outside the selection. |

All four permissions start off. Select **Limited direct editing** to make the last three available. For a new file, choose a folder in SciDraw. The client supplies the handle from `scidraw_context` and a single file name. First saves and exports refuse existing names. After a project is bound, omit the handle and name when saving. Only the active connection can use a grant.

Each request needs the latest `documentId`, `revision` and `selectionVersion`. Use a fresh `requestId` for each write and reuse it only for an identical retry. Read the context again after creating a draft. [Command examples and error handling](docs/bridge.md)

For a reusable paper template, open **Plugins** and find **Create templates from a paper**. Optionally enter figure numbers and click **Copy for AI**. The button copies a prompt. You decide whether to share the paper with a compatible assistant. Check its `.scidrawpack` before choosing **Install from file**.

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
