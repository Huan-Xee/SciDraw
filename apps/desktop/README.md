# SciDraw 桌面工作台

从本目录执行以下命令。开发环境需要 Node.js、npm、Rust 和 macOS 命令行工具。保留仓库中的 `Web/` 和 `resources/` 目录。

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm test
npm run tauri -- dev
```

`npm test` 执行严格类型检查、生产构建和无窗口测试。测试验证生产包只携带允许的脚本和 Rust 画布模块，分别模拟 Tauri 和 Swift WebKit 的通信，验证握手顺序、文件菜单、对齐开关、插件提示词、导出对话框和失败后的命令顺序。原生窗口的拖动、标尺、网格、组件库和插件验收脚本在 [Tests/tauri-ui.js](../../Tests/tauri-ui.js)，多画板、参考线与排版验收见 [Tests/tauri-workspace.js](../../Tests/tauri-workspace.js)，只应在隔离的调试环境中执行。

`npm run dev` 只启动 127.0.0.1 上的 Vite 服务，端口为 1420。完整工作台依赖 Tauri 注入的 IPC。运行 `npm run build` 会生成 `dist/`，原生构建由 `src-tauri/tauri.conf.json` 使用该目录。应用打包、CLI 和桥接安装请参阅[项目说明](../../README.md)。

从项目根目录执行 `./Scripts/test.sh` 会依次启动五轮隔离实窗测试。最后一轮调试命令 `target/debug/scidraw-desktop --qa-production` 调用 [Tests/tauri-production.js](../../Tests/tauri-production.js)，覆盖格式刷、布尔运算、多图组合、历史版本和恢复，再验证保存重开及导出。

## 代码分工

- [Workbench.tsx](src/Workbench.tsx) 定义工具栏、面板、画布容器、标尺、网格设置、文件菜单和状态栏。组件保留画布节点，切换工具和更新面板时不会销毁正在处理手势的 SVG。
- [store.ts](src/store.ts) 用 Zustand 保存工具和面板、缩放比例、选区计数、修订和授权状态等显示信息。文档修改由 Rust 确认，前端通过快照刷新。
- [desktop.ts](src/desktop.ts) 在加载画布前安装 `window.scidrawUI`、`window.post` 和 `window.receive`，注册 `scidraw:event` 监听后再发出 `ready`。所有写入都通过 `dispatch` 串行转交，保证拖动、编辑和释放占用按顺序执行。
- [editor.ts](src/editor.ts) 在挂载前载入本机 WebAssembly。[runtime.mjs](editor/runtime.mjs) 仅传递 UTF-8 JSON 数据和处理错误。[interaction.js](editor/interaction.js) 与 [grid-view.js](editor/grid-view.js) 处理事件、控件赋值和 DOM 更新。
- [stencils.rs](src-tauri/src/stencils.rs) 将当前文档和候选预览所需的图库路径作为 `stencilDelta` 与写入结果同步发送。缩略图走单独的只读接口 `stencil_thumbnails`。完整路径不再随 WebAssembly 一起启动。可用 `node --test Tests/stencils-wasm.test.cjs` 在项目根目录对照原始图库。
- [Rust 画布](../../crates/canvas/src/lib.rs) 计算手势、标尺、网格、吸附、手柄、候选预览及 SVG 画板。[共享图形引擎](../../crates/geometry/src/lib.rs) 处理组件、公式、布线和图元。原生 [文档](../../crates/document) 与 [渲染](../../crates/rendering) 在桌面宿主处理最终提交、预检与导出。
- [prepare-canvas.mjs](scripts/prepare-canvas.mjs) 调用 Cargo 编译 wasm32-unknown-unknown 目标。编辑器资源仅包含 WebAssembly、界面与交互脚本、样式、论文提示词和清单。原图形脚本只供兼容性测试和旧版构建。更改 Rust 画布或静态脚本后重新运行构建或重启开发服务器。

`.rust-assets/` 与 `dist/` 由构建生成。独立跑画布回归测试时先执行 `npm run build`，再在项目根目录运行 `node --test Tests/canvas-wasm.test.cjs` 和 `SCIDRAW_RUST_CANVAS=1 node --test Tests/alignment.test.cjs Tests/grid.test.cjs`。
### 0.8 科研工具

[生产资源准备](scripts/prepare-canvas.mjs)将本地公式引擎与启动脚本分开复制。只有首次打开公式编辑器时才加载 MathJax。运行 `../../Scripts/test.sh` 时，`--qa-publish` 用独立临时目录验证科研工具，另三个实窗用例继续验证既有功能。新测试入口见 [tauri-publication.js](../../Tests/tauri-publication.js)。
