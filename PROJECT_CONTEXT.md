# SciDraw 双平台交接

[开发约定](AGENTS.md) · [功能清单](FEATURE_MATRIX.md) · [下一步](ROADMAP.md) · [快速测试](apps/desktop/README.md) · [两端自动检查](https://github.com/Huan-Xee/SciDraw/actions/workflows/desktop.yml)

## 当前进度

- **开发版 1.7.0 · 构建 22**　从 [main 分支的 6ef98d3](https://github.com/Huan-Xee/SciDraw/commit/6ef98d39f0c87248c941c290a0dc86c8acc1c947) 开始。`feature/v1.7-updates` 汇集绘图指引 `4267de4`、启动更新 `087097c` 和单栏示例。两端共用版本与样例，分别在 Mac 和 Windows 设备上开发和实测，交接时按提交核对。旧 `windows-dev@1884113` 保留移植历史。
- **已发布版本**　[v1.6.0 构建 21](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) 指向 `1a7c6bb`，提供 Apple Silicon Mac 应用和示例。Windows 11 x64 已有[本地便携包验收](WINDOWS_PORTING.md#最新验收)，可从主线构建，尚无对应正式下载。
- **1.6 实窗**　2026-12-21，Windows 11 x64 GNU 与 Apple Silicon Mac 各完成十轮实窗，记录见 [Windows 验收与 Mac 合并复测](WINDOWS_PORTING.md#最新验收)。Mac 新增合成设计样例后，调试及 Release 各 246 项、十轮实窗通过。
- **合并基线**　[主线 6ef98d3 双端通过](https://github.com/Huan-Xee/SciDraw/actions/runs/50810859069)。这些结果仅覆盖 1.6 的 Mac arm64 和 Windows Server 2025 x64 MSVC。
- **绘图试用**　外部 Agent 面板可复制[中英指引与两种合成请求](docs/bridge.md)。CLI 帮助和 MCP 初始化返回同一指引，仍有 13 个工具。Mac 已用隔离实窗完成合成图的 MCP 建图、独立图例移动、撤销与保存。旧稿、审批和层序检查通过。外部模型行为、独立读者与 Windows 实窗仍待验。
- **单栏示例**　打开「外部 Agent → 先看结构草图 → 预览 85 mm 单栏草图」。只看示例无需连接或切换图稿，点击新建后可编辑独立副本。Mac 中英实窗已验。原来 200 mm 宽的合成图直接缩到 85 mm 有 9 处文字低于 6 pt。单栏示例重新排版后字号为 8 pt，PDF 预检无警告。
- **Mac 本机验收**　包含单栏示例的版本通过 `Scripts/test.sh --no-gui`，Rust 251 项、前端 12 项、Node 85 项和 WASM 复测 21 项通过。联网检查单独执行。`--qa-agent` 和 `--qa-settings` 通过保存、重开和 PDF、SVG、PNG 输出。日常试用构建已核验，尚未做正式发布回归。
- **更新提醒**　启动检查适合本机的 GitHub 正式版，支持跳过此版本、今日不再提醒、浏览器下载和手动检查。[安装步骤](docs/updates.md)需用户完成。Mac 实窗用模拟发布验过三种选择和关闭，单独联网确认 v1.6.0 的 Mac 附件。尚无更新的双端正式包可做真实升级。Windows 接续时复测 `settings`、`agent` 和便携包，详见[分端记录](FEATURE_MATRIX.md)。

## 换电脑时

在仓库根目录执行。Mac 终端与 Windows PowerShell 7 使用相同的 Git 命令。

```sh
git status -sb
git remote -v
git fetch origin
git branch -vv
git log -3 --oneline --decorate
```

**只克隆过旧 Windows 分支时。** 如果获取远端后仍看不到 `origin/main`，先用 `git config --get-all remote.origin.fetch` 检查。若只跟踪 `windows-dev`，执行 `git remote set-branches --add origin main`，再执行 `git fetch origin`。这样以后的获取也会更新主线。

**同步已合并的工作。** 核实远端是 `Huan-Xee/SciDraw`，当前工作区干净。第一次从 Windows 移植分支切回主线前，用 `git log --oneline origin/main..HEAD` 确认没有遗漏的提交。存在未提交工作或本地独有提交时先保留并核对差异，不强制切换。

```sh
git switch main
git merge --ff-only origin/main
git rev-parse HEAD origin/main
```

最后两行哈希相同才表示对齐。还没有本地 `main` 时，`git switch main` 通常会自动跟踪唯一匹配的远端。若未自动创建，用 `git switch -c main --track origin/main`，再核对提交。

**接续未合并的工作。** 同一功能沿用同一条短期分支。交出电脑的一端按授权推送，记录分支、提交、试用入口、已测平台和剩余操作。另一端取回该分支，快进并核对提交后继续。并行改不同功能时各开分支。遇到分叉先核对两端独有提交，保留双方历史。不要用复制工程目录、强推或重置来同步源码。

## 日常验证与交接

1. 从[功能清单](FEATURE_MATRIX.md)找同一份样例与验收目标。只读相关代码，选[最短可复现测试](apps/desktop/README.md)，说明如何试用。
2. 推送到 `main` 或提交面向 `main` 的拉取请求后，核对 [Desktop checks](.github/workflows/desktop.yml) 两端的提交、结果和失败步骤。也可在 Actions 页选择分支手动运行。涉及原生界面的改动补测对应实窗。
3. 功能、平台差异或下一步改变时，更新本页顶部、[功能清单](FEATURE_MATRIX.md)和[开发计划](ROADMAP.md)的相关条目。保留已测与未测的区别。只记录可公开的合成例子。私有图稿、会话、个人路径和本机日志留在仓库外。
4. 正式发布从同一提交构建两端，核对工程互开、版本、包内 CLI 和安装包。保留已发布标签。详见[发布前检查](FEATURE_MATRIX.md#发布前检查)。

## 代码与资源边界

SciDraw 是离线科研插图编辑器。手工绘图、编辑和导出无需模型。AI 修改经授权后预览、确认和撤销。工程保留全部可编辑画板，成品仅输出活动画板。共享代码保留在现有目录。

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
5. [渲染](crates/rendering/src/lib.rs) 从已确认场景预检并输出。毫米坐标、文字基线、磅值、物理页宽与像素密度独立于窗口。公式由本地 MathJax 生成受限几何。Mac 使用 Core Text、Quartz 和 ImageIO。Windows 使用系统字体、resvg 和 svg2pdf。导出前后校验修订，存储层负责落盘。

## 功能和交互基准

- 工具栏、左侧组件库、中央白纸、右侧属性及图层、底部状态栏。标准侧栏 224 / 272 逻辑像素，主色 #285fda，深色主题保留画稿颜色。默认 1400 × 870，紧凑 1016 × 600，最小 830 × 560。以 [样式](apps/desktop/src/editor/styles/app.css)、[响应式工作台](apps/desktop/src/workbench.css) 和 [实窗截图](docs/verification/build20/zh-CN.png) 对照。
- 选择、移动、缩放、连线、排版、编组、分层、格式刷、布尔运算、多画板和组合图。12,759 项组件库条目，含转换轮廓。图库与许可在 packages/shapes 和 resources。插件、模板与快照由 crates/packages 校验，禁止执行外来脚本。
- 1.6 单击组件进入放置或拖绘，双击插入，Esc 取消，一次绘制一次撤销。Shift 临时切换比例锁或按 15° 旋转，Option / Alt 可暂停吸附。选区可翻转、倾斜、调圆角、透明度、渐变和阴影。P 改锚点和贝塞尔手柄，保持标识和连线。I 取色，B 格式刷，F4 重复支持的操作。30 项命令可改键。按平台映射快捷键，持久化名称沿用共享契约。
- [data](crates/data) 读表，[interop](crates/interop/README.md) 交换 SVG 和 draw.io，转换有损。图表支持折线、散点、箱线和热图。照片记录标定和局部放大。识图依赖 Mac 的 Vision 或 Windows.Media.Ocr。CLI 和 MCP 共用 [协议](crates/bridge/src/contract.rs)，与手工编辑共享权限与事务检查。
- 原生实现按平台分开。Mac 使用 AppKit、WKWebView、PDFKit、Vision 和 Unix socket。Windows 使用 Win32、WebView2、Windows.Data.Pdf、本地 OCR 和命名管道。两端沿用同一文档模型和编辑器。

## 历史索引

[早期版本和移植记录](https://github.com/Huan-Xee/SciDraw/blob/1884113f0bcd3d08f7b9a8c43294d88ea3e6f0f4/PROJECT_CONTEXT.md) · [Mac 1.6 发布回归](docs/verification/build21/regression.md) · [Windows 移植与验收](WINDOWS_PORTING.md) · [工程兼容性](docs/migration.md)
