# SciDraw 文件交换

`import(data, format)` 从 UTF-8 文件生成可编辑画板和转换提示。`format` 支持 `svg`、`drawio`、`xml`、`auto`。返回的 `pages` 依次包含画板的 `id`、`name`、`widthMm`、`heightMm` 和标准画板 `content`，`warnings` 列出需要对照原图检查的转换。

## SVG

- 支持矩形、圆和椭圆、直线、折线、多边形、可编辑文字、嵌套分组、基础样式、内部引用、坐标变换、物理单位和 `viewBox`。
- 支持绝对和相对路径。导入时将椭圆弧转换为三次贝塞尔曲线，保留线段、二次及三次曲线。路径使用本地 `core.vector` 节点，可单独移动、缩放和修改配色。
- 文字按本机字体排版，分段、倾斜和旋转可能简化。渐变、滤镜、虚线、裁切、特殊填充规则等外观可能改变。SVG 中的箭头和连线按图形导入。

## draw.io

- 支持 `mxGraphModel`、单个 `diagram` 和多页 `mxfile`，包括 Base64 与原始 DEFLATE 压缩。默认按每英寸 96 像素转换为毫米。
- 读取常见形状、分组、标签、连线颜色及折点。端点允许绑定时生成原生连线。若折点受阻，先尝试自动布线。缺少可用端口或无法布线时，保留独立矢量路径并提示。富文本转为单行文字，部分图形、旋转、线型和箭头会简化。
- `drawio(doc)` 将各画板导出为未压缩的 draw.io XML。基本对象、编组和连线可在 draw.io 继续编辑。矢量路径以嵌入式 SVG 图像显示，并附带经过校验的路径参数供 SciDraw 回读。复杂科研组件可能转成图块，建议保留原始 `.scidraw` 文件。

## 输入限制与测试

解析在本地进行，不执行脚本、不加载外部文件或网址。拒绝 DTD、处理指令、事件属性、嵌入网页和位图。源文件、压缩画板展开数据和转换结果分别限制为 8 MiB。每个文件最多 128 页，每页最多 1,000 个对象、3,000 条连线，画板最长边为 1,000 mm。单条规范化矢量路径最多 256 KiB。

在工作区运行 `cargo test -p scidraw-interop`。示例文件位于 [example.svg](tests/fixtures/example.svg) 和 [basic.drawio](tests/fixtures/basic.drawio)。
