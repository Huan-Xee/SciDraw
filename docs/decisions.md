# SciDraw 1.6.0 · 桌面应用架构

### 构建 21 的绘制与变形

- [拖绘交互](../apps/desktop/src/editor/sketch.ts)在按下指针时记录手势和修订号。[Rust 画布](../crates/canvas/src/manipulation.rs)计算比例约束、吸附和预览尺寸。松手时一次提交创建与缩放，取消手势不写入图稿。
- [变换矩阵](../crates/geometry/src/transform.rs)供画布、连线、预检和导出共用。节点保留变换前的毫米尺寸。[存储约定](storage.md)说明新属性与旧工程的兼容范围。
- [快捷键表](../apps/desktop/src/shortcuts.json)定义默认按键和保留组合。个人改键和浮动工具栏开关保存在本机。[实窗回归](../Tests/tauri-design.js)验证编辑与偏好设置的撤销边界。

### 构建 20 的本机设置

- [设置页](../apps/desktop/src/editor/settings.tsx)在现有对话框内打开。齿轮、文件菜单、系统菜单和 ⌘, 使用同一入口。切换语言保留当前分页，关闭时释放 React 组件。
- [Rust 设置模型](../apps/desktop/src-tauri/src/preferences.rs)按字段校验启动选项、主题、画板尺寸、导出及本机模型参数。一次更新中的字段全部有效才接受。读取已有偏好时只对损坏的字段使用默认值。智能对齐、网格、紧凑窗口和语言沿用原有 macOS 偏好键。
- [工作区初始化](../apps/desktop/src-tauri/src/workspace.rs)可以直接创建空白图稿。启动时独立处理恢复记录与待打开文件。变更本机设置不会增加图稿修订，也不会写入工程、MCP 权限或撤销栈。
- [实窗验收](../Tests/tauri-settings.js)使用隔离窗口、合成图稿和私有剪贴板，覆盖界面设置与原生菜单、工作台、导出、论文绘图及识图面板之间的同步。

### 构建 19 的工具和权限

- [CLI 和 MCP](../apps/cli/src/main.rs)共用[参数规则](../crates/bridge/src/contract.rs)。13 个工具均使用同一套消息字段。命令行从编辑器词典生成离线语言资源，翻译工具说明、内置组件名称和错误信息。原始文件名、标识和用户数据始终按输入传递。
- [文档服务](../crates/document/src/agent.rs)负责核对授权、修订、选区与请求编号。打开新草稿前先完成校验和恢复记录写入。渲染预览前仅保留授权图元。MCP 的 PNG 图像放入独立内容块。
- [桌面授权](../apps/desktop/src-tauri/src/agent.rs)为每次配对记录独立权限。真实文件夹只在桌面持有，工具拿到临时句柄。[输出模块](../crates/storage/src/output.rs)基于已打开的目录创建临时文件，新文件使用排他重命名，更新绑定文件前核对原件。

### 构建 18 的语言和安装界面

- [界面语言](../apps/desktop/src/i18n.ts)与[原生菜单](../apps/desktop/src-tauri/src/language.rs)使用一致的语言代码。已有图稿内容保持原样。采样带的标注语言通过工程参数单独保存。
- [打包脚本](../Scripts/package-macos.sh)把示例和说明放入独立 ZIP。[镜像核验](../Scripts/dmg/verify.py)读取 Finder 布局和七种本地化资源。

### 构建 17 的图表与照片

- [表格读取](../crates/data/src/lib.rs)通过 Rust 的 csv 和 calamine 读取所选工作表。图表的数据列、系列和横坐标在[生成候选图稿](../apps/desktop/src-tauri/src/charts.rs)时统一映射。预览、保存、重开和再次编辑使用同一组列编号。更改输入会立即停用旧预览的确认按钮。
- [图表几何](../crates/geometry/src/chart.rs)和[照片标注](../crates/geometry/src/photo.rs)由 Rust 原生端和 WASM 共用。图表保存数据与绘制选项。缩放、重排、导出时再计算轴标、分位数、比例尺和局部放大区域。工作簿和图片在后台读取，输入面板会核对来源句柄和图稿修订。
- [照片资源](../apps/desktop/src-tauri/src/stencils.rs)按内容摘要传送。画布更新使用引用，前端释放不再显示的 Blob URL。常规 WASM 文档和 Agent 响应不携带 `photoData`。存盘时将图像单独写入工程，重开时核对摘要、像素尺寸与引用。[存储约定](storage.md) · [刊印检查](render.md)

