# Windows 工程回读与输出复测

2026-12-21 · `windows-dev`。前五份合成工程出自 1.5 阶段的 004cc9d，design 由合入 `main@1a7c6bb` 的 Windows 1.6 生成。六份均由 Windows 11 x64 的 WebView2 实窗写入，归档未手工改动。下表列出各画板的图元数 / 连线数。

| 文件 | 画板内容 | 需要核对 |
|---|---|---|
| [snapshots.scidraw](snapshots.scidraw) | 2 / 1 | 两个插件快照，在未装插件时打开并保存 |
| [workspace.scidraw](workspace.scidraw) | 3 / 0，8 / 1 | 两根参考线、一个编组、对象顺序、跨页切换 |
| [publication.scidraw](publication.scidraw) | 8 / 1，6 / 5 | 公式源式与轮廓、连线端口、采样区间 |
| [panels.scidraw](panels.scidraw) | 8 / 1，2 / 0，12 / 1 | 矢量路径、组合图、编组、层次与样式 |
| [science.scidraw](science.scidraw) | 8 / 1，3 / 2，1 / 0，1 / 0 | 识图、数据图表、合成照片、标定和局部放大 |
| [design.scidraw](design.scidraw) | 8 / 1，3 / 0 | 仅用 1.6 或以上版本。矢量点编辑、30° 旋转、水平翻转、10° 倾斜、60° 渐变、84% 不透明度、阴影和取色 |

### 主线新增的 Mac 样例

[Mac design](../macos/design.scidraw) 取自合并复测的隔离实窗，仅含合成内容。它与 Windows design 各自保留两页和独立取色结果。[Mac science](../../../resources/examples/science.scidraw) 复用现有示例。从 `e64e400` 起，主线共验 21 份工程、37 个画板和 15 个固定 SVG。下文的 20 份工程和 13 项 SVG 对照是新增用例前的移植记录。

## Mac 接手时

两端使用同一份主线源码。需要与本地开发隔离时，在 Mac 原仓库核对远端，按以下命令在新路径检出主线，原工作区仍保留在原分支。使用未占用的目录名，再运行检查和正常的 Mac 构建入口。

```sh
git status -sb
git remote -v
git fetch origin main &&
  git worktree add --detach ../SciDraw-windows-check FETCH_HEAD &&
  cd ../SciDraw-windows-check
git log -1 --oneline
cat AGENTS.md PROJECT_CONTEXT.md WINDOWS_PORTING.md
```

确认新目录的提交和文档后，在该目录中执行以下命令。构建默认生成 `dist/SciDraw.app`，不指定原工作区的产品目录。

```sh
cargo test --locked -p scidraw-document --test legacy_projects
python3 packages/contracts/verify_storage.py docs/verification/macos/*.scidraw docs/verification/windows/*.scidraw
SCIDRAW_PRODUCT_DIR="$PWD/dist" Scripts/build.sh
```

