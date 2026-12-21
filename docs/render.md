# 导出与预检 · 1.6.0

## 变换、颜色和外观

画布、路由与导出使用同一套 Rust 几何计算。围绕图形中心先翻转，再水平倾斜，最后按顺时针角度旋转。预检计入变换后的实际绘制范围和阴影。渐变从填充色过渡到结束色，0° 朝右，90° 朝下。阴影为有偏移的纯色轮廓。PDF 和 SVG 保留矢量图形，PNG 依导出分辨率生成。

吸管仅在启用时由本地渲染器生成最长边不超过 2,048 像素的临时 sRGB 预览。取色包含画板背景、叠色和图片，排除标尺、网格与选区控件。离开取色模式后释放预览。极细描边边缘可能采到抗锯齿混色。

## 图表与实验照片

数据图表按几何图元绘制。在 PDF 和 SVG 中，坐标轴、曲线、散点、箱线、色块以及文字保留矢量形式。实验照片以栅格图像嵌入，比例尺、箭头和文字是单独的图元。PDF 复查图像对象是否与画板中有无照片相符。SVG 带有内嵌图片数据，无需从原路径加载。导出文件不保存可编辑的整份表格，后续修改请保留 `.scidraw`。

[照片有效分辨率](../crates/rendering/src/photo.rs)按**实际嵌入像素**与目标刊印尺寸计算。局部放大区域按裁切后的像素单独计算。即使导出为 PDF 或 SVG，也可能出现分辨率提示。比例尺始终按**原始像素**标定。PNG 导出前会预估像素尺寸与 RGBA 缓冲区占用，尺寸超限时可降低 ppi 或选择其他格式。

[格式刷](../crates/document/src/brush.rs)和「设置外观」可以指定 0.01 至 60 pt 的描边宽度。图形与连线各自保存磅值，未指定线宽的工程继续使用原有默认值。组合图在新画板导出，编号仍为可编辑文字。可对照[示例工程](verification/v10/composition.scidraw)、[PDF](verification/v10/composition.pdf)、[SVG](verification/v10/composition.svg) 和 [PNG](verification/v10/composition.png)。

[刊印检查](../crates/rendering/src/publication.rs)按目标宽度比计算最终磅值，并按原始像素宽度计算刊印分辨率。PDF 通过 Quartz 在内存中生成并逐一读取字体描述符，检查嵌入字体流。转曲公式按保存的字号检查，路径本身不计入字体数。公式内中文仍可能使用文字。SVG 的普通文字保留本机字体依赖。

多画板工程只对当前画板执行预检、导出。导出面板显示画板名称与尺寸，预检结果绑定画板标识和修订号。画板切换后必须重新检查。多画板的默认输出文件名附带画板名称。编组不引入额外的绘制图层，参考线、选框、网格和标尺都不参与导出。

画板尺寸和图元使用毫米，文字的纵坐标指定基线位置。[Rust 几何模块](../crates/geometry/src/lib.rs)将组件、连线、公式和插件快照展开为矩形、椭圆、绝对坐标路径和单行文字。[工作区](../apps/desktop/src-tauri/src/workspace.rs)核对当前修订，从同一份文档取得 `scene`，调用 [scidraw-rendering](../crates/rendering/src/lib.rs) 生成文件字节。导出完成后再次核对修订，通过存储模块原子写入文件。画布缩放、选区、辅助线与窗口分辨率均不参与输出。

## 文字和几何

[文字排版](../crates/rendering/src/text.rs)由 Rust 直接调用 macOS Core Text。按字重和斜体选择 Helvetica Neue 及苹方简体回退字形，逐段检查实际选用的字体和字形。锚点偏移取自排版宽度，裁切预警依据实际字形轮廓。PDF 与 PNG 复用测量时创建的 `CTLine`，以页面绝对位置绘制。SVG 保留可选文字，实际显示由阅读器和本机字体决定。

[路径处理](../crates/rendering/src/geometry.rs)在 Rust 中解析坐标和重复命令。预检通过 Core Graphics 取得曲线的实际外接框，计入半个描边宽度。估算虚线开销时采用控制多边形长度，首尾重合的曲线也会消耗预算。[系统调用声明](../crates/rendering/src/ffi.rs)集中管理 Core Foundation、Core Text、Core Graphics 与 ImageIO 的对象生命周期。当前原生输出面向 macOS，构建渲染模块无需 Swift。