### 构建 16 的局部重绘与识图

- [文档权限](../crates/document/src/change.rs)分别校验提交前的引用与候选差异。局部重绘逐次审批。预览通过 Rust 生成两份使用共同视野的 SVG，仅挂载正在核对的一对。
- [识图](../apps/desktop/src-tauri/src/vision.rs)使用本机 Vision、边框检测与连线方向分析。支持直接从论文 PDF 选页或载入图片。裁剪坐标使用左上原点，相对整页归一化。放大 PDF 选区时按所需像素密度重新绘制。图片经 ImageIO 处理方向，以新位图重新编码。
- 选中文件以随机句柄绑定到本机面板。识别和图像解码在后台执行，面板关闭后释放源文件。只有主动点击「发送选区」才会向本机视觉模型发送重编码的所选区域。默认识别只在本机进行。识别后先核对文字、分支及箭头方向，再把可编辑结构添加到新画板。

### 构建 15 的交互与恢复

- 选区变化只同步选中编号、授权、预览状态和画板修订，界面发现断档时重新读取文档。定时检查只在授权或提案过期时通知。图层、工具栏、标尺和同类属性表单复用已有元素。
- [画布](../crates/canvas/src/artwork.rs)只保存当前画板的连线与已算出的路径。选择和缩放按代次复用，切换工程、画板、修订或缓存代次失效时重建。`node --experimental-strip-types Scripts/benchmark-canvas.cjs` 计时包含 JS、Rust/WASM 和序列化，浏览器排版与 GPU 耗时另测。
- 视图菜单可选择「紧凑窗口」⌥⌘0，记住设置，也可用 `--compact` 启动。紧凑窗口为 1016 × 600 逻辑点，受可用屏幕限制，左侧组件栏可在底部重新展开，保留原始显示倍率、画板尺寸和导出精度。默认尺寸不变。
- [恢复日志](../crates/storage/src/journal.rs)以完整检查点和有界增量保存工程，手动保存与历史版本仍包含完整内容。[故障恢复说明](storage.md)。

### 构建 14 的兼容性修复

单画板与多画板统一核对快照容量，新增独立副本。外部读取可翻页，提案预览支持大画板。导出前检查实际 PNG 像素和内存上限。采样条带的临时无效输入还原到已提交状态。

### 构建 13 的编辑器和画布

[入口](../apps/desktop/src/editor.ts)在 React 挂载并初始化 WebAssembly 后加载严格 TypeScript 模块。组件库、属性、科研工具、对话框和画布在同一源码目录中，Vite 打包模块与样式。只单独复制 WASM 和按需加载的 MathJax。应用启动不依赖脚本清单。历史参考实现位于 `Tests/reference/`，只用于对照测试。

[画布](../apps/desktop/src/editor/scene.ts)按文档标识、修订和画板跟踪当前 SVG 根节点及连线。普通选区更新只把所选节点的画框、锁定状态和快照标记按图层顺序送给 [Rust](../crates/canvas/src/artwork.rs)。连线选择变化和缩放需要完整的布线信息，连接工具需要端口。真正修改文档、切换画板、取消拖动或退出临时预览后，会重新生成画面。导出继续读取 Rust 原生文档。

[开发工具](../tools/scidraw-dev/README.md)有独立的依赖锁文件。它们复用正式图形库和绘图框架，保持图库审计、图标生成和离线提取能力。旧版测试的覆盖情况见[迁移记录](migration.md)。

### 构建 12 的编辑工具与版本管理

