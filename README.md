<p align="center">
  <img src="docs/icon.png" width="82" alt="SciDraw">
</p>

<h1 align="center">SciDraw</h1>

<p align="center"><strong>你在画布上选中，AI 在选区里改图。</strong><br>
面向科研插图的轻量桌面编辑器 · Rust + Tauri 2 · macOS Apple Silicon</p>

<p align="center">
  <a href="README.en.md">English</a> ·
  <a href="#从源码运行">从源码运行</a> ·
  <a href="docs/bridge.md">接入 AI</a> ·
  <a href="GUIDE.md">使用指南</a> ·
  <a href="docs/acceptance.md">测试与实测数据</a>
</p>

SciDraw 用来画模型架构图、实验流程图和论文组合图。打开一份工程，手动调好布局，再让你常用的 AI 助手通过 **MCP 或命令行**修改其中几个对象。你可以先看预览，确认后继续拖动、改字、编辑公式，或按一次 ⌘Z 撤销这批修改。

**1.0.0 实测**　应用 21.89 MB · 9 个 MCP 工具 · 12,759 个组件库条目 · 离线编辑与导出无需 AI 账号

![双分支模型图实窗，画布上选中了损失函数，右侧可继续编辑 LaTeX](docs/verification/v08/result.png)

[双分支模型示例工程](docs/verification/v08/publication.scidraw) · [查看矢量 PDF](docs/verification/v08/publication.pdf) · [多图组合示例](docs/verification/v10/composition.scidraw)

## 让 AI 只改图里的一个细节

假设你已经排好一张时间序列预测图。审稿人要求把图中高亮的预测区间从 12 格改成 10 格。你希望保留刚刚调好的箭头与图注。

1. 在启动示例中选中蓝色的「区间采样带」，打开「外部 Agent」，复制 MCP 配置到兼容的客户端。首次配对时选择**预览**权限。
2. 在原来的 AI 对话里提出要求。

   > 读取我选中的采样带。保留总格数 25，只把末端高亮数改为 10。不要移动对象或重排连线，先给我预览。

3. 在 SciDraw 确认预览。采样带会变成 15 格浅色、10 格深色，区间括线随参数一起更新。你可以在属性面板继续微调。

**如果你在 AI 思考时又挪了一条线**，SciDraw 会拒绝基于旧修订的修改。客户端可以读取最新变化，再提交新预览。选区改变后需重新授权。外部工具无法自行保存、导出、解锁对象或安装插件。

[查看修改后的图](docs/verification/handoff.png) · [打开可编辑工程](resources/examples/handoff.scidraw) · [查看接入步骤、JSON 示例和权限说明](docs/bridge.md)

### 可以怎样接入 AI

| 你的工作方式 | 在 SciDraw 里怎么做 |
| --- | --- |
| 已经在用支持 MCP 的助手 | 通过本机 stdio 连接。9 个工具可查询选区与组件、读取变化、提交修改、检查结果、撤回提案或撤销本次操作。 |
| 用脚本或命令行工具改图 | 随应用提供的 `scidraw` 命令接受 JSON。脚本和人工编辑共用一份文档、同一套对象锁和修订检查。 |
| 想从论文方法段落起稿 | 从 PDF 读取文字层或粘贴段落。可接入本机 OpenAI 兼容服务，或复制提示词给其他 AI，再把返回的 JSON 贴回画板预览。 |
| 没有模型或网络 | 输入 `采样 → 去噪 → 训练 → 验证` 生成初稿，或直接拖放图形。排版、公式、保存和导出均可离线使用。 |

外部连接默认关闭。SciDraw 不附带大模型。接入第三方客户端后，对方可能将获准读取的内容发送给模型服务。当前版本通过本地协议客户端验证，未逐一验证第三方助手。PDF 导入读取文字层，不含扫描件 OCR 或任意图片自动复刻。

## 和其他绘图工具怎么选