契约检查需 Python 的 jsonschema。Mac 和 Windows 分别验证了 20 份工程的 35 个画板，含 main 的 8 份历史样例、6 份随附示例和这里的 6 份 Windows 样例。见 [Mac 原生复测](../../../WINDOWS_PORTING.md#mac-主线合并复测)。

只对照同一份存档的 SVG 时运行 `cargo test --locked -p scidraw-document --test legacy_projects windows_fixed_svg_exports -- --exact`。在两端，7 份历史 Mac 工程和 4 份 Windows 工程的活动画板逐字节匹配仓库里的 Mac 参考 SVG。对没有参考原文件的 science、design，测试固定了 Windows 1.6 实窗导出的 SHA-256。若 Mac 上这一步失败，先检查同一份工程的 SVG，再对照分别拖绘和导入产生的样例。比较矩阵、取色值、嵌入 PNG 和裁剪参数。检查差异前保留原有断言。

[逐页测试](../../../crates/document/tests/legacy_projects.rs)在内存中比对对象数、快照数、工程内容、场景及重开前后同机导出。每页创建和调整一个探针图形，把修改后的工程另行编码，交给全新编辑器读回并对照场景，再在原编辑器撤销修改。原文件只读。常规画板比较 SVG 和 300 ppi PNG。build 17 的 900 × 400 mm 画板包含 300 个图元和 285 条连线，核对 SVG、PDF 可导出，300 和 600 ppi 的 PNG 超过原有 4,000 万像素上限，须明确拒绝。

另做真实跨机操作。将样例复制到临时目录，在 Mac 上打开、移动一个节点并记下毫米坐标，修改包含中英文的文字，检查连线与层次，另存后传回 Windows。反向用 Mac 的四画板工程完成同一流程。逐页复核图稿、顺序、快照与媒体摘要。在项目现场登记两端提交、系统与字体、具体修改、输出及差异。不要用原稿作测试，也不要把系统偏好和本机历史混入工程。

## 固定工程印刷样例

在 Mac 或 Windows 的仓库根目录运行以下命令。输出目录须为全新路径，程序只读仓库自带文件，目录存在时会停止。重复测试请更换末尾的目录名。每次输出 8 套 SVG、PDF、300 ppi PNG 和带 `.600.png` 后缀的 600 ppi PNG。

```sh
cargo run --locked --release -p scidraw-document --example fixed_exports -- target/print-16
```

Windows 在仓库根目录执行 `python Scripts/check-windows-exports.py --fixed target/print-16`。如已跑过同次构建的十轮实窗，可追加 `--match-ui <本轮 Logs 目录>`。在两端对照时先比较相同的存档与 SVG，再对照 PDF 的字体、文字位置和栅格化画面。PDF 内部对象顺序可能不同。单纯比较 PDF 摘要无法评价画面。

| 工程 | 300 ppi 像素 | 600 ppi 像素 | PDF 嵌入字体 / 图像对象 |
|---|---|---|---|
| [handoff](../rust/handoff.scidraw) | 1843 × 1134 | 3685 × 2268 | 5 / 0 |
| workspace | 2126 × 1417 | 4252 × 2835 | 0 / 0 |
| snapshots | 1843 × 1134 | 3685 × 2268 | 0 / 0 |
| publication | 1972 × 685 | 3945 × 1370 | 1 / 0 |
| panels | 3508 × 1333 | 7016 × 2666 | 5 / 0 |
| science | 1843 × 1260 | 3685 × 2520 | 2 / 2 |
| [mac-science](../../../resources/examples/science.scidraw) | 1843 × 1260 | 3685 × 2520 | 2 / 2 |
| design | 1843 × 1134 | 3685 × 2268 | 0 / 0 |

上表为 Windows 1.6 的实测结果。将各 600 ppi 成品按 Lanczos 重采样至对应的 300 ppi 尺寸，逐通道平均绝对差最高为 0.389 / 255。该值仅描述同一 Windows 绘图引擎两次渲染的差异。

## Windows 输出质量

运行一次完整实窗套件。对终端中 `Logs` 后的本轮目录执行 `python Scripts/check-windows-exports.py <目录>`。检查依赖 PyMuPDF 1.26.5 及 Pillow 11.3.0，均仅用于开发。测试用 SVG、PNG、PDF 和工程来自同一个临时目录，参照 [Rust 版本图稿](../rust/handoff.svg)。上一级较早的同名参考图有不同的连线拐点，不能直接混用。

- 10 个场景均核对活动画板毫米数、SVG 物理尺寸、PNG 实际像素与 300 ppi、PDF 页框与字体嵌入。9 个无照片场景均无 PDF 位图对象。含照片的场景为 156 × 106.701 mm，1843 × 1260 px，有 13 个矢量绘图对象、2 个嵌入字体和 2 个图像对象。300 / 600 ppi 以及透明通道的独立测试在 [export.rs](../../../crates/rendering/tests/export.rs)。
- 对照 [Mac 1.6 实窗记录](../build21/outputs.json)，10 组物理尺寸、PNG 宽高一致，8 组 SVG 的 SHA-256 相同。design、figures 两组独立操作的摘要有别。Mac 复测时已取得两组独立操作的存档和输出。读取 Windows 的同一份 design 和 science，Mac 导出的 SVG 均匹配 Windows 摘要。
- 照片分两步核对。首先，主线自带的 mac-science 和 Windows 实窗生成的 science 均含 1024 × 683 像素图像。两份输入像素有差异，RGB 的平均绝对差约为 0.311、0.422、0.276（满量程 255），裁剪小数也有末位差异。其次，分别打开两份既有存档。在 Windows 上，各自输出的 SVG 内嵌 PNG 与对应工程中的 PNG 逐字节相同，原图与局部放大共用同一资源，裁剪、50 µm 标尺和标注均正确。mac-science 的 SVG 摘要与 Mac build 21 的 figures 一致。此项单列，独立实窗对照仍是 8 / 10。
- design 在 Windows 上输出 156 × 96 mm、1843 × 1134 px。PDF 中有 5 个矢量绘图对象。将 PDF 按同样尺寸栅格化后与 Windows PNG 对照，三个颜色通道平均绝对误差分别约为 0.095、0.081、0.086（满量程 255）。检查脚本另核对圆形和矩形坐标、渐变与取色结果 `#8CB9E8`。独立绘制的 Mac 与 Windows 存档中，活动页图元除标识外，只有第 3 个图形的纵坐标（59.999 / 60 mm）和取色（`#8CBAE8` / `#8CB9E8`）不同。保留两份数据，不改动同一存档的严格断言。
- handoff 场景 156 × 96 mm，SVG 与参考逐行相同。40 个 PDF 矢量对象的路径点和描边宽度最大误差约 0.000022 mm。Windows 输出的 83 个非空白字符与 SVG 完全相符。提取历史 Mac PDF 时仅对历史侧转换被读成部首的字形。基线最大误差 0.000016 mm，水平原点最大误差 0.335 mm，修复前为 0.515 mm。
- 系统字体不同。Windows 中文标题已嵌入微软雅黑粗体，中英段落分别使用微软雅黑与 Arial。PNG 共 8,359,848 个通道值，其中 138,109 个不同，约 1.65%。平均绝对差除以 255 为 0.332%。前者仍大于原有 Mac 同环境阈值 1%。保留 Mac 断言，Windows 的独立指标只做回归监测。投稿前需双端核对字重、标签宽度、边界和纸面效果。
- 同一 handoff 的 PDF 文字与路径颜色按 8 位通道对照一致。字号最大差约 0.00000048 磅。把两份 PDF 中非空白字符的边框投影到 PNG，按并集统计。框内 350,264 个通道有 81,135 个不同，框外 8,009,584 个通道有 56,974 个不同，框外差异比例 0.711%，归一化平均绝对差 0.0297%。字符框也可能包含空白或线段，仅用于定位差异，整图指标仍包括所有通道。