- [编辑面板](../apps/desktop/src/editor/composition.ts)处理交互。Rust 文档引擎负责[格式刷](../crates/document/src/brush.rs)、[布尔运算](../crates/document/src/boolean.rs)和[多图组合](../crates/document/src/panels.rs)。布尔运算使用毫米坐标，将曲线按 0.005 mm 容差细分后再做多边形运算。多图组合生成可单独编辑的画板。
- [历史版本](../apps/desktop/src-tauri/src/versions.rs)以完整工程留档。桌面端按工程标识查找并验证文件，前端只能传入记录标识。恢复经文档引擎提交，沿用修订号和撤销机制。
- [打包脚本](../Scripts/package-macos.sh)生成 Apple Silicon 安装镜像和 SHA-256 校验文件。[验收记录](acceptance.md)包含旧版工程、导出结果和安装测试。

### 构建 11 的科研工具

- 原生 Rust 以文档、修订、活动画板校验编辑上下文。在副本上预览期刊尺寸和配色，通过同一事务提交。WebView 只将 Rust 生成的 SVG 预览交给图像元素，导入的 XML 不插入 DOM。
- 本地 MathJax 负责 TeX 数学语法与字形组装。Rust/WASM 解析受限几何，保存路径、文字和基线。重新打开和导出使用保存的几何。公式引擎和许可随应用分发。
- [文件转换](../crates/interop/README.md)与[论文绘图](../apps/desktop/src-tauri/src/diagram.rs)返回标准画板。校验、重建对象引用和写入恢复点统一由文档引擎处理。插件制作在本地重新读取实际选区，保留引用完整的快照和组。
- [本机模型请求](../apps/desktop/src-tauri/src/paper.rs)使用异步 Rust 客户端，固定回环地址，禁止代理和重定向。关闭面板、切换画板或修改输入后不再接受过期结果。模型仅能返回声明式图结构。

### 构建 10 的画布和历史记录

- [增量拖动](../crates/canvas/src/preview.rs)在手势开始时暂存活动画板，之后按相对起点的偏移重新计算。已有 SVG 图形平移复用节点，缩放只更新对应图形。比较路由变化，连同受移动障碍物影响的边一起更新。释放指针、取消和换页时释放手势缓存。
- [图库打包](../crates/geometry/build.rs)与对照测试共享 [12,505 条图形数据](../packages/shapes/diagram.json)。构建只解析固定格式的数据，不执行脚本。WebAssembly 分离分类摘要、预览卡片和压缩索引。原生端按需解码矢量路径，普通浏览不会常驻全部图形。
- [多画板](../crates/document/src/pages.rs)只投影当前画板与画板列表给界面。切页移交内容所有权，清空选区和授权，保持修订号。编辑与导出检查画板标识，避免同修订号的迟到操作误入其他画板。
- [历史记录](../crates/document/src/history.rs)按对象标识和字段保留逆向差异，顺序变化只记录受影响的区间。删除画板或对象时仍保留恢复所需的完整内容。自动恢复使用完整工程，独立于内存中最近 50 步撤销记录。

### 原有桌面架构

0.4.0 将画布与导出的图形计算统一到 Rust。当时的桌面端使用 Tauri 2 和 React，WebView 中的 TypeScript 与 JavaScript 负责界面、输入事件、SVG 元素更新和进程通信。文档、修订和撤销历史由宿主中的 [Rust 文档引擎](../crates/document)统一管理。

| 职责 | 0.4.0 的实现与边界 |
| --- | --- |
| 图形和公式 | 原生宿主和 WebAssembly 共用 [scidraw-geometry](../crates/geometry/src/lib.rs)，负责组件展开、端口、正交路由与毫米坐标。[公式模块](../crates/geometry/src/formula.rs)支持有限的 TeX 语法，将分式、上下标和受支持的符号拆成独立图元。 |
| 画布预览 | [scidraw-canvas](../crates/canvas/src/lib.rs) 编译为 WebAssembly，在本地同步计算拖动、智能对齐、网格吸附、标尺与辅助线。这样拖动时无需为每次指针移动等待宿主响应。编辑结果仍须提交文档引擎。 |
| 预检和导出 | [工作区](../apps/desktop/src-tauri/src/workspace.rs)从当前修订生成场景，交给 [scidraw-rendering](../crates/rendering/src/lib.rs) 校验和绘制。Rust 使用 quick-xml 解析受限的插件 SVG，独立生成静态 SVG。导出前后核对修订，再原子写入。 |
| macOS 排版与绘制 | Rust 通过 [C 接口](../crates/rendering/src/ffi.rs)调用 Core Foundation、Core Text、Core Graphics 和 ImageIO。Core Text 选择回退字体、排字并提供字形度量。PDF 和 PNG 使用同一套排版逻辑，分别绘制到矢量页和 sRGB 位图。 |
| 原生窗口与偏好 | [平台模块](../apps/desktop/src-tauri/src/platform.rs)通过 objc2 调用 AppKit 与 Foundation，处理文件面板、剪贴板和提示框，并从旧版继承缺失的偏好设置。 |

