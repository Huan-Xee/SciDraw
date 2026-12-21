# Windows 工程回读与输出复测

2026-12-21 · windows-dev · 打包基线 4e85de8。这里只提交合成测试工程，未提交本机恢复数据、运行日志或系统字体。五份文件均来自 Windows 11 x64 的 WebView2 实窗验收，由应用写入，未手工改动归档。以下为每个画板上的图元数 / 连线数。

| 文件 | 画板内容 | 需要核对 |
|---|---|---|
| [snapshots.scidraw](snapshots.scidraw) | 2 / 1 | 两个插件快照，在未装插件时打开并保存 |
| [workspace.scidraw](workspace.scidraw) | 3 / 0，8 / 1 | 两根参考线、一个编组、对象顺序、跨页切换 |
| [publication.scidraw](publication.scidraw) | 8 / 1，6 / 5 | 公式源式与轮廓、连线端口、采样区间 |
| [panels.scidraw](panels.scidraw) | 8 / 1，2 / 0，12 / 1 | 矢量路径、组合图、编组、层次与样式 |
| [science.scidraw](science.scidraw) | 8 / 1，3 / 2，1 / 0，1 / 0 | 识图、数据图表、合成照片、标定和局部放大 |

## Mac 接手时

在不影响 main 的独立工作目录检出 windows-dev。先运行以下检查，再使用正常的 Mac 构建入口启动应用。

```sh
cargo test --locked -p scidraw-document --test legacy_projects windows_
python3 packages/contracts/verify_storage.py docs/verification/windows/*.scidraw
Scripts/build.sh
```

第二项需 Python 的 jsonschema。Rust 测试逐页比较对象数量、工程内容、场景、重开前后同机 SVG 与 PNG，逐页创建和调整探针图形后撤销。原文件只读。Windows 已通过 6 份历史工程与这 5 份工程。Mac 反向测试仍待执行。

另做真实跨机操作。将样例复制到临时目录，在 Mac 上打开、移动一个节点并记下毫米坐标，修改包含中英文的文字，检查连线与层次，另存后传回 Windows。反向用 Mac 的四画板工程完成同一流程。逐页复核图稿、顺序、快照与媒体摘要。在项目现场登记两端提交、系统与字体、具体修改、输出及差异。不要用原稿作测试，也不要把系统偏好和本机历史混入工程。

## Windows 输出质量

运行一次完整实窗套件。对终端中 `Logs` 后的本轮目录执行 `python Scripts/check-windows-exports.py <目录>`。检查依赖 PyMuPDF 1.26.5 及 Pillow 11.3.0，均仅用于开发。测试用 SVG、PNG、PDF 和工程来自同一个临时目录，参照 [Rust 版本图稿](../rust/handoff.svg)。上一级较早的同名参考图有不同的连线拐点，不能直接混用。

- 9 个场景均核对活动画板毫米数、SVG 物理尺寸、PNG 实际像素与 300 ppi、PDF 页框与嵌字。8 个无照片场景均无 PDF 位图对象。含照片的场景为 156 × 106.701 mm，1843 × 1260 px，有 13 个矢量绘图对象、2 个嵌入字体和 2 个图像对象。300 / 600 ppi 以及透明通道的独立测试在 [export.rs](../../../crates/rendering/tests/export.rs)。
- handoff 场景 156 × 96 mm，SVG 与参考逐行相同。40 个 PDF 矢量对象的路径点和描边宽度最大误差约 0.000022 mm。Windows 输出的 83 个非空白字符与 SVG 完全相符。提取历史 Mac PDF 时仅对历史侧转换被读成部首的字形。基线最大误差 0.000016 mm，水平原点最大误差 0.335 mm，修复前为 0.515 mm。
- 系统字体不同。Windows 中文标题已嵌入微软雅黑粗体，中英段落分别使用微软雅黑与 Arial。PNG 共 8,359,848 个通道值，其中 138,109 个不同，约 1.65%。平均绝对差除以 255 为 0.332%。前者仍大于原有 Mac 同环境阈值 1%。保留 Mac 断言，Windows 的独立指标只做回归监测。投稿前需双端核对字重、标签宽度、边界和纸面效果。
