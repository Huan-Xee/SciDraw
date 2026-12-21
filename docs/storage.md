# 工程、地学示例包与恢复 · 1.6.0

## 图形、比例锁和外观

工程保留 v1 结构。节点的 `frameMm` 是变换前的毫米坐标。旋转 `rotationDeg` 范围为 −360° 到 360°。可选字段 `skewDeg`、`flipX`、`flipY` 控制水平倾斜和翻转。省略 `lockAspect` 时，编辑器按图形类别选择默认值。显式设为 `true` 或 `false` 只改变之后的缩放行为，打开图稿时保持现有尺寸。Shift 临时切换比例不会写入这个字段。

外观保存在 `overrides` 中。可选字段包括 0 到 1 的 `opacity`、以毫米计的 `radiusMm`、含结束色和角度的 `gradient`，以及含颜色、不透明度和毫米偏移的 `shadow`。首次编辑兼容轮廓的顶点后，对象变为 `core.vector`，保留标识和连线，可撤销。模板含这些新属性或非零旋转时，`minAppVersion` 至少为 `1.6.0`。跨旧版本交换请保留原稿。

快捷键、浮动工具栏开关及其余本机偏好均不写入图稿。重复命令只在当前编辑会话中有效。

## 数据图表和照片

[四画板示例](../resources/examples/science.scidraw)含模拟数据和照片。`core.chart` 在 `params` 中保留数据副本、横轴和数值列映射、图表类型与显示选项。工作簿路径、其他工作表和宏都不随工程保存。选择「保存未绘制的列」后，当前表的所有列都将进入工程。含图表的插件模板也会携带这些数据，并要求应用版本至少为 1.4.0。发布模板前应检查内容。

`core.photo` 把原图尺寸、嵌入尺寸、标定、放大区域、箭头和图像摘要写入文档。单帧 sRGB PNG 保存在 `media/<摘要>.png`，同一图像在多个画板使用时只保存一份。打开时校验文件、引用、尺寸和内容摘要。单张限制 6 MiB 和 4,096 像素长边。解码时按各引用展开的 Base64 字节合计最多 32 MiB。照片与插件快照合计最多占 996 个资源条目，另受文件和总容量限制。请留存实验原图。通过原生工程分享照片，插件制包会提示移除该对象。

工程仍采用 v1。可选字段包括 `params.tex`、`core.vector` 路径参数和 `printScale`。导入以新画板提交，模板以新的对象标识插入当前画板。无代码制包将选区、内部连线、完整组和相关快照封装成 `scidraw.fragment` 模板，并写入版本要求。单个选区模板上限为 1 MiB。使用旧版软件时请保留原稿。

## 本地历史版本

打开「文件 → 历史版本」可为当前工程命名留档，或预览历史版本的各个画板。恢复会先保留当前内容，再替换整个工程，支持撤销。确认结果后再保存到磁盘。遇到损坏的自动恢复记录，应用会单独保留 `Recovery-damaged-*.json`，可在副本上排查。

[版本存储](../apps/desktop/src-tauri/src/versions.rs)将完整工程按工程标识保存在 `~/Library/Application Support/SciDraw/Versions`。每个工程保留至多 30 个自动版本，自动版本合计不超过 256 MiB。手动命名的版本不会自动清理。迁移到新电脑时，若需保留历史，需同时复制此目录和工程文件。

组合图使用普通画板、图形和组。布尔运算结果使用 `core.vector`。图形的 `overrides.strokePt` 和连线的 `strokePt` 是可选的磅值，未设置时沿用原有线宽。包含自定义线宽的选区模板要求 SciDraw 1.0.0 或更高版本。

## 标注语言与兼容性

从构建 18 起，界面语言保存在 macOS 偏好设置中。切换界面不会改写工程。仅内置 `core.strip` 支持可选字段 `params.labelLocale`，可用值为 `zh-CN`、`zh-Hant`、`en`、`fr`、`ja`、`de`、`es`。缺省时按旧格式绘制简体中文标注。将标注改回简体中文时，编辑器移除该字段。插件组件和分离快照仍只接受原有的采样参数。

构建 17 严格检查参数名，含新字段的采样带需要构建 18 或更高版本。给旧版用户发送工程时，可先另存独立副本，将副本中各画板上采样带的标注语言改回简体中文并保存。

含 `labelLocale` 的采样带制作为插件模板时，SciDraw 会把 `minAppVersion` 设为 `1.5.0`。导入时会拒绝声明更低版本的此类模板。没有该字段的旧采样带和第三方插件继续沿用原来的参数规则。

## 允许外部工具保存与导出