[构建脚本](../Scripts/build.sh)通过[前端准备脚本](../apps/desktop/scripts/prepare-canvas.mjs)编译 `wasm32-unknown-unknown` 目标，再打包前端、Tauri 宿主及 Rust CLI，生成 `dist/SciDraw.app`。[桌面构建入口](../apps/desktop/src-tauri/build.rs)只调用 Tauri 构建工具，已移除原有 Swift 静态链接和宿主中的 JavaScriptCore 几何桥接。

### 构建 8 的内存管理

1. [图库构建](../crates/geometry/build.rs)将完整矢量路径保存在原生端。WebAssembly 只带类别、标签、尺寸等七个字段。[图库查询](../crates/geometry/src/library.rs)按连续类别和来源提供目录，界面按当前页取卡片。首次搜索才创建归一化关键词索引。原生 Agent 查询按需读取每批 256 条元数据，最多返回 40 个结果。
2. [宿主同步](../apps/desktop/src-tauri/src/stencils.rs)对当前画板和有效候选预览所用的类型去重。界面首次就绪、换图或重新加载时全量同步所需路径，后续仅发送增删项。画布在处理快照前更新索引，随后释放传输数据。临时路径不会写入工程、撤销历史或外部客户端回执。
3. 缩略图通过独立只读命令向原生端批量请求。界面每次最多提交 48 个名称，宿主上限为 64。滚出可见范围时移除对应的 SVG，保留按钮、尺寸和键盘操作。异步结果仅在原按钮仍挂载且可见时插入。缩略图请求本身不使原生端永久缓存整张矢量图。
4. 手势预览在 Rust 画布内生成图形与待提交操作，省去每次移动时将完整临时文档传回 JavaScript 再送回 WebAssembly。标尺按轴缓存刻度，关闭网格时释放图形。加载画面使用页面背景，未改变窗口尺寸、屏幕倍率或导出精度。

### 对照结果与限制

[导出回归测试](../crates/rendering/tests/export.rs)固定 0.3.0 的接力场景，与当时 Swift 输出的文件比较。在本机完整字体环境下，SVG 逐行一致，PDF 提取出的 26 段文字及其边界坐标完全一致，300 ppi PNG 解码后各通道值一致。这组测试只比较渲染阶段。测试命令、容差和受限字体环境下的结果见[导出与预检](render.md)。

系统字体和字形栅格化仍取决于 macOS。SVG 保留文字，跨机查看时字距可能变化。迁移到其他系统还需要适配排版、绘制与原生窗口服务。完整 LaTeX 排版、ELK 路由和任意字体嵌入策略仍未实现。

## 历史记录 · 0.3.0

2026-12-19 在 Apple Silicon Mac 上安装 rustup 的稳定版工具链。实测 rustc 和 Cargo 均为 1.100.1，附 rustfmt、Clippy，桌面容器 Tauri 2.13.1。前端使用 React 19.3.1、TypeScript 5.9.3 严格模式、Vite 7.3.8 和 Zustand 5.1.0。依赖版本由 [Cargo.lock](../Cargo.lock) 和 [package-lock.json](../apps/desktop/package-lock.json) 固定。本机构建使用 Xcode 27.3、Swift 6.4.4 和 Node.js 26.4.0。已在 macOS 27.0.1 运行，部署目标 13.0 仍需在旧机验证。