## 三种输出

| 文件 | 实现 | 输出后检查 |
| --- | --- | --- |
| [SVG](../crates/rendering/src/svg.rs) | 根元素设置毫米宽高和等值 viewBox。图元按绘制顺序编号。重写路径和纯色属性，转义文字中的 XML 特殊字符。 | 用 Rust 的 quick-xml 重新读入，检查输出结构。 |
| [PDF](../crates/rendering/src/quartz.rs) | Quartz 绘制单页矢量图，毫米乘以 72/25.4 得到页框磅值。Core Text 在相同基线上测量并绘制文字。 | 用 CGPDFDocument 复测页数和介质框。偏差达到 0.1 mm 时拒绝输出。递归检查页面和表单资源，纯矢量图出现位图或照片丢失时拒绝输出。 |
| PNG | 按 300 或 600 ppi 四舍五入计算像素大小，用 sRGB 画布栅格化，写出分辨率。默认白底，渲染 API 可用 `transparent: true` 指定透明底。 | ImageIO 读回实际像素宽高和两个方向的分辨率。 |

## 输入边界

- 所有数字须为有限数。画板每边 1 至 5000 mm，文档服务的画板限制更窄。图元数最多 50,000。PNG 单边上限 16,384 px，总量上限 4,000 万像素。
- 每个图元可带所属对象的 `id`，供预检定位。填充和描边仅接受 `#RRGGBB` 或 `none`。线宽 `sw` 单位为毫米。矩形和椭圆用左上角 `x, y` 与尺寸 `w, h` 表示。矩形可带圆角半径 `r`。
- 路径 `d` 支持绝对命令 M、L、H、V、Z，内置图形也支持二次和三次贝塞尔曲线 Q、C。插件 API 1 与工程里的插件快照继续只接受折线路径。解析后重写坐标，不拼接原始标记。单条路径最多 512 KiB、32,000 条命令，整图最多 8 MiB、300,000 条命令。路径虚线的预计展开段数合计不超过 50 万。
- 文字 `text` 使用填色，`size` 为毫米，`weight` 可选 400、500、600、700。支持 `italic` 和 `anchor`，后者可取 `start`、`middle`、`end`。每条文本最多 16 KiB，整图合计 1 MiB。优先使用 Helvetica Neue、苹方简体。检测到 LastResort、缺失字形或彩色字形时阻止导出。
- `scidraw_rendering::check` 返回问题清单。越界距离大于 0.001 mm、文字小于 6 pt 或描边细于 0.25 pt 会产生警告，字号和线宽比较留有 0.001 pt 容差。同一对象的同一类警告只保留首次测量。非法几何、格式不受支持或预算超限会阻止输出。
- 插件 API 1 的静态 SVG 通过 `parse_svg` 单独读取。仅接受与声明尺寸匹配的零原点 viewBox、矩形及绝对坐标折线路径，最多 1 MiB 和 2,000 个图元。拒绝脚本、声明、实体、外部引用、曲线和嵌套组。解析后仅传递通过校验的图元。完整导出 SVG 的语法范围比插件插图更广。

## 渲染回归

在项目根目录执行以下命令。完整复验需要 macOS 字体环境和 Poppler 的 `pdftotext`、`pdffonts`。缺少这两个工具时会跳过相应的独立文本和字体检查。应用日常导出无需 Poppler。

```sh
cargo test --locked -p scidraw-rendering -- --nocapture
cargo clippy --locked -p scidraw-rendering --all-targets -- -D warnings
```

### 历史记录 · 0.4.0 渲染对照

2026-12-19，Apple Silicon、macOS 27.0.1，[9 项集成测试](../crates/rendering/tests/export.rs)及 Clippy 检查通过。测试从 [0.3.0 接力场景](../crates/rendering/tests/fixtures/handoff.scene.json)直接调用 Rust 渲染模块，隔离了画布交互和文档展开造成的差异。对照文件保留在下方的历史记录中。

| 检查 | 本机结果 |
| --- | --- |
| SVG | 全文逐行一致。另测确定性编号、文字转义和贝塞尔曲线指令。 |
| PDF | `pdftotext -bbox` 取得的 26 段文本内容及边界坐标一致，坐标最大偏差 0 mm。另测中英混排、斜体、上下标和字体嵌入。 |
| PNG | 300 ppi、1843 × 1134 px。使用本机完整字体环境时，解码后 8,359,848 个 RGBA 通道值全部一致。另测 600 ppi 的尺寸和透明底输出。 |

