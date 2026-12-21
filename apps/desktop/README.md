# SciDraw 桌面工作台

Mac 和 Windows 共用 `main`。WKWebView 与 WebView2 加载同一前端，文档操作共用 Rust 实现，原生服务按平台编译。两端从同一提交验证功能。换机先读[项目交接](../../PROJECT_CONTEXT.md)，按[功能清单](../../FEATURE_MATRIX.md)核对实测范围。

## 日常开发与快速测试

从 v1.7 起优先让用户尽早试到完整功能。新增界面、工具提示和用户说明只维护简体中文与英文。保留已有译本、图稿中的语言标记和用户原文。每次只运行与本轮改动相关的检查，发布前再跑完整矩阵。

**以下命令从仓库根目录执行。** 已准备好依赖时，运行 `npm --prefix apps/desktop run tauri -- dev` 试用桌面应用。连续改界面时保留开发进程。改动 Rust 画布后先更新 WASM，再刷新工作台。需要验证实际写入或导出时用合成工程。

| 刚改了什么 | 优先运行 |
| --- | --- |
| 版本号或平台包配置 | `python3 Scripts/check-versions.py`（Windows 用 `python`） |
| [更新提醒](../../docs/updates.md) | `cargo test --locked -p scidraw-desktop updates::tests` 和 `npm --prefix apps/desktop test`。实窗用 `--qa-settings`，模拟 99.0.0，隔离偏好，不打开浏览器 |
| 固定工程、互读和 SVG 兼容 | `cargo test --locked -p scidraw-document --test legacy_projects` |
| TypeScript 类型或组件接口 | `npm --prefix apps/desktop run typecheck` |
| 快捷键 | `node --experimental-strip-types --test apps/desktop/tests/shortcuts.test.mjs` |
| 界面文案和模板参数 | `node --experimental-strip-types --test apps/desktop/tests/i18n.test.mjs` |
| CLI 与 MCP 语言声明 | `cargo test --locked -p scidraw-cli --test languages` |
| 中英单栏草图与独立副本 | `cargo test --locked -p scidraw-desktop structure_copies`，再用 `--qa-agent` 验证预览和新建。内置 SVG 由相应示例工程直接导出。 |
| 工具协议 | `cargo test --locked -p scidraw-bridge --test contract` |
| 文档中的绘制、样式与变换 | `cargo test --locked -p scidraw-document --test design` |
| 画布手势 | `cargo build --locked --release --target wasm32-unknown-unknown -p scidraw-canvas` 后运行 `node --experimental-strip-types --test Tests/design-wasm.test.cjs` |

**按需扩大验证。** 改了画布并要在工作台查看时，用 `node apps/desktop/scripts/prepare-canvas.mjs` 同步开发资源。验证打包后的界面时先运行 `npm --prefix apps/desktop run build`，再用 `cargo build --locked -p scidraw-desktop -p scidraw-cli` 更新调试程序。按下表选一轮相关实窗，Mac 示例为 `target/debug/scidraw-desktop --qa-agent`。Windows 示例为 `./Scripts/test-windows.ps1 -GuiOnly -Scenario agent`。若共用模块、权限、旧稿或导出受到影响，补测对应路径。只改说明时核对命令、链接和版本表述即可。

新增界面和 CLI 文案只维护简体中文与英文，冻结译本保留旧翻译，缺项使用英语。测试继续核对已有键、占位符和用户原文。绘图指引和合成试用步骤见[接入示例](../../docs/bridge.md)。

## 首次准备和完整回归

**Windows 11 x64**　按 [Windows 环境与构建步骤](../../WINDOWS_PORTING.md#从源码构建)准备 PowerShell 7、WebView2 和工具链。从仓库根目录运行 `pwsh -NoProfile -File Scripts/test-windows.ps1 -NoGui` 构建并检查非图形部分。已有最新调试版时用 `pwsh -NoProfile -File Scripts/test-windows.ps1 -GuiOnly -Scenario design` 单测设计窗口。正式回归去掉筛选参数。见[便携包使用说明](../../docs/windows/START.zh-CN.md)。

**macOS**　开发环境需要 Node.js、npm、Rust 和 macOS 命令行工具。本地资源来自 `resources/` 和 `packages/shapes/`。首次准备环境时，从本目录 `apps/desktop/` 执行以下命令。依赖已就绪且锁文件没变时复用缓存。

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm run tauri -- dev
```

`npm test` 执行严格类型检查、生产构建和无窗口测试。测试验证生产包只携带允许的脚本和 Rust 画布模块，在模拟的 Tauri 通信端点和实际 WASM 上，验证握手顺序、文件菜单、对齐开关、插件提示词、导出对话框和失败后的命令顺序。原生窗口的拖动、标尺、网格、组件库和插件验收脚本在 [Tests/tauri-ui.js](../../Tests/tauri-ui.js)，多画板、参考线与排版验收见 [Tests/tauri-workspace.js](../../Tests/tauri-workspace.js)，只应在隔离的调试环境中执行。

`npm run dev` 只启动 127.0.0.1 上的 Vite 服务，端口为 1420。完整工作台依赖 Tauri 注入的 IPC。运行 `npm run build` 会生成 `dist/`，原生构建由 `src-tauri/tauri.conf.json` 使用该目录。应用打包、CLI 和桥接安装请参阅[中文项目说明](../../README.zh-CN.md)。

Mac 在仓库根目录执行 `./Scripts/test.sh --no-gui` 可复跑 GitHub 的非图形检查。完整复现契约检查需要 Python `jsonschema`。Mac 正式发布前执行 `./Scripts/test.sh`，先核对独立图库工具的锁文件，再运行前端、Rust 和十轮隔离实窗测试。每轮均验证原生工程保存重开和 PDF、SVG、PNG 导出。

| 轮次 | 调试参数 | 验收内容 |
| --- | --- | --- |
| 1–3 | `--qa-ui`、`--qa-handoff`、`--qa-workspace` | 工作台、CLI/MCP 接力、多画板与排版 |
| 4 | `--qa-languages` | [语言切换](../../Tests/tauri-languages.js)的菜单、搜索、窗口布局、标注和识图。v1.6 脚本覆盖七种语言 |
| 5 | `--qa-settings` | [设置页](../../Tests/tauri-settings.js)的启动更新、手动检查、系统菜单、输入校验、恢复默认值及撤销历史 |
| 6 | `--qa-design` | [绘制与编辑](../../Tests/tauri-design.js)的单击放置、双击插入、拖绘与取消、撤销重做、变形、顶点、外观、取色、图层与改键 |
| 7 | `--qa-agent` | [外部进程](../../Tests/agent-client.cjs)与[实窗操作](../../Tests/tauri-agent.js)核对全部 13 个工具 |
| 8 | `--qa-publish` | [论文导出与 draw.io 交换](../../Tests/tauri-publication.js) |
| 9 | `--qa-production` | [格式刷、布尔运算、组合图、历史版本和恢复](../../Tests/tauri-production.js) |
| 10 | `--qa-figures` | [合成 PDF 识图、逐次审批重绘、Excel 和图表、照片、最小窗口及刊印提示](../../Tests/tauri-figures.js) |

Mac 可选的官方 SDK 对照测试在项目根目录执行下列命令，先运行一次完整测试以构建调试版。依赖仅安装在临时文件夹中，应用运行时无需 Node.js 或 SDK。测试只操作本机合成图稿，不调用模型。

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