| 位置 | 0.3.0 实现 |
| --- | --- |
| [apps/desktop/src-tauri](../apps/desktop/src-tauri) | Rust 创建 Tauri 窗口、原生菜单，管理打开、保存、导出、关闭确认、视图偏好和恢复。自定义命令只接受编辑器操作，文件位置来自原生面板或系统打开事件。正式版内嵌前端，只允许本地页面导航。 |
| [apps/desktop/src](../apps/desktop/src) | React 工作台、文件菜单、工具栏、状态栏。Zustand 保存显示状态，IPC 按操作顺序提交。原生 SVG 画板、属性面板、组件库、交互和吸附在共享的 Web 脚本中。 |
| [crates/document](../crates/document) | GUI、CLI、MCP 共用一个 Rust Engine。管理文档、选区、历史、版本、授权、预览、审阅和幂等回执。提交前先写恢复副本，失败时保留原版本。 |
| `crates/document/geometry.js` | JavaScriptCore 只执行随包脚本。复用旧版的参数校验、候选图稿构造、布局、路由、几何与图形库。输入以 JSON 传递，返回一次计算结果。旧版 Web/document.js 仅用于回归对照。 |
| [crates/storage](../crates/storage)、[archive](../crates/archive)、[packages](../crates/packages) | Rust 实现工程快照与锁文件、ZIP32、完整性验证、原子写入、插件清单与模板校验。安装目录中的有效包充当索引。 |
| [crates/bridge](../crates/bridge)、[apps/cli](../apps/cli) | Rust 实现本地 Unix 域套接字、进程核验、CLI 和 MCP stdio。当前提供 13 个 MCP 工具，兼容原有 9 个工具的调用名称。授权由文档服务决定。 |
| `apps/desktop/src-tauri/Native.swift` | 由 build.rs 静态链接，负责 macOS 面板、剪贴板、偏好、JavaScriptCore 桥接、受限 SVG 解析和 Core Text、Core Graphics 输出。新版无需启动旧版进程。 |

当时的 `Scripts/build.sh` 构建前端，调用 Cargo 编译 Tauri、Rust CLI 和本机适配层，放入同一应用包后临时签名。当时还保留了独立的 SwiftPM 工程和实窗用例。两版沿用已安装的插件和偏好键，使用独立的应用标识和恢复副本。桥接通道同一时间由一个版本使用。

0.3.0 沿用原有正交路由、公式子集和本地 MCP 实现。当时 ELK、MathJax、SQLite 索引、官方 MCP SDK 和 Windows 宿主均列入后续方案。

## 历史记录 · 0.1.0

2026-12-19 在 Apple Silicon、macOS 27.0.1（26A434）、Xcode 27.3、Swift 6.4.4 上建仓。开发辅助工具为 Node 26.4.0、Python 3.9.6。未检测到 rustc、cargo 和本机 Rust 依赖缓存。首轮采用系统自带框架，SwiftPM 5.9 模式，部署目标 macOS 13，运行时不安装其他解释器。构建无需联网，无第三方包。目标系统下限仍需旧机验证。

| 位置 | 技术选择与验证任务 |
| --- | --- |
| Sources/SciDrawApp | AppKit 原生菜单、文件对话框和窗口。WKWebView 仅加载打包的本地工作台。验证最小化后外部写入。 |
| Web | JavaScriptCore 执行唯一文档服务，WebKit 只维护视口、输入和拖动预览。共享同一套几何函数。 |
| Sources/SciDrawCore | 本机受限通道、资源包和工程 ZIP、CoreGraphics 排版和输出。对照 156 × 96 mm 和中英文提取。 |
| Sources/scidraw | CLI 与 MCP stdio 适配，目标为第 7 章的工具子集。 |
| packages/contracts | 第 1 版最小协议及测试样例。 |
| resources/examples | 仅使用说明书样例和新建合成图。 |
| Tests、docs | 单测、真实进程接力、导出文件与验收记录。 |

首轮以可运行的离线链路评估这些替代方案。专用正交路由和少量数学排版先限定支持范围。完整 ELK、MathJax、跨平台宿主及官方 MCP SDK 留待后续按验收结果决定。文档与插件格式、命令协议分别独立版本化。原始说明书 v1.0 原样保留作设计基线，实际支持范围见验收记录。