权限与当前配对绑定，目录句柄、路径和授权信息都不写入工程。保存已绑定的工程会核对原件内容，另存到其他位置后需要重新配对。首次保存和导出只接受单个文件名，不能传入路径、隐藏文件名或上级目录。新文件写入时会检查同名冲突。可在[桥接指南](bridge.md)中查看示例。

## 画板、编组和参考线

普通单画板保持原有的 v1 表示。重命名或新增画板后，`pages` 数组按显示顺序保存标识与名称。当前画板由顶层 `boards[0].id` 指定，其对象仍在顶层。其他画板的 `content` 各自包含画板尺寸、对象、连接和绘制顺序。`groups` 描述编组树，`guides` 仅记录轴向和毫米数。复制会重新分配标识并更新端口、内部连线、嵌套组与快照引用。

宿主保存、自动恢复和打开时处理全部画板，加载前会校验非当前画板、重复标识、循环编组和参考线边界。不含照片的工程最多容纳 996 个插件快照。单画板和多画板使用相同的提交前检查。「保存独立副本」保留所有画板，分配新编号、从修订 0 开始，原稿历史与未保存记录保持不变。不能完成检查点写入时拒绝提交，保留原恢复记录。0.4 不支持这些新增字段，需与旧版交换时保留原始文件。

## 动手验证

1. 打开“插件 → 管理本地插件”，选择 [geology.scidrawpack](../resources/examples/geology.scidrawpack)。确认作者 Example、许可 LicenseRef-Demo 和 3 项资源后安装。示例许可仅涵盖本地开发、内部测试和样例工程交换。
2. 在空白板上搜索“采样”，插入“地层与采样区间”。原模板为 156 × 48 mm。地层右侧端口与采样带左侧端口相距 22 mm。采样带宽 75 mm，共 25 格，每格实际宽 2.7 mm。
3. 保存工程后卸载“地学插图示例”，关闭图稿并重新打开。两项图形与端口仍在，能导出 SVG 和编辑独立文字。参数编辑需要重装同一内容摘要的插件。重装后把高亮数调至 10，首个深色格的零基序号为 15。再尝试把总格数调至 8，应拒绝。撤销一次恢复 25 格、末 12 格高亮。
4. 尝试安装 [geology-invalid.scidrawpack](../resources/examples/geology-invalid.scidrawpack)。它使用相同素材，声明了不支持的 network 权限。预期校验失败，原插件保持可用。

[示例源文件](../resources/examples/geology) 与说明书第 16 章逐字节一致。压缩包包括这五个源文件和生成的 checksums.json。对每个原始条目计算 SHA-256，按 ASCII 路径升序拼接小写十六进制摘要、两个空格、路径和换行符 LF，再计算 SHA-256，得到下列内容摘要。

```text
b8594ffbbc1487f43571c8757ef88bc5c5f82547a714f792f22e4ebf9e438352
```

此摘要用于匹配资源版本。作者身份和许可证需要人工核实。

## 文件结构与安全边界

| 位置 | 实现与范围 |
| --- | --- |
| [归档层](../crates/archive/src/lib.rs) | 工程和包共用 ZIP32 内存读写。支持无压缩与 Deflate，校验本地头、中央目录、区间、实际展开长度、CRC 和 SHA-256 清单。限制压缩包 32 MiB、展开总量 128 MiB、每项 8 MiB、文件 1000 个、路径 160 个 ASCII 字符、目录最多 8 级。 |
| [文件读写](../crates/storage/src/lib.rs) | 限制 JSON 为 UTF-8 对象，检查重复键和嵌套深度。先写同目录随机文件，同步并关闭，再替换目标。新建时使用互斥创建。更新时校验原文件摘要，核对读取期间的文件标识、长度及修改时间。 |
| [插件解析](../crates/packages/src/lib.rs) | 插件文件自身构成索引。按 包ID@版本 独立安装，内容相同的再次安装保持单份。同版异内容拒绝覆盖。卸载仅移除所选包。启动时只读通过验证的包。 |
| [Rust SVG 解析器](../crates/rendering/src/svg.rs) | 解析与标称毫米尺寸一致的零原点 viewBox。接受矩形和 M、L、H、V、Z 绝对折线路径，纯色或 none。只保留校验后的图元。拒绝外部资源、实体、脚本、属性事件、样式、嵌套组和变换。 |
| [工作区](../apps/desktop/src-tauri/src/workspace.rs) | .scidraw 保存 document.json、styles.json、resources.lock.json、插件实例各自的 snapshots/ 文件和 checksums.json。打开时核对快照、资源锁与引用。选区、外部授权与预览不随工程共享。 |

