# Windows 工程回读与输出复测

2026-12-21 · windows-dev · 样例提交 004cc9d。这里只提交合成测试工程，未提交本机恢复数据、运行日志或系统字体。五份文件均来自 Windows 11 x64 的 WebView2 实窗验收，由应用写入，未手工改动归档。以下为每个画板上的图元数 / 连线数。

| 文件 | 画板内容 | 需要核对 |
|---|---|---|
| [snapshots.scidraw](snapshots.scidraw) | 2 / 1 | 两个插件快照，在未装插件时打开并保存 |
| [workspace.scidraw](workspace.scidraw) | 3 / 0，8 / 1 | 两根参考线、一个编组、对象顺序、跨页切换 |
| [publication.scidraw](publication.scidraw) | 8 / 1，6 / 5 | 公式源式与轮廓、连线端口、采样区间 |
| [panels.scidraw](panels.scidraw) | 8 / 1，2 / 0，12 / 1 | 矢量路径、组合图、编组、层次与样式 |
| [science.scidraw](science.scidraw) | 8 / 1，3 / 2，1 / 0，1 / 0 | 识图、数据图表、合成照片、标定和局部放大 |

## Mac 接手时

在 Mac 原仓库里核对远端，使用独立工作目录检出 windows-dev。以下命令只取得开发分支并在新路径创建独立检出，原工作区仍保留在原分支。使用未占用的目录名，再运行检查和正常的 Mac 构建入口。

```sh
git status -sb
git remote -v
git fetch origin windows-dev &&
  git worktree add --detach ../SciDraw-windows-check FETCH_HEAD &&
  cd ../SciDraw-windows-check
git log -1 --oneline
cat AGENTS.md PROJECT_CONTEXT.md WINDOWS_PORTING.md
```

确认新目录的提交和文档后，在该目录中执行以下命令。构建默认生成 `dist/SciDraw.app`，不指定原工作区的产品目录。

```sh
cargo test --locked -p scidraw-document --test legacy_projects
python3 packages/contracts/verify_storage.py docs/verification/windows/*.scidraw
SCIDRAW_PRODUCT_DIR="$PWD/dist" Scripts/build.sh
```

契约检查需 Python 的 jsonschema。Rust 测试可末尾追加 `windows_` 只读验收本目录 5 份工程。Windows 已完整验证 19 份工程的 33 个画板，含 main 的 8 份历史样例、6 份随附示例和这里的 5 份 Windows 样例。Mac 反向测试仍待执行。

[逐页测试](../../../crates/document/tests/legacy_projects.rs)在内存中比对对象数、快照数、工程内容、场景及重开前后同机导出。每页创建和调整一个探针图形，把修改后的工程另行编码，交给全新编辑器读回并对照场景，再在原编辑器撤销修改。原文件只读。常规画板比较 SVG 和 300 ppi PNG。build 17 的 900 × 400 mm 画板包含 300 个图元和 285 条连线，核对 SVG、PDF 可导出，300 和 600 ppi 的 PNG 超过原有 4,000 万像素上限，须明确拒绝。

另做真实跨机操作。将样例复制到临时目录，在 Mac 上打开、移动一个节点并记下毫米坐标，修改包含中英文的文字，检查连线与层次，另存后传回 Windows。反向用 Mac 的四画板工程完成同一流程。逐页复核图稿、顺序、快照与媒体摘要。在项目现场登记两端提交、系统与字体、具体修改、输出及差异。不要用原稿作测试，也不要把系统偏好和本机历史混入工程。

## Windows 输出质量

运行一次完整实窗套件。对终端中 `Logs` 后的本轮目录执行 `python Scripts/check-windows-exports.py <目录>`。检查依赖 PyMuPDF 1.26.5 及 Pillow 11.3.0，均仅用于开发。测试用 SVG、PNG、PDF 和工程来自同一个临时目录，参照 [Rust 版本图稿](../rust/handoff.svg)。上一级较早的同名参考图有不同的连线拐点，不能直接混用。

- 9 个场景均核对活动画板毫米数、SVG 物理尺寸、PNG 实际像素与 300 ppi、PDF 页框与嵌字。8 个无照片场景均无 PDF 位图对象。含照片的场景为 156 × 106.701 mm，1843 × 1260 px，有 13 个矢量绘图对象、2 个嵌入字体和 2 个图像对象。300 / 600 ppi 以及透明通道的独立测试在 [export.rs](../../../crates/rendering/tests/export.rs)。
- handoff 场景 156 × 96 mm，SVG 与参考逐行相同。40 个 PDF 矢量对象的路径点和描边宽度最大误差约 0.000022 mm。Windows 输出的 83 个非空白字符与 SVG 完全相符。提取历史 Mac PDF 时仅对历史侧转换被读成部首的字形。基线最大误差 0.000016 mm，水平原点最大误差 0.335 mm，修复前为 0.515 mm。
- 系统字体不同。Windows 中文标题已嵌入微软雅黑粗体，中英段落分别使用微软雅黑与 Arial。PNG 共 8,359,848 个通道值，其中 138,109 个不同，约 1.65%。平均绝对差除以 255 为 0.332%。前者仍大于原有 Mac 同环境阈值 1%。保留 Mac 断言，Windows 的独立指标只做回归监测。投稿前需双端核对字重、标签宽度、边界和纸面效果。
- 同一 handoff 的 PDF 文字与路径颜色按 8 位通道对照一致。字号最大差约 0.00000048 磅。把两份 PDF 中非空白字符的边框投影到 PNG，按并集统计。框内 350,264 个通道有 81,135 个不同，框外 8,009,584 个通道有 56,974 个不同，框外差异比例 0.711%，归一化平均绝对差 0.0297%。字符框也可能包含空白或线段，仅用于定位差异，整图指标仍包括所有通道。