| 如果你想做这件事 | 可以先看 | SciDraw 适合的另一种工作方式 |
| --- | --- | --- |
| 在对话中生成通用流程图，或让助手处理 `.drawio` 文件 | [draw.io 的 MCP 与插件](https://www.drawio.com/docs/manual/generate/drawio-mcp-server/) | 在已经打开的桌面工程里圈定要修改的对象，审阅参数变化，自己掌握最后一次保存。也支持 [draw.io 和 SVG 交换](crates/interop/README.md)。 |
| 用 Markdown 中的文本定义维护图表 | [Mermaid](https://mermaid.js.org/intro/) | 直接拖动节点、固定折点，按毫米设置图宽，双击编辑公式，保留手工排版。 |
| 用科研图标和提示词起草实验步骤、时间线或流程图 | [BioRender AI](https://help.biorender.com/hc/en-gb/articles/36111930830237-How-to-draft-protocols-timelines-and-flowcharts-with-BioRender-AI) | 把经常调整的科研图形做成带参数的组件，把选区打包为模板，供自己或同事在本地工程中复用。 |

## 轻量化是怎样实现的

- **Rust 处理图形和文档。** 原生端负责对象、撤销、布线、文字排版和导出。拖动与吸附使用 Rust 编译的 WebAssembly，指针移动时只更新变化的图形和连线。
- **桌面端复用系统 WebKit。** [Tauri 2 在 macOS 上使用 WKWebView](https://v2.tauri.app/reference/webview-versions/)。工作台和编辑器共用 React、严格 TypeScript 和同一条 Vite 构建流程。图库按需解码，离线公式引擎首次使用时加载。[架构说明](docs/decisions.md)
- **保留已绘制的图形。** 切换选区时复用图形和连线，仅更新必要的连线外观和操作手柄。Apple Silicon 构建 13 实测应用 21.89 MB，压缩镜像 16.79 MB。300 个图元和 285 条连线的单选测试中，更新计算的中位耗时从整图重绘的 2.436 ms 降至 0.016 ms，未计入 WebKit 排版和屏幕绘制。[实测与导出对照](docs/acceptance.md) · [基准日志](docs/verification/build13/benchmark.log)

## 从草图到投稿

| 阶段 | 可用工具 |
| --- | --- |
| 搭结构 | 搜索组件、端口连线、分层与矩阵排版、编组、样式锁和本地插件 |
| 调细节 | 智能吸附、网格和标尺、等间距提示、格式刷、图形布尔运算、LaTeX 公式 |
| 拼子图 | 按画板或选区组合子图，自动添加 `(a)`、`(b)` 等编号，保留可编辑对象 |
| 准备投稿 | 按 85 mm、170 mm 或自定义宽度试排，检查字号、线宽、有效分辨率及 PDF 字体，导出当前画板的 PDF、SVG 或 PNG |
| 回应审稿 | 保存命名版本，预览旧画板，恢复整个工程后仍可撤销 |

## 从源码运行

在 Apple Silicon Mac 上准备 Xcode 与 macOS SDK、稳定版 Rust 和 rustup、Node.js 22.13+ 及 npm。首次构建需要联网获取依赖。

~~~sh
git clone https://github.com/Huan-Xee/SciDraw.git
cd SciDraw
rustup target add wasm32-unknown-unknown
./Scripts/build.sh
open dist/SciDraw.app
~~~

仓库提供源码与示例。构建脚本生成本机临时签名的应用，不含 Apple Developer ID 签名或公证。当前已验证 macOS Apple Silicon，界面以简体中文为主。

- [第一次试画](GUIDE.md#第一次试画) · [样例工程](GUIDE.md#示例与对照) · [插件与存储](docs/storage.md) · [导出与预检](docs/render.md)
- [迁移与兼容性](docs/migration.md) · [构建、测试与打包](GUIDE.md#在开发机重建) · [桌面端开发](apps/desktop/README.md) · [协议与设计说明](科研绘图软件开发说明书.md)

## 素材与使用范围

组件条目包括原生组件、常用形状和由 draw.io 侧栏转换的矢量轮廓。复杂对象的外观和交互可能简化。示例插件用于本地开发、测试和样例交流。各项素材的使用范围见随附说明。

[图库来源与条款](resources/ShapeNotices.txt) · [MathJax](resources/mathjax/README.md) · [几何库许可](resources/GeometryNotices.txt) · [地学示例说明](resources/examples/geology/LICENSE.txt)
