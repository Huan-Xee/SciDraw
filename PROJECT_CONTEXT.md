# SciDraw 项目现场

## 从这里接手

macOS 与 Windows 统一在 `main` 开发。读[开发约定](AGENTS.md)，用 `git status -sb`、`git fetch origin` 和 `git log -5 --oneline --decorate` 确认现场。两端平时运行[对应快速检查](apps/desktop/README.md)，共享同一套验收样例。Windows 移植历史见[移植与验收](WINDOWS_PORTING.md)。

SciDraw 是离线的科研插图编辑器。主线 1.6.0 build 21 已交付 Apple Silicon macOS 13+ 版本。手动绘图、编辑和导出无需模型。选区授权的 AI 修改可预览、决定和整步撤销。工程保存全部可编辑画板，投稿成品只输出活动画板。说明书中的愿景、历史构建记录与当前平台可用功能需区分。

## 版本脉络

| 提交 | 对当前工作的意义 |
|---|---|
| bc0139c → e955b93 | 1.0 后移除旧 Swift 桌面端。统一 TypeScript 编辑器并复用 SVG，旧脚本只作回归对照。 |
| 37c4678 → 34c3c5b | 大图容量检查、增量同步、恢复日志、布线缓存。 |
| 9b0b3d3 → a5ebce1 → 2de2cfe | 识图与局部重绘、四类数据图表和显微照片、模板版本校验。 |
| 9508027 | 七种界面语言、统一设置和 13 项 CLI/MCP 工具。见 [build 20](docs/verification/build20/verification.txt)。 |
| 1a7c6bb | [1.6 拖绘、变形、点编辑、外观与快捷键](docs/design-1.6.md)。[build 21 发布回归](docs/verification/build21/regression.md) 是 Mac 端记录。 |

## 代码与资源边界

主线 `1a7c6bb` 共 13 个提交，476 个跟踪文件。按 Git 对象读取并索引 384 个文本文件，另核对 14 份工程、3 个插件包、6 份参考 PDF、66 张 PNG、2 份图标和 1 份表格。现有目录即两端共享的边界，暂不迁移到新的 macOS、Windows 或 shared 根目录。

| 位置 | 内容及复用方式 |
|---|---|
| [apps/desktop](apps/desktop) 与 [apps/cli](apps/cli) | 共用交互和命令行语义。Tauri 原生窗口按目标编译，Windows 适配在 [src/windows](apps/desktop/src-tauri/src/windows)。 |
| [crates](crates) | 10 个库覆盖文档、存储、归档、几何、画布、渲染、桥接、插件、数据与互操作。平台相关的文件操作、文字、位图和通信后端单独实现。 |
| [packages](packages) 与 [resources](resources) | JSON 契约、图库、公式引擎、许可、示例、表格和提示词直接复用。Mac 的 Info.plist、图标资源及本地化清单保留原位置。 |
| [Tests](Tests)、[Scripts](Scripts) 与 [验证资料](docs/verification) | 共用场景与参考数据，分别使用平台构建、测试及打包入口。[图库和图标开发工具](tools/scidraw-dev/README.md) 在 Mac 上单独运行。 |

## 沿一次编辑追踪代码

1. [Tauri 入口](apps/desktop/src-tauri/src/main.rs) 建窗口、菜单和工作区。React [Workbench](apps/desktop/src/Workbench.tsx) 保留 SVG 根节点，Zustand 保存显示状态。[通信层](apps/desktop/src/desktop.ts) 先监听事件再发 ready，串行提交 dispatch。图形库路径按需同步，照片按摘要复用。
2. [手势](apps/desktop/src/editor/interaction.ts) 与 [场景](apps/desktop/src/editor/scene.ts) 通过 WASM 调用 [canvas](crates/canvas/src/lib.rs)。拖动预览、标尺、网格、吸附、选区和路由都在本地计算。原生端和 WASM 共享 [geometry](crates/geometry/src/lib.rs) 的图元展开、端口、公式、图表与路线。选区更新复用 SVG，切页、修订或预览变化时失效。
3. [Desktop](apps/desktop/src-tauri/src/desktop.rs) → [Workspace](apps/desktop/src-tauri/src/workspace.rs) → [Engine](crates/document/src/lib.rs)。文档单写，校验对象、权限、修订和活动画板，写入恢复日志后发布状态。历史记录保留最近 50 步差异，另有完整工程版本。切页清理选区和授权，语言、主题、网格等偏好不入工程。
4. [工程契约](packages/contracts/document.schema.json) 与 [存储](crates/storage/src/lib.rs) 约束 v1 归档。活动页在顶层，其他页在 pages 的 content。nodes、edges、order、groups、guides、样式和端口引用须一起保存。插件快照和 PNG 分离存储，归档校验清单及资源锁回读。旧 .sfig 只读导入。独立副本分配新标识，普通保存保留工程身份。变形、显式比例锁或外观效果需要两端均使用 1.6 或更高版本。不要删字段来绕过版本检查。
5. [渲染](crates/rendering/src/lib.rs) 从已确认场景预检并输出。毫米坐标、文字基线、磅值、物理页宽与像素密度独立于窗口。公式由本地 MathJax 生成受限几何。Mac 版使用 Core Text、Quartz 和 ImageIO。导出前后校验修订，存储层负责落盘。

## 功能和交互基准