当前只接受不含扩展字段、文件注释、目录条目、数据描述符和加密的 ZIP 子集。建议使用随附示例及说明书第 16.6 节的打包方式。对于插件，清单和每项声明资源上限各为 1 MiB，LICENSE.txt 上限 256 KiB。清单最多 256 项，声明 API 1、无额外权限，明确允许保存、分享快照与导出。仅支持 count 和 highlight 整数参数、repeatX 矩形规则、左右端高亮、同包 self: 模板和自动连线。单条带最多 100 格，单个插图最多 2000 个图元。更复杂的规则、作者向导、签名、默认版本切换和样式包尚未实现。

工程格式为带可选画板字段的 v1。原件被外部修改时请另存副本或重新加载。应用每次成功提交均已同步恢复数据。首次提交、画板切换、增删对象和大修改写入完整的 `Recovery.json`，其间的移动、改字等小修改只重写 `Recovery.delta`。增量与完整检查点的内容摘要绑定，最多 24 步、256 KiB 或检查点大小的一半，达到上限后合并。两个文件都采用同目录临时文件同步后替换。异常重启时逐步核对修订与对象编号，损坏增量会被隔离并提示退回完整检查点，可能缺少最近的改动。恢复时创建新的文档 ID，手动保存后清除记录。测试模拟在另一套新建文档服务中恢复记录，尚未实测物理掉电、磁盘写满及多个外部进程同时替换同一文件。迁移未保存工作时请同时保留完整检查点与增量文件。

## 旧版文件与本机数据

SciDraw 使用 `~/Library/Application Support/SciDraw/`，恢复记录位于 `Rust/Recovery.json`，已安装插件位于 `Packs/`。旧目录保留原样。

- 通过 Finder 或「文件 → 打开」读取旧版 v1 工程。仅转换格式标识，保留图稿文字、图元、资源摘要和锁定状态。首次按 ⌘S 需要选择新文件名，生成 `.scidraw`。使用原有工作流安装旧插件，校验和确认步骤不变。
- [迁移模块](../apps/desktop/src-tauri/src/legacy.rs)只复制文件名与包标识匹配、通过校验且尚未安装的插件，保持归档字节不变。复制完成后记录标记，已卸载的包不会在下次启动时重新出现。内置论文示例包更新到 1.0.1，可以与 1.0.0 共存。
- [偏好设置](../apps/desktop/src-tauri/src/platform.rs)只补齐新版缺失的设置。恢复稿优先读取当前版本。旧应用退出且相应目录没有活动写入时，可选择从以前的 Rust、Tauri 或 Swift 版本恢复独立副本。请先在旧窗口保存正在编辑的图稿。

## 离线验证

在仓库根目录执行以下命令。离线运行时需要本机已缓存依赖。可选的 Python 校验器使用 jsonschema 4.25.1。桌面应用无 Python 运行时依赖。

```sh
cargo test --locked -p scidraw-archive -p scidraw-storage -p scidraw-packages
cargo test --locked -p scidraw-document -p scidraw-rendering
# 可选的独立格式检查
python3 packages/contracts/verify_storage.py
```

要同时验证桌面端的保存、重开和恢复，请在 Mac 图形会话中运行 [`./Scripts/test.sh`](../Scripts/test.sh)。脚本先构建画布和工作台，再执行 Rust 工作区和隔离实窗测试。具体用例见[迁移对照表](migration.md#回归覆盖)。

[工程](../packages/contracts/document.schema.json)、[快照](../packages/contracts/snapshot.schema.json)、[插件](../packages/contracts/plugin.schema.json) 均使用 JSON Schema 2020-12。插件根模式用于清单，组件和模板使用该文件的 `$defs/component` 和 `$defs/template`。Python 校验通过 5 个合法样例和 37 个反例。可在命令后附加本机生成的 .scidraw 路径，核对归档中的工程和快照。运行时由 Rust 归档、插件和文档服务检查字段及跨对象关系。静态 SVG 通过 Rust 的 quick-xml 解析。

## 历史记录 · 0.2 版原生验证

- [原生测试](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Tests/SciDrawCoreTests/StorageTests.swift) 在 Apple Silicon、macOS 27.0.1、Swift 6.4.4 上通过 8 项。覆盖篡改、错误引用、越界参数、危险 SVG、权限、版本并存和重装、快照再渲染、外部改写和符号链接拒绝。
- [集成检查](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Sources/SciDrawApp/ExtraTests.swift) 在当时调试构建的独立测试目录中运行。它生成 minimal.scidraw、branch.scidraw、geology.scidraw、geology.svg 和 extras.json，覆盖第 7.6 章的进程内预览审批、地学模板与重装、保存冲突、只恢复已提交更改。实际 CLI 和 MCP 接力在同次集成流程的 [窗口测试](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Sources/SciDrawApp/Integration.swift) 中单独执行。
