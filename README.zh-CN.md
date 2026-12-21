<p align="center"><img src="docs/icon.png" width="72" alt="SciDraw"></p>

<h1 align="center">SciDraw</h1>

<p align="center"><strong>你在画布上选中，AI 在选区里改图。</strong><br>
面向科研插图的轻量桌面编辑器 · Rust + Tauri 2 · macOS Apple Silicon 与 Windows x64</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong> · <a href="docs/i18n/zh-Hant.md">繁體中文</a> · <a href="docs/i18n/fr.md">Français</a> · <a href="docs/i18n/ja.md">日本語</a> · <a href="docs/i18n/de.md">Deutsch</a> · <a href="docs/i18n/es.md">Español</a>
</p>

<p align="center">
  <a href="https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg"><strong>下载 macOS 版（17.25 MB）</strong></a> ·
  <a href="https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0">发行说明</a> ·
  <a href="GUIDE.md">使用指南</a> ·
  <a href="docs/bridge.md">接入 AI</a> ·
  <a href="#从源码运行">从源码运行</a>
</p>

SciDraw 用来画模型架构图、实验流程图、数据图表和论文组合图。打开一份工程，手动调好布局，再让你常用的 AI 助手通过 **MCP 或命令行**修改其中几个对象。你可以先看预览，确认后继续拖动、改字、编辑公式，或按一次 ⌘Z（Windows 用 Ctrl+Z）撤销这批修改。

**SciDraw 1.6.0**　Mac 应用 24.71 MB，含命令行工具 · 12,759 个组件库条目 · 13 个 MCP 工具 · 支持离线编辑与导出