以上是同一组输入和字体环境下的结果。在受限字体环境中，文字边缘的栅格化可能变化。本机沙盒内将 Rust 输出和原实窗参考图比较，约 0.42% 的通道值有差异。在同一沙盒内分别运行两版渲染器，所得 PNG 文件完全相同。测试允许不同环境下低于 1% 的通道差异和小于 0.1 mm 的 PDF 文字坐标偏差。

## 历史记录 · 0.3.0 真实输出

当时的 Rust 工作区先核对修订并从同一文档生成场景，再调用 Swift 封装的 macOS 绘制与排版服务。文件由 Rust 原子保存。五个历史样例均已通过另存、重开和三种导出。

[同一接力场景的 Swift 对照 PDF](verification/handoff.pdf) 是一页 442.205 × 272.126 pt 的矢量图。经 Poppler 核验，共 7 个嵌入字体子集，未发现图像对象。可提取「较早 15 项」「最近 10 项」及英文副标题。[SVG](verification/tauri/handoff.svg) 为 156 × 96 mm，[PNG](verification/tauri/handoff.png) 为 1843 × 1134 px、300 ppi。

## 历史记录 · 0.2.0 原生绘制验证

2026-12-19，Apple Silicon，macOS 27.0.1，Swift 6.4.4，Xcode 27.3。当时分别执行了[原生渲染测试](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Tests/SciDrawCoreTests/RenderTests.swift)和[文档服务测试](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Tests/document.test.cjs)。当前验证方式见[渲染回归](#渲染回归)。

渲染测试 7 项通过。用 PDFKit 检查页数、介质框、可选择文字与混排提取，包含“采样区间示意  Study α − β”“目标段长  N = 25”和粗斜体“xᵢ² + yᵢ² ≤ 10”。其他测试覆盖 SVG 字符转义与确定性编号、PNG 像素与透明度、预检位置、路径规范化，以及无效图元、缺字和超限拒绝。

文档服务测试在 Node VM 中执行 `geometry.js` 与 `document.js`，以回调替代原生预检与恢复写入。该组测试负责验证场景对象、修改结果和授权逻辑。进程间通信和实际磁盘保存需由宿主集成测试另行验证。

### 156 × 96 mm 默认示意图

通过文档服务初始化示意图，取 `scene` 交给 `FigureRenderer` 三次，预检返回空数组。使用 Poppler 26.07.0、librsvg 2.62.3 与系统 sips 独立核对。下面的命令假定已将三个文件命名为 `sample` 并进入同一输出目录。额外工具只用于复验。

```sh
pdfinfo sample.pdf
pdffonts sample.pdf
pdfimages -list sample.pdf
pdftotext -layout sample.pdf -
pdftoppm -r 180 -png -singlefile sample.pdf pdfview
rsvg-convert --dpi-x 180 --dpi-y 180 --output svgview.png sample.svg
sips --getProperty pixelWidth --getProperty pixelHeight --getProperty dpiHeight sample.png
```

| 实测项 | 结果 |
| --- | --- |
| PDF | 1 页，442.205 × 272.126 pt，0 个图像对象。7 个字体子集均嵌入，包含 PingFang SC 的三种字重及 Helvetica Neue 的常规、中等、粗体和斜体。 |
| 文本提取 | 正确提取“多起点预测的共享区间”“Multi-origin forecasting”“目标段长 N = 25”“S1 / 25 + S2 / 25”。 |
| SVG 与 PDF | 180 dpi 独立查看时均为 1106 × 681 px。目检矩阵、箭头、13 浅 12 深的采样带及括线位置一致。不同查看器的中文字间距略有差异。 |
| PNG | 3685 × 2268 px，600 ppi。另以 25.4 mm 方形测试图核对 300 ppi 的左上原点与透明背景。 |

## 暂未覆盖

任意宏包、字体授权与嵌入策略、字体替代审批、特定期刊规则库、图元间遮挡、跨机字体一致性、灰度打印和实际 LaTeX 排版仍需验证。SVG 保留文本，查看端需要可用字体。PDF 中分开定位的上下标可被提取成多行，原公式源应从工程读取。当前样例的输出检查只证明已测图形和文字的导出结果。
