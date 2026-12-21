# SciDraw 双平台功能清单

[当前进度](PROJECT_CONTEXT.md) · [待开发项目](ROADMAP.md) · [快速测试](apps/desktop/README.md) · [GitHub 双端运行记录](https://github.com/Huan-Xee/SciDraw/actions/workflows/desktop.yml)

## v1.7 开发版

| 功能与共同预期 | macOS arm64 | Windows x64 | 复测入口 |
| --- | --- | --- | --- |
| 外部 Agent 面板在关闭桥接时复制中英绘图指引和合成问法。CLI help 与 MCP initialize 说明相同，保留 13 项工具 | 前端和包内声明通过 | 待验 | [桌面](apps/desktop/tests/desktop.test.mjs) · [语言](apps/cli/tests/languages.rs) · [包内命令](Scripts/verify-packaged-cli.py) |
| 合成图的 25 格中第 14–25 项共享，接入全局和局部两路并在拼接处汇合 | 实窗 MCP 建图、预览及保存通过 | 待验 | [请求](resources/examples/structure.json) · [agent](Tests/agent-client.cjs) |
| 展开 85 mm 单栏样例保留原稿、选区和授权。明确新建后打开独立副本。保留 8 pt 文字 | 中英实窗、原稿保护、预览与导出一致性及缩印预检通过 | Windows 端接续 | [中文](resources/examples/structure-85.zh-CN.scidraw) · [英文](resources/examples/structure-85.en.scidraw) · [实窗](Tests/tauri-agent.js) · [工程测试](apps/desktop/src-tauri/src/workspace.rs) |
| 选中独立图例移到右上角，其他内容与层序完全相同，撤销一次还原 | 实窗直改及文档审批测试通过 | 待验 | [合成工程](resources/examples/structure.scidraw) · [逐字段核对](crates/document/tests/legacy_projects.rs) |
| 在图稿恢复后检查最新正式版，仅匹配系统、架构和更高版本。断网静默，正在输入或有对话框时推迟提醒 | 真实查询、合成附件和前端测试通过 | 待验 | [版本与附件](apps/desktop/src-tauri/src/updates.rs) · [前端](apps/desktop/tests/desktop.test.mjs) |
| 跳过至更高版本或仅今天暂停，手动检查仍可下载。关闭只影响本次启动 | 本机偏好、跨日判断和中英实窗通过，模拟下载 | 待验 | [settings](Tests/tauri-settings.js) · [安装步骤](docs/updates.md) |

Mac 和 Windows 复现步骤见[接入示例](docs/bridge.md)。两端各自在对应设备开发、验证并更新本表。独立模型的问答、读者判断和内置图例另验。更新实窗用隔离偏好和模拟版本 99.0.0。浏览器下载、真实安装和安装后重启须用新的正式包另验。

## v1.6 功能基线

下表按 2026-12-21 的 [Mac 复测](WINDOWS_PORTING.md#mac-主线合并复测)和 [Windows 11 x64 实机验收](WINDOWS_PORTING.md#最新验收)记录。每个场景都要保存工程、重开并导出 PDF、SVG 和 PNG。表中“通过”指对应系统的实窗场景。新提交的自动检查与实机结果分别记录。

| 功能与共同预期 | macOS arm64 | Windows x64 | 实窗场景 |
| --- | --- | --- | --- |
| 组件、选择、拖动、标尺、网格、吸附和插件 | 通过 | 通过 | [ui](Tests/tauri-ui.js) |
| CLI / MCP 在同一工作区接力，保留人工修改 | 通过 | 通过 | [handoff](Tests/tauri-handoff.js) |
| 多画板、参考线、分组、对齐和排版 | 通过 | 通过 | [workspace](Tests/tauri-workspace.js) |
| 既有语言切换、原生菜单、检索及标注原文 | 通过 | 通过 | [languages](Tests/tauri-languages.js) |
| 设置、快捷键和恢复默认值，保留撤销历史 | 通过 | 通过 | [settings](Tests/tauri-settings.js) |
| 拖绘、变形、顶点、渐变、阴影、取色和图层 | 通过 | 通过 | [design](Tests/tauri-design.js) |
| 13 项工具、授权、预览、审批和整步撤销 | 通过 | 通过 | [agent](Tests/tauri-agent.js) |
| 论文预检、公式、图形交换和成品输出 | 通过 | 通过 | [publish](Tests/tauri-publication.js) |
| 格式刷、布尔运算、组合图、版本及恢复 | 通过 | 通过 | [production](Tests/tauri-production.js) |
| 本地识图、逐次审批重绘、表格、图表、照片和比例尺 | 通过 | 通过 | [figures](Tests/tauri-figures.js) |

## 保留原生差异

| 范围 | Mac | Windows | 继续核对 |
| --- | --- | --- | --- |
| 窗口与输入 | WKWebView、AppKit、⌘ / Option | WebView2、Win32、Ctrl / Alt | 同一命令的效果，跨显示器 DPI、实体键盘、输入法和剪贴板 |
| 文件与外部工具 | Darwin 文件操作、本机 Unix socket | Unicode 长路径、当前用户命名管道 | 原稿冲突拒绝、授权范围、撤权和恢复。默认关闭桥接 |
| 识图与论文 | Vision、PDFKit | Windows.Media.Ocr、PDF 文字层读取 | Windows 只实测中英文 OCR，依赖本机组件。缺少服务时给出可操作提示 |
| 印刷 | Core Text、Quartz、ImageIO | 系统字体、resvg、svg2pdf | 字形、基线、嵌字、裁剪、阴影和细线。按物理尺寸对照，记录字体和抗锯齿差异 |
| 分发 | v1.6.0 临时签名 DMG，未公证 | 未签名本机测试 ZIP | 分别核对平台、签名状态、包内 CLI、示例、校验值和公开附件 |

## 同一份工程怎么验

- [工程互读测试](crates/document/tests/legacy_projects.rs)固定 21 份工程、37 个画板。逐页检查对象、连线和快照数量，重开后编辑、编码、独立回读并撤销。超大画板保留 PNG 上限拒绝断言。
- 15 项固定 SVG 对照分别使用各自原始存档。包括 [Mac 设计图](docs/verification/macos/design.scidraw)、[Windows 设计图](docs/verification/windows/design.scidraw)和两份照片工程。[Mac 参考摘要](docs/verification/build21/outputs.json)与 Windows 样例摘要分别保留。
- 两端独立拖绘会产生不同输入。设计样例中第 3 个图形的纵坐标相差 0.001 mm，取色的绿色通道相差 1。照片处理后的输入像素也有差异。详见[实测和复现步骤](docs/verification/windows/README.md)。同一份存档仍须通过原有严格断言。
- 跨物理设备手工接力待验。用副本在一端移动、改中英文文字并另存，另一端重开、核对、修改、撤销再回传。交换起始平台重复，核验坐标、层次、端口、媒体和打印输出。

## 自动检查范围

[Desktop checks](.github/workflows/desktop.yml) 在推送到 `main`、向 `main` 提交拉取请求或手动触发时，并行检查同一提交。在 Actions 中按提交核对两项结果。工作流只读仓库，复用依赖和编译缓存，不创建发布包或标签。

| Mac | Windows PowerShell 7 | 检查内容 |
| --- | --- | --- |
| `python3 Scripts/check-versions.py` | `python Scripts/check-versions.py` | Rust 工作区、CLI、npm 和锁文件、Tauri 及平台覆盖、Mac 应用版本 |
| `./Scripts/test.sh --no-gui` | `./Scripts/test-windows.ps1 -NoGui` | 前端、WASM、Node、提示词、契约、Rust 格式与 Clippy、工作区测试和原生桌面及 CLI 构建 |
| `target/debug/scidraw-desktop --qa-design` | `./Scripts/test-windows.ps1 -GuiOnly -Scenario design` | 本机调试构建完成后按需运行一轮实窗 |
| `./Scripts/test.sh` | `./Scripts/test-windows.ps1` | 本机完整回归，包含十轮实窗 |

[首个两端均通过的提交 `95e3422`](https://github.com/Huan-Xee/SciDraw/actions/runs/50808970129)覆盖两份设计稿与照片工程、原生中文识别和 PDF 文字及字体检查。Windows 的 `native_file_panels` 在无窗口模式下跳过，实机全量脚本显式执行。

CI 安装 Python `jsonschema`，缺少时失败。PDF 文字和字体核验使用 Poppler 的 `pdftotext` 与 `pdffonts`。Windows 还要有简体中文与英语系统 OCR。本地复现契约检查也要安装该依赖。详细准备见 [Mac 开发](apps/desktop/README.md) 与 [Windows 构建](WINDOWS_PORTING.md#从源码构建)。

## 发布前检查

1. 用同一个 Git 提交验证两个平台。核对显示版本、格式契约、旧稿兼容、CLI/MCP 行为及中英文新增内容。新能力在此增加一行，填写验收动作、两端结果、证据和未测项。一端未测就保留“待验”。
2. 分别跑完整实窗和 Release 检查，补测受影响的真实设备操作，复核[固定工程印刷样例](docs/verification/windows/README.md#固定工程印刷样例)。逐项解释功能或输出差异。
3. 核验两端包的启动、示例、签名状态与校验值，按发布授权使用同一版本和标签。未上传的产物标为本机包。