**Windows 11 x64**　从[主线源码构建](#从源码运行)未签名测试包。v1.6.0 发布页提供 Mac 应用和示例。

**1.7 开发版**　[在原来的 AI 对话中先看结构草图](docs/bridge.md#先在对话里试画) · [启动时提醒软件更新](docs/updates.md)。使用 1.6 或更早版本时，需要手动安装一次含提醒功能的版本。

**Mac 安装**　需要搭载 Apple 芯片、运行 macOS 13 或更高版本的 Mac。打开 DMG，将 `SciDraw.app` 拖到「应用程序」，再推出镜像。应用采用本机临时签名，未经 Apple 公证，macOS 可能阻止启动。[下载校验文件](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [单独下载示例工程和表格](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip)

![SciDraw 简体中文工作台，选中 25 格采样带后可在右侧修改高亮格数。](docs/verification/build20/zh-CN.png)

## 1.6 新功能

**按需绘制图形。** 双击组件库中的图形可按默认尺寸插入。单击后，在画板上点一下即可放置，按住拖动可指定大小。圆形、正方形、照片与多数图标默认等比，矩形、椭圆和流程框默认自由拉伸。按住 **Shift** 临时切换，或在「属性」中勾选「锁定宽高比」。

**直接编辑选中的图形。** 通过浮动工具栏或右键菜单旋转、倾斜、翻转、编辑顶点，调整渐变、阴影、不透明度和圆角。按 **I** 取色，按 **F4** 重复上一次可重复的编辑。在「设置 → 快捷键」中可为 30 项操作改键。

使用新变换、显式比例锁或外观效果的图稿和模板需要 SciDraw 1.6 或更高版本。与旧版交换前请保留原稿。[操作说明](docs/design-1.6.md#简体中文) · [发布前回归](docs/verification/build21/regression.md)

## 设置与连接

- **AI 权限可单独设置**　读取预览图、新建工程、保存工程和导出当前画板四项权限，默认全部关闭。使用 MCP 时，请在新版重新复制配置并连接。[查看接入示例](docs/bridge.md)
- **统一设置**　按 **⌘,** 或点右下角的齿轮打开[设置](GUIDE.md#设置)。可选择主题、启动图稿、新图稿尺寸、对齐方式、导出格式和本机 AI 模型。设置自动保存在这台 Mac 上。
- **七种界面语言**　点右下角的地球图标，或使用「SciDraw → 语言」。首次启动跟随系统，未支持的语言回退到英语。切换界面保留图稿原文。[标注与识图语言](GUIDE.md#选择语言)可单独选择。

## 试用示例

打开[可编辑的四画板示例](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)。试着改动热力图中的一个数，调整显微图的局部放大区域，再切换到由 PDF 识别出来的流程图。图像、标定和测量值都是模拟数据。

| 任务 | 从哪里开始 |
| --- | --- |
| 把论文插图转为可编辑流程图 | [AI 论文识图](docs/verification/build17/recognition.png)可以从 PDF 或图片框选区域。选择图中文字语言，在本机识别文字和连接关系，核对箭头、文字后添加为新画板。 |
| 用一份数据切换四种图表 | 导入 [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx) 或 [CSV](resources/examples/measurements.csv)，在折线、散点、[箱线](docs/verification/build17/box.png)和[热力图](docs/verification/build17/heat.png)间切换。可重新选列或改动已保存的表格。 |
| 标注实验照片 | 用原图的真实标定生成比例尺，拖框添加[局部放大和箭头](docs/verification/build17/photo.png)。投稿前单独检查放大图的有效分辨率。 |
| 让 AI 增删局部结构 | 单独授权「局部重绘」。对照两侧预览，绿色为新增，蓝色为修改，红色虚线为移除，紫色虚线为改道。每次应用都需确认。 |

[按步骤试用](GUIDE.md#试用示例工程) · [查看模型图和公式编辑](docs/verification/v08/result.png)

[双分支模型示例工程](docs/verification/v08/publication.scidraw) · [查看矢量 PDF](docs/verification/v08/publication.pdf) · [多图组合示例](docs/verification/v10/composition.scidraw)

## 让 AI 只改图里的一个细节

假设你已经排好一张时间序列预测图。审稿人要求把图中高亮的预测区间从 12 格改成 10 格。你希望保留刚刚调好的箭头与图注。

1. 在启动示例中选中蓝色的「区间采样带」，打开「外部 Agent」，复制 MCP 配置到兼容的客户端。首次配对时选择**预览后确认**。
2. 在原来的 AI 对话里提出要求。

   > 读取我选中的采样带。保留总格数 25，只把末端高亮数改为 10。不要移动对象或重排连线，先给我预览。

3. 在 SciDraw 确认预览。采样带会变成 15 格浅色、10 格深色，区间括线随参数一起更新。你可以在属性面板继续微调。

**如果你在 AI 思考时又挪了一条线**，SciDraw 会拒绝基于旧修订的修改。客户端可以读取最新变化，再提交新预览。选区改变后需重新授权。保存和导出需你明确授权。对象解锁和插件安装仍由你在桌面完成。

[查看 AI 修改前后对比](docs/verification/build17/review.png) · [查看修改后的图](docs/verification/handoff.png) · [打开可编辑工程](resources/examples/handoff.scidraw) · [查看接入步骤、JSON 示例和权限说明](docs/bridge.md)

### 可以怎样接入 AI

| 你的工作方式 | 在 SciDraw 里怎么做 |
| --- | --- |
| 已经在用支持 MCP 的助手 | 通过本机 stdio 连接。13 个工具可读取授权范围、查询组件、获取预览、提出修改、检查结果、撤销操作或按授权新建、保存及导出。 |
| 用脚本或命令行工具改图 | 随应用提供的 `scidraw` 命令接受 JSON。脚本和人工编辑共用一份文档、同一套对象锁和修订检查。 |
| 想从论文方法段落起稿 | 从 PDF 读取文字层或粘贴段落。可接入本机 OpenAI 兼容服务，或复制提示词给其他 AI，再把返回的 JSON 贴回画板预览。 |
| 没有模型或网络 | 输入 `采样 → 去噪 → 训练 → 验证` 生成初稿，或直接拖放图形。排版、公式、保存和导出均可离线使用。 |

外部连接默认关闭。SciDraw 不附带大模型。接入第三方客户端后，对方可能将获准读取的内容发送给模型服务。当前版本通过本地协议客户端验证，未逐一验证第三方助手。方法段落导入读取 PDF 文字层。「AI 论文识图」提供离线 OCR 和结构提取，适合节点框与横竖连线清晰的图。请复核复杂图形、公式和交叉线。可选视觉模型只在点击「发送选区」后接收所选像素。

## 和其他绘图工具怎么选

| 如果你想做这件事 | 可以先看 | SciDraw 适合的另一种工作方式 |
| --- | --- | --- |
| 在对话中生成通用流程图，或让助手处理 `.drawio` 文件 | [draw.io 的 MCP 与插件](https://www.drawio.com/docs/manual/generate/drawio-mcp-server/) | 在已经打开的桌面工程里圈定要修改的对象，审阅参数变化，自己掌握最后一次保存。也支持 [draw.io 和 SVG 交换](crates/interop/README.md)。 |
| 用 Markdown 中的文本定义维护图表 | [Mermaid](https://mermaid.js.org/intro/) | 直接拖动节点、固定折点，按毫米设置图宽，双击编辑公式，保留手工排版。 |
| 用科研图标和提示词起草实验步骤、时间线或流程图 | [BioRender AI](https://help.biorender.com/hc/en-gb/articles/36111930830237-How-to-draft-protocols-timelines-and-flowcharts-with-BioRender-AI) | 把经常调整的科研图形做成带参数的组件，把选区打包为模板，供自己或同事在本地工程中复用。 |

## 轻量化是怎样实现的

- **Rust 处理图形和文档。** 原生端负责对象、撤销、布线、文字排版和导出。拖动与吸附使用 Rust 编译的 WebAssembly，指针移动时只更新变化的图形和连线。
- **桌面端复用系统浏览器组件。** Windows 使用 WebView2。 [Tauri 2 在 macOS 上使用 WKWebView](https://v2.tauri.app/reference/webview-versions/)。工作台和编辑器共用 React、严格 TypeScript 和同一条 Vite 构建流程。图库按需解码，离线公式引擎首次使用时加载。[架构说明](docs/decisions.md)
- **保留已绘制的图形。** 选择和缩放时复用连线路径，文档恢复日志按改动追加。在 300 个图元、285 条连线的同图测试中，选中连线的更新计算中位数从完整重算的 0.975 ms 降到 0.017 ms。该计时不含 WebKit 排版与绘制。[实测与导出对照](docs/acceptance.md) · [基准日志](docs/verification/build17/benchmark.log)
- **可选紧凑窗口。** 按 ⌥⌘0 切换。侧栏可随时展开，画板物理尺寸和输出精度不变。Apple Silicon 构建 21 实测应用 24.71 MB，含命令行工具。安装镜像 17.25 MB，示例单独下载。

## 从草图到投稿

| 阶段 | 可用工具 |
| --- | --- |
| 读数据 | 选工作表与系列、编辑数据副本、查看缺失值、绘制统计图和标注实验照片 |
| 搭结构 | 搜索组件、端口连线、分层与矩阵排版、编组、样式锁和本地插件 |
| 调细节 | 智能吸附、网格和标尺、等间距提示、格式刷、图形布尔运算、LaTeX 公式 |
| 拼子图 | 按画板或选区组合子图，自动添加 `(a)`、`(b)` 等编号，保留可编辑对象 |
| 准备投稿 | 按 85 mm、170 mm 或自定义宽度试排，检查字号、线宽、有效分辨率及 PDF 字体，导出当前画板的 PDF、SVG 或 PNG |
| 回应审稿 | 保存命名版本，预览旧画板，恢复整个工程后仍可撤销 |

## 从源码运行

[双端交接](PROJECT_CONTEXT.md) · [功能清单](FEATURE_MATRIX.md) · [开发计划](ROADMAP.md) · [GitHub 双端检查](https://github.com/Huan-Xee/SciDraw/actions/workflows/desktop.yml)

Mac 与 Windows 使用同一个 `main`。Windows 用户请按 [Windows 路线](WINDOWS_PORTING.md) 准备开发环境，在 PowerShell 7 执行 `./Scripts/build-windows.ps1 -Package` 生成本机测试包。操作和快捷键见[试用说明](docs/windows/START.zh-CN.md)。

在 Apple Silicon Mac 上准备 Xcode 与 macOS SDK、稳定版 Rust 和 rustup、Node.js 22.13+ 及 npm。首次构建需要联网获取依赖。

~~~sh
git clone https://github.com/Huan-Xee/SciDraw.git
cd SciDraw
rustup target add wasm32-unknown-unknown
./Scripts/build.sh
open dist/SciDraw.app
~~~

仓库提供源码与示例。Mac 构建脚本生成本机临时签名的应用，不含 Apple Developer ID 签名或公证。当前已验证 macOS Apple Silicon。

- [第一次试画](GUIDE.md#第一次试画) · [样例工程](GUIDE.md#示例与对照) · [插件与存储](docs/storage.md) · [导出与预检](docs/render.md)
- [迁移与兼容性](docs/migration.md) · [构建、测试与打包](GUIDE.md#在开发机重建) · [日常开发与快速测试](apps/desktop/README.md) · [协议与设计说明](科研绘图软件开发说明书.md)

从 v1.7 起，新功能只维护简体中文和英文，已有图稿保留原文。日常先在本机试用和验证相关功能，发布前再做完整回归。

## 素材与使用范围

组件条目包括原生组件、常用形状和由 draw.io 侧栏转换的矢量轮廓。复杂对象的外观和交互可能简化。示例插件用于本地开发、测试和样例交流。各项素材的使用范围见随附说明。

[图库来源与条款](resources/ShapeNotices.txt) · [MathJax](resources/mathjax/README.md) · [几何库许可](resources/GeometryNotices.txt) · [地学示例说明](resources/examples/geology/LICENSE.txt)