- 工具栏、左侧组件库、中央白纸、右侧属性及图层、底部状态栏。标准侧栏 224 / 272 逻辑像素，主色 #285fda，深色主题保留画稿颜色。默认 1400 × 870，紧凑 1016 × 600，最小 830 × 560。以 [样式](apps/desktop/src/editor/styles/app.css)、[响应式工作台](apps/desktop/src/workbench.css) 和 [实窗截图](docs/verification/build20/zh-CN.png) 对照。
- 选择、移动、缩放、连线、排版、编组、分层、格式刷、布尔运算、多画板和组合图。12,759 项组件库条目，含转换轮廓。图库与许可在 packages/shapes 和 resources。插件、模板与快照由 crates/packages 校验，禁止执行外来脚本。
- 1.6 单击组件进入放置或拖绘，双击插入，Esc 取消，一次绘制一次撤销。Shift 临时切换比例锁或按 15° 旋转，Option / Alt 可暂停吸附。选区可翻转、倾斜、调圆角、透明度、渐变和阴影。P 改锚点和贝塞尔手柄，保持标识和连线。I 取色，B 格式刷，F4 重复支持的操作。30 项命令可改键。按平台映射快捷键，持久化名称沿用共享契约。
- [data](crates/data) 读表，[interop](crates/interop/README.md) 交换 SVG 和 draw.io，转换有损。图表支持折线、散点、箱线和热图。照片记录标定和局部放大。识图由 Vision 等系统服务支持。CLI 和 MCP 共用 [协议](crates/bridge/src/contract.rs)，与手工编辑共享权限与事务检查。
- Mac 的 AppKit、NSUserDefaults、WKWebView 测试、PDFKit、Vision、Darwin 文件操作和校验进程身份的 Unix socket 都有明确平台依赖。不能只换打包目标。保留目录与共享实现，排除复活 Swift、另建 WPF 编辑器、复制数据模型或用网页截图导出的方案。

## 验证与下一步

- Mac 正式版 build 21 记录 Rust 调试和 Release 各 229 项、前端 10 项、Node 85 项、WASM 复测 21 项和十轮实窗通过。下列移植过程中的测试按执行平台分别记录。
- Windows 交接基线 8e9eca7，工程存储 3700393，渲染 cde4c0b，长路径 3a085ab，WebView2 原型 8b01da3。Windows 使用相同的几何解析和 SVG，系统字体经 usvg 排版，resvg 绘制 PNG，svg2pdf 输出矢量 PDF。两端字体和抗锯齿有可量化差异，见 [路线](WINDOWS_PORTING.md)。Windows 从 `%LOCALAPPDATA%\SciDraw` 读偏好和恢复记录，Win32 提供原生对话框，Windows.Data.Pdf 负责页图，Windows.Media.Ocr 处理裁切后的像素。
- 本机桥接与识图提交 75ca092。桥接默认关闭。CLI 和 MCP 复用同一协议、权限和事务，连接走当前用户及会话的本地命名管道。七种界面可切换，本机仅验证中英文 OCR。
- 4e85de8 提供独立的 [Windows 构建脚本](Scripts/build-windows.ps1)。004cc9d 加入最初 5 份合成工程并修正中文粗体和混排。
- 00391aa 接入本机论文 PDF 文字层提取。5f19e89 加入原生窗口与目录连接点测试并固定前端输入行尾。
- `818427f` 已在 Windows 全新克隆复测 1.5。Git 默认 CRLF 曾导致两个桥接契约测试失败，已固定 Markdown 和 draw.io 换行并为 Windows 编辑器写出的 CRLF 加入单独用例。1.6 增加 [design 工程](docs/verification/windows/design.scidraw)，现有 20 份工程、35 个画板逐页编辑、编码并独立回读。
- [a70d343](https://github.com/Huan-Xee/SciDraw/commit/a70d34368b0708e8de634f69df14097529e9584a) 在 `windows-dev` 合并 `818427f` 和 `1a7c6bb`。工作台、交互、渲染几何、渲染入口、SVG 的五处冲突均已解决。对照 1.6 主线，文档引擎、几何、画布、归档源码、格式契约和原有示例保持一致。保留 Mac 原生渲染和构建入口。Apple Silicon 目标 cargo check 通过，未在 Mac 链接或运行。
- WebView2 的 CSS 宽高独立取整曾让拖绘相差 0.001 mm。Windows 现在使用实际 SVG 变换换算原点与比例。工作台和设计场景各四档缩放的图稿、样式和输出对照通过。未签名的 1.6 x64 包分别实测了四画板科研示例与两画板设计示例，CLI 七种语言的 13 项命令声明及 MCP 握手通过。
- 2026-12-21 Windows 11 x64 的[最新验收](WINDOWS_PORTING.md#最新验收)包括 Rust 调试及 Release 各 259 项、前端 12 项、Node 85 项、WASM 复测 21 项和 10 轮实窗。首次 Release 的两项管道测试失败，改用隔离的便携包测试目录后均通过，未更改认证条件。
- 8 份固定工程实际导出两档 PNG、PDF 和 SVG。10 个实窗场景的物理尺寸与 PNG 宽高同 Mac 记录一致。独立绘制时 design、figures 的 SVG 摘要有别。Windows 读取主线自带的 Mac 照片工程后，SVG 与 Mac 1.6 存档摘要一致。各自的嵌入照片、标尺和裁剪数据保留。历史 handoff 对照仍有最大 0.335 mm 的文字水平偏差，PNG 差异通道比例 1.65%。
- Mac 用 `1884113` 确认了 20 个工程、35 个画板的逐页回读和编辑、13 个固定 SVG 及 8 套印刷输出。`6464eab` 同步独立图库工具锁文件后，Mac 又通过了 245 项 Rust 测试、12 项前端、85 项 Node、21 项 WASM 复测、十轮实窗和图库工具单独测试。详见[双端验收](WINDOWS_PORTING.md#mac-主线合并复测)。
- 尚待真实设备之间手工往返编辑及多屏 DPI、输入法、物理键盘与字体差异复核。正式发布前单独记录这些结果。
