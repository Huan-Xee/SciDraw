# SciDraw 桌面工作台

Windows 开发使用 `windows-dev`，在仓库根目录执行 [PowerShell 7 构建和测试](../../WINDOWS_PORTING.md#从源码构建)。WebView2 与 WKWebView 使用相同的前端和 Rust 文档引擎，原生服务按平台编译。便携包的试用步骤见 [Windows 使用说明](../../docs/windows/START.zh-CN.md)。

## macOS 本地开发

从本目录执行以下命令。开发环境需要 Node.js、npm、Rust 和 macOS 命令行工具。本地资源来自 `resources/` 和 `packages/shapes/`。

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm test
npm run tauri -- dev
```

`npm test` 执行严格类型检查、生产构建和无窗口测试。测试验证生产包只携带允许的脚本和 Rust 画布模块，在模拟的 Tauri 通信端点和实际 WASM 上，验证握手顺序、文件菜单、对齐开关、插件提示词、导出对话框和失败后的命令顺序。原生窗口的拖动、标尺、网格、组件库和插件验收脚本在 [Tests/tauri-ui.js](../../Tests/tauri-ui.js)，多画板、参考线与排版验收见 [Tests/tauri-workspace.js](../../Tests/tauri-workspace.js)，只应在隔离的调试环境中执行。

`npm run dev` 只启动 127.0.0.1 上的 Vite 服务，端口为 1420。完整工作台依赖 Tauri 注入的 IPC。运行 `npm run build` 会生成 `dist/`，原生构建由 `src-tauri/tauri.conf.json` 使用该目录。应用打包、CLI 和桥接安装请参阅[中文项目说明](../../README.zh-CN.md)。

从项目根目录执行 `./Scripts/test.sh` 会依次启动九轮隔离实窗测试。第四轮 `--qa-languages` 用 [Tests/tauri-languages.js](../../Tests/tauri-languages.js) 验证原生菜单与右下角选择器、七种语言的组件搜索、窗口布局、离线提取与识图、标注、图稿回读和最小窗口下的授权说明。第五轮 `--qa-settings` 用 [设置页实窗脚本](../../Tests/tauri-settings.js) 验证四个分页、系统菜单联动、七种语言、输入校验、初始值、恢复默认值及未保存图稿的撤销历史。第六轮 `--qa-agent` 用 [外部进程](../../Tests/agent-client.cjs) 与 [实窗操作](../../Tests/tauri-agent.js) 核对全部 13 个工具。第七轮验收论文导出。第八轮调试命令 `target/debug/scidraw-desktop --qa-production` 调用 [Tests/tauri-production.js](../../Tests/tauri-production.js)，覆盖格式刷、布尔运算、多图组合、历史版本和恢复，再验证保存重开及导出。第九轮 `--qa-figures` 调用 [Tests/tauri-figures.js](../../Tests/tauri-figures.js)，从合成 PDF 识图，逐次审批重绘，导入 Excel，编辑四种图表和照片，检查最小窗口、刊印提示以及列映射。

可选的官方 SDK 对照测试在项目根目录执行下列命令，先运行一次完整测试以构建调试版。依赖仅安装在临时文件夹中，应用运行时无需 Node.js 或 SDK。测试只操作本机合成图稿，不调用模型。

~~~sh
sdk_root="$(mktemp -d)"
npm install --prefix "$sdk_root" --no-save --ignore-scripts --no-fund --no-audit @modelcontextprotocol/sdk@1.30.0
SCIDRAW_QA_SDK="$sdk_root" target/debug/scidraw-desktop --qa-agent
~~~

## 代码分工

- [Workbench.tsx](src/Workbench.tsx) 定义工具栏、面板、画布容器、标尺、网格设置、文件菜单和状态栏。组件保留画布节点，切换工具和更新面板时不会销毁正在处理手势的 SVG。
- [store.ts](src/store.ts) 用 Zustand 保存工具和面板、缩放比例、选区计数、修订和授权状态等显示信息。文档修改由 Rust 确认，前端通过快照刷新。
- [desktop.ts](src/desktop.ts) 在加载画布前安装 `window.scidrawUI`、`window.post` 和 `window.receive`，注册 `scidraw:event` 监听后再发出 `ready`。所有写入都通过 `dispatch` 串行转交，保证拖动、编辑和释放占用按顺序执行。
- [editor.ts](src/editor.ts) 在 React 挂载后初始化 WebAssembly 和编辑器模块。[runtime.ts](src/editor/runtime.ts) 管理内存与消息编解码，[graphics.ts](src/editor/graphics.ts) 给每个 Rust 操作声明结果类型。
- [session.ts](src/editor/session.ts) 保存桌面快照和进行中的手势。[interaction.ts](src/editor/interaction.ts) 处理输入事件与命令。[scene.ts](src/editor/scene.ts) 在同一文档、画板和修订下复用图元。文档变更、换页、拖动预览和临时属性预览会让旧画面失效。
- [palette.ts](src/editor/palette.ts)、[inspector.ts](src/editor/inspector.ts) 和 [dialogs.ts](src/editor/dialogs.ts) 分别负责组件库、属性与图层、对话框。编辑器和样式都由 Vite 依据静态依赖打包。测试对照脚本保存在 `Tests/reference/`，不参与应用构建。
- [stencils.rs](src-tauri/src/stencils.rs) 将当前文档和候选预览所需的图库路径作为 `stencilDelta` 与写入结果同步发送。缩略图走单独的只读接口 `stencil_thumbnails`。完整路径不再随 WebAssembly 一起启动。可用 `node --experimental-strip-types --test Tests/stencils-wasm.test.cjs` 在项目根目录对照原始图库。
- [Rust 画布](../../crates/canvas/src/lib.rs) 计算手势、标尺、网格、吸附、手柄、候选预览及 SVG 画板。[共享图形引擎](../../crates/geometry/src/lib.rs) 处理组件、公式、布线和图元。原生 [文档](../../crates/document) 与 [渲染](../../crates/rendering) 在桌面宿主处理最终提交、预检与导出。


`.rust-assets/` 与 `dist/` 由构建生成。独立跑画布回归测试时先执行 `npm run build`，再在项目根目录运行 `node --experimental-strip-types --test Tests/canvas-wasm.test.cjs` 和 `SCIDRAW_RUST_CANVAS=1 node --experimental-strip-types --test Tests/alignment.test.cjs Tests/grid.test.cjs`。

### 资源与排版

[资源准备脚本](scripts/prepare-canvas.mjs)仅向 `.rust-assets/public/editor/` 写入本地 MathJax 与 WASM 文件。公式编辑器首次使用时才加载 MathJax。AI 制包提示词作为纯文本导入。桌面端打包测试会检查资源白名单、画布绑定和提示词复制。窗口测试见 [tauri-publication.js](../../Tests/tauri-publication.js)。
