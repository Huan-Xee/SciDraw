# SciDraw 1.0.0 · 构建 13 验收

2026-12-20 在 Apple Silicon Mac 完成。应用共 21,888,880 字节（21.89 MB），压缩镜像 16,788,431 字节（16.79 MB）。[构建与安装日志](verification/build13/build.log)记录镜像校验和冷启动。从只读镜像取出应用，核对全部文件、签名和示例画板标题。使用本机临时签名，未公证。

### 迁移和兼容性

- 从 Git 提交候选文件提取干净副本，运行 `./Scripts/test.sh`。严格 TypeScript、格式检查、Clippy 和 165 项 Rust 测试通过。另有 5 项桌面前端测试、80 项 Node 测试和 21 项 WASM 对齐与网格测试。以发布模式复测文档、桌面、画布、渲染、插件和存储共 135 项。[回归日志](verification/build13/regression.log)
- 独立窗口覆盖日常编辑、CLI/MCP 接力、多画板、科研排版和组合图。每轮均保存重开并导出三种文件。与迁移前同机跑出的五组结果相比，SVG 和 PNG 逐字节一致。PDF 按 144 ppi 渲染的像素均一致，文本和位置也一致，两个场景没有可提取文字。[逐项对照及文件摘要](verification/build13/outputs.json)
- 旧版 19 项单测按功能迁入 Rust 现有和新增测试。[迁移范围](migration.md)涵盖协议、渲染、存储与插件。三份图标资源与原件逐字节一致，12,751 个矢量图形均通过[白底审计](verification/build13/palette.json)。独立开发工具通过 3 项单测及 1 项 WebKit 集成测试，侧栏导出使用合成数据验证。[工具测试](verification/build13/tools.log)

### 构建 12 和 13 的运行内存

同一台 Apple Silicon Mac（macOS 27.0.1）使用两个发布版打开内置「多起点预测 · 采样区间」，窗口实测 1400 × 861 点。下表为整个应用进程组的物理内存占用中位数，含 SciDraw、WebKit 内容、GPU、网络和系统辅助进程。1 MB 按 1,000,000 字节计算。[逐次读数与分进程统计](verification/build13/memory.json)

| 场景 | 构建 12 | 构建 13 | 降幅 |
| --- | ---: | ---: | ---: |
| 打开示例，不编辑 | 144.09 MB | 141.65 MB | 2.44 MB（1.69%） |
| 连续切换选区 | 217.61 MB | 213.90 MB | 3.71 MB（1.71%） |

每个场景交替启动两个版本，每版两轮，每轮使用新工作区。用 `footprint --noCategories -f bytes` 读取应用进程组中各进程的 `phys_footprint`，按采样时刻求和，再计算中位数。各进程的中位数单独计算。

- 打开示例后，在第 5、12、22、32 秒采样，每版共 8 次。构建 13 有一次 GPU 进程升到 62.39 MB，使总占用短时达到 196.69 MB。此读数计入统计。
- 在另一组窗口中，通过 macOS 辅助功能在图层面板交替选择图题和英文副题，每轮选择 24 次，间隔 360 毫秒。每次核对属性栏文字，每 4 次选择采样一次，每版共 12 次。停止操作 5 秒后，构建 13 两轮分别为 144.43 MB、137.19 MB，单独记录。
- 切换选区时，WebKit 内容进程从 104.61 MB 降到 100.85 MB，GPU 进程从 63.84 MB 升到 64.30 MB。GPU 进程占用不等于独立显存。默认示例的内存差异较小，不能据此推算大图稿、公式或导出时的峰值。

### 选区更新与 GPU 评估

[基准](verification/build13/benchmark.log)使用同一份发布模式 WASM、300 个图形和 285 条连线，预热 5 帧、采样 60 帧。这里统计调用、投影、计算与序列化，未测屏幕帧率。

| 操作 | 中位耗时 | P95 | 最后一帧返回数据 |
| --- | ---: | ---: | ---: |
| 单选时完整重绘 | 2.436 ms | 2.533 ms | 245,572 B |
| 单选时增量更新 | 0.016 ms | 0.026 ms | 985 B |
| 拖动增量预览 | 0.402 ms | 0.444 ms | 1,482 B |

[DOM 回归](../Tests/scene-wasm.test.cjs)对照完整 SVG、选区边界与节点身份，覆盖缩放、端口、手工折点、锁定和预览失效。实窗测试同时核对选中采样带后原图元仍在。

[独立 Metal 探针](../Scripts/metal-probe.rs)在 Apple M5 上离屏画 300 个矩形与 285 条连线。2560 × 1600 的 BGRA8 共享纹理占 16,646,144 B，另需 16,384,000 B 的全帧读回缓冲，读回中位耗时 1.714 ms。该探针不含文字、真实路径、WebKit 合成和显示，不能与上表直接比较。此版保留 SVG 增量绘制，避免加入逐帧回读的额外开销。[测量结果](verification/build13/metal.log)

在 macOS 上从仓库根目录复测，可执行以下命令。Metal 探针独立于正式应用。

~~~sh
./Scripts/test.sh
node --experimental-strip-types Scripts/benchmark-canvas.cjs
cargo test --release --locked -p scidraw-document -p scidraw-desktop -p scidraw-canvas -p scidraw-rendering -p scidraw-packages -p scidraw-storage
out=$(mktemp -d)
rustc --edition 2021 -O Scripts/metal-probe.rs -o "$out/probe"
"$out/probe"
~~~

## 历史记录 · SciDraw 1.0.0 构建 12

2026-12-20 在 Apple Silicon Mac 上完成构建 12。应用文件合计 21,921,728 字节（21.92 MB），本地构建的安装镜像 16,825,665 字节（16.83 MB）。[构建记录](verification/v10/build.log) · [镜像校验](verification/v10/package.log) · [安装测试](verification/v10/smoke.log)

### 编辑和稳定性

- [完整测试](verification/v10/tests.log)通过 159 项 Rust 测试、6 项前端工作台测试、77 项 Node 测试、21 项 WASM 对齐与网格测试及 19 项 Swift 对照测试。另有 27 项文档和协议用例，格式检查和严格 Clippy 通过。[发布模式复测](verification/v10/release.log)通过 85 项，包含 6 项历史版本测试、5 项组合图测试及 6 份历史参考工程。
- 五轮隔离 WebKit 实窗执行常规编辑、CLI 与 MCP 接力、多画板、论文工具及新版工作流。每轮完成原生工程保存重开并比较内容，再导出 PDF、SVG 和 PNG。新版流程覆盖设置外观、格式刷点击、四种运算预览、布尔相减后撤销重做、选区与画板组合、手动命名、跨页预览、历史恢复和撤销恢复。测试最小窗口为 830 × 560。
- [格式刷](verification/v10/brush.png)处理字号、字重、配色与实际印刷线宽。自定义线宽同时进入 Rust 和 WASM 渲染、draw.io 交换及模板最低版本判断。[几何运算](verification/v10/boolean.png)校验面积、孔洞、层序、锁定、连接和空结果，失败保持已有图形。
- [历史版本](verification/v10/versions.png)验证保存去重、命名版本保留、首次覆盖旧稿、跨页重放、文件损坏、过期请求与工程隔离。恢复不会立即覆盖磁盘上的工程。无效恢复记录单独保留。
- 初次并发回归出现 CLI 离线检查意外返回在线。将临时测试实例名从时间戳改为进程号和原子序号，保持断言，四个并发用例[连续五轮通过](verification/v10/repeat-bridge.log)，再运行完整测试通过。产品的通信协议和端点保持不变。
- [性能测试](verification/v10/benchmark.log)在 300 个图元和 285 条连线的样例中预热 5 帧、测量 60 帧。增量计算中位 0.415 ms，P95 为 0.461 ms。包含 WASM 桥接和序列化，未计入浏览器排版和绘制。

### 工程兼容性和安装

[历史工程回归](../crates/document/tests/legacy_projects.rs)覆盖 6 份历史参考工程的 8 张画板，含 45 个图形、11 条连线、4 个插件快照。未安装插件时可重新打开，重存前后逐页 SVG 和 300 ppi PNG 一致，并能编辑、撤销。早期扩展名另有合成迁移用例。

[回归输出对比](verification/v10/compatibility.json)核对旧版接力、0.6 多画板和 0.8 论文样例。SVG 和 PNG 均逐字节相同。接力和论文样例 PDF 分别有 26 和 6 段文字，内容和坐标一致。多画板样例的活动页无可提取文字。

[三画板示例](verification/v10/composition.scidraw)保存于修订 12，当前[组合图](verification/v10/final.png)含 12 个图形、1 条连线、2 个组。[PDF](verification/v10/composition.pdf) · [SVG](verification/v10/composition.svg) · [PNG](verification/v10/composition.png)

用独立用户目录验证从只读镜像复制的应用。签名严格检查通过，应用内容与构建产物一致，能冷启动打开示例和显示科研菜单。此版本使用本机临时签名，未使用 Developer ID 签名、未公证，安装镜像仅用于本机验收。没有逐一实测其他系统、全部第三方插件和真实大模型。

---

## 历史记录 · SciDraw 0.8.0 期刊排版与科研工具验收

2026-12-19 在本机 Apple Silicon Mac 上验证构建 11。v0.7 的排版、投稿功能和 v0.8 的文件交换、模板及论文绘图合并发布。应用共 21,598,129 字节，约 21.60 MB（20.60 MiB）。含命令行工具、MathJax、示例与许可，通过本机临时签名和严格校验。使用独立的临时用户目录验证签名应用冷启动，直接打开多画板示例并核对「科研」菜单与未修改状态。[构建日志](verification/v08/build.log)

## 验证结果

- [完整测试](verification/v08/tests.log)通过 126 项 Rust 测试、6 项桌面前端测试、76 项 Node 测试、21 项 WebAssembly 对齐及网格测试和 19 项历史 Swift 测试。协议与文档另运行 27 项对照测试。严格 Clippy、格式和契约检查通过。[发布模式复测](verification/v08/release.log)通过 54 项，涵盖多画板、编组和排版、复杂公式、出版缩放、场景、文件交换、自制模板及矢量和位图导出。
- 四组隔离的 Tauri 实窗分别执行原有编辑操作、CLI 与 MCP 接力、多画板排版和[科研工具](verification/v08/studio.png)。每组保存后重开并比较完整工程，导出 SVG、PDF 和 PNG。接力样例的 SVG、PNG 与旧版逐字节一致，PDF 经 `pdftotext -bbox` 比较，26 段文字及坐标一致。新面板在最小 830 × 560 窗口验证操作按钮可达。
- [期刊尺寸](verification/v08/journal.png)验证 156 mm 缩至 85 mm 后可撤销，8 pt 字按比例约为 4.36 pt。[投稿检查](verification/v08/proof.png)从实际内存 PDF 读取字体资源。覆盖 PNG 分辨率、SVG 字体警告、公式路径单独计数及对象定位。[配色](verification/v08/colors.png)在副本上预览后批量修改，跳过样式锁与插件快照。
- [导入](verification/v08/import.png)后可编辑路径颜色和文字，整次导入可撤销。另测多页、压缩、编组及手工折点。[选区制包](verification/v08/pack.png)经过本地安装、两次插入、独立编辑、撤销及卸载保留快照测试。
- [论文绘图](verification/v08/diagram.png)已验证提取 PDF 文字层、离线解析方法步骤、结构 JSON 校验和分支合流。用本地模拟服务测通请求与响应，未接入真实大模型评估论文理解效果。离线提取只按明确的编号、顺序词和模块列表处理。未将论文发送给外部服务。
- [公式编辑器](verification/v08/tex.png)在 WebKit 载入本地 MathJax，生成公式后插入画板并导出。数学命令覆盖矩阵、多行、积分、分段与上下标。中文字符保留系统文字。动态宏、外部文件及任意宏包不支持。
- [300 图元、285 条边的拖动测试](verification/v08/benchmark.log)采样 60 帧，增量更新中位 0.425 ms，P95 为 0.536 ms。包含序列化及桥接计算，未计入浏览器布局与绘制。

## 可复核的样例

[两画板工程](verification/v08/publication.scidraw)在修订 18 保存。[当前画板](verification/v08/result.png)有 5 个模型节点、5 条连线和 1 个可继续编辑的公式。[PDF](verification/v08/publication.pdf)为 473.386 × 164.409 pt，苹方字体子集已嵌入。[SVG](verification/v08/publication.svg)标称 167 × 58 mm，[PNG](verification/v08/publication.png)在 300 ppi 下为 1972 × 685 像素。[draw.io 文件](verification/v08/publication.drawio)由本机转换器复读，两张画板均保留。

系统文件选择面板、第三方 draw.io 客户端的显示和所有外部插件未逐项实测。复杂科研组件和特殊效果可能简化，详见[格式说明](../crates/interop/README.md)。请保留原生工程。软件的本机签名未做 Developer ID 公证。

---

## 历史记录 · SciDraw 0.6.0 画布、多画板和排版验收

2026-12-19 在 Apple Silicon Mac 上验证构建 10。v0.5 的性能改进和 v0.6 的编辑功能合并发布。应用文件合计 19,405,471 字节，含命令行工具、两份示例包、图标和许可。已通过本机临时签名校验。[构建记录](verification/v06/build.log)

## 编辑与兼容性

- [桌面验收](verification/v06/tests.log)通过 89 项 Rust 测试、3 项工作台测试、73 项 Node 测试、21 项 WebAssembly 对齐与网格测试和 19 项 Swift 测试。Rust 另调用 27 项协议和文档对照测试。三轮独立桌面验收分别覆盖手工操作、CLI 与 MCP 接力、多画板工作流。[发布模式下的 22 项复测](verification/v06/release.log)覆盖编组与排列、多画板与撤销、场景、12,751 个图库图形和 36 个公式。
- [多画板工程](verification/v06/artboards.scidraw)共两张画板，29 次修订。测试通过新增、重命名、排序、复制、删除与撤销，切页不增加修订号。保存重开后逐字段一致。当前画板含一个编组、三个图形及两条参考线。导出 [PDF](verification/v06/artboards.pdf)、[SVG](verification/v06/artboards.svg) 和 [PNG](verification/v06/artboards.png) 均只含这张 180 × 120 mm 画板，300 ppi 位图为 2126 × 1417 像素。参考线只用于编辑。
- [画板管理](verification/v06/pages.png)、[编组与排版](verification/v06/arrange.png)、[参考线](verification/v06/guides.png)、[1280 像素窗口](verification/v06/window-1280.png)与[窄窗口](verification/v06/window-900.png)均来自独立实窗。测试还覆盖最小宽度 830 和切换布局的 1121 像素宽度，检查了参考线与图形重合时的点击目标。
- 修复了 Finder 在工作台初始化前发出的打开请求可能丢失的问题。发布版在两个全新的临时工作区分别冷启动，通过窗口路径确认每次都直接打开指定多画板工程。
- 旧版接力样例与新导出的 SVG、PNG 逐字节一致，PDF 经 `pdftotext -bbox` 比较，26 段文字与坐标完全相同。覆盖论文插件提示词、插件卸载后的快照、图形搜索与收藏、旧工程打开、保存、冲突保护和恢复。系统文件面板手动选择、所有第三方插件和其他系统版本未逐一测试。

## 性能与资源占用

[内存采样](verification/v06/memory.json)采用独立工作区的默认示例。每版启动两次，分别在第 5、12、22、32 秒用 `footprint --noCategories -f bytes` 取样。下表各行是 8 次测量的中位数，含辅助进程的总计根据 macOS 进程组成员重新测量。单位为十进制 MB。

| 进程 | 0.4.0 构建 9 | 0.6.0 构建 10 |
| --- | ---: | ---: |
| WebKit 内容与画布 | 79.90 | 75.74 |
| Rust 宿主 | 36.80 | 33.30 |
| WebKit GPU | 14.62 | 14.45 |
| WebKit 网络 | 5.15 | 5.18 |
| 四个主要进程合计 | 135.94 | 127.89 |
| 包含同期辅助进程 | 143.91 | 135.95 |

辅助服务是否驻留受系统影响。以上是空闲示例的结果，复杂图稿、搜索和高分辨率导出可能增加内存。实际下降集中在宿主与 WebKit 内容进程，GPU 的差异很小。

[拖动基准](verification/v06/performance.txt)由 `node Scripts/benchmark-canvas.cjs` 生成。300 个图形、285 条边，启用智能吸附，预热 5 帧，采样 60 帧。相同输入的整帧与增量预览计算耗时中位数分别为 2.619 和 0.401 ms，末帧 JSON 从 245,704 降至 1,482 字节。这个测试包括 Rust/WASM 计算、序列化和桥接，未计入 WebKit 排版和屏幕绘制。实窗另检查了拖动过程中图形和子路径的 DOM 对象复用。

两套构建共用一份图库，合并了 18,912,528 字节的重复数据。开发依赖可由锁文件恢复，已在本机用离线安装重跑完整测试。构建产物和开发依赖可在测试后清理，发布应用可独立运行。

# 历史记录 · SciDraw 0.4.0

## SciDraw 改名与兼容性 · 构建 9

2026-12-19 在 Apple Silicon Mac 上构建并验证 `SciDraw.app`，包标识为 `local.scidraw.editor.rust`，包含命令行程序和两个示例插件。应用文件合计 19,090,830 字节，已通过本机代码签名检查。

- [自动化测试](verification/rust/tests.log)通过 66 项 Rust 测试、3 项工作台测试、65 项 Node 测试、21 项 WebAssembly 对齐测试、19 项 Swift 对照测试和两轮隔离实窗验收。[发布配置](verification/rust/release.log)另行复核工程场景、图库与公式。
- 原版与新版各 9 个工程均完成打开、保存和回读。迁移测试覆盖旧版工程另存、自动恢复、已安装插件、卸载后重启、偏好继承和旧工具名称。旧配置中的 MCP 程序路径需要重新复制。
- [接力记录](verification/rust/handoff.json)覆盖 CLI 与 MCP。改名后的 SVG 与 PNG 和改名前逐字节相同，PDF 的 26 段文字及边界位置一致。对照版重新导出的 PDF 也已核对文字与位置。
- 当前实窗截图涵盖 [1280 × 800](verification/rust/window-1280.png)、[900 × 620](verification/rust/window-900.png)、[等距拖动](verification/rust/snap.png)、[网格选项](verification/rust/grid.png)、[组件库](verification/rust/library.png)和[论文提示词](verification/rust/prompt.png)。

以下为历史版本记录。旧版原始日志、截图和安装包保存在改名前的备份。当前项目中的截图和对照版导出文件由改名后的实窗测试生成。文件面板的人工选择、第三方 MCP 客户端及全部第三方插件未逐一验证。

## 运行内存优化 · 构建 8

2026-12-19 在同一台 Apple Silicon Mac 上比较 0.4.0 的构建 7 与构建 8。两者各独立启动两次，使用临时工作目录、默认示例、相同的窗口设置和显示倍率。每次启动后第 5、12、22、32、45 秒用 macOS `footprint --noCategories -f bytes` 采集主程序及同期启动的 WebKit 内容、GPU、网络进程。每个版本取 10 次采样的中位数。总计使用工具的每次汇总值单独取中位数，因而和各行中位数之和可能有小幅差异。

| 系统进程 | 构建 7 (MiB) | 构建 8 (MiB) | 降幅 |
| --- | ---: | ---: | ---: |
| WebKit 内容与画布 | 132.14 | 77.04 | 41.7% |
| WebKit GPU | 19.02 | 14.07 | 26.1% |
| Rust 主程序 | 54.01 | 38.02 | 29.6% |
| WebKit 网络 | 5.86 | 4.94 | 15.6% |
| **应用合计** | **211.25** | **133.83** | **36.6%** |

[逐次采样和程序摘要](verification/rust/memory.json)中的 `RustHost` 为主程序。数值取自改名前的构建 7 和 8。

默认示例在这十次采样中的总占用为 133.14 至 141.91 MiB。该结果只代表本机短时采样，涉及的 GPU 数字为进程占用。窗口前后台状态、系统合成缓冲、图稿复杂度和高分辨率导出均会影响实际占用。此次没有降低渲染精度或缩小窗口。保留全部 12,759 个组件，应用包所有文件合计 19,105,829 字节，WebAssembly 为 2,510,624 字节。

### 功能验证

- 61 项 Rust 测试、3 项桌面前端测试、64 项 Node 测试、21 项 WebAssembly 对齐测试和 19 项旧版 Swift 对照测试通过。发布配置另跑了 4 项旧工程与图库对照测试。
- [图库测试](../Tests/stencils-wasm.test.cjs)逐项核对 12,751 条扩展图库索引、名称、分类、原始次序和多组检索排名，并分批载入和释放路径。另有 8 个基础组件。移动、调整尺寸和折点预览与原逻辑对照通过。
- 两轮隔离调试窗口验证缩略图离屏释放与重载、撤销重做后路径和选中控制柄、标尺、网格、智能对齐、提示词、插件、保存与重开、CLI 和 MCP 接力。为避免外部按键改变选区，测试窗口改为后台运行。正式版继续使用正常的窗口焦点行为。
- 接力样图的 SVG 和 300 ppi PNG 与历史基准逐字节一致。PDF 经 `pdftotext -bbox` 提取的 26 段文字和边界坐标完全相同。应用标识、CLI 帮助、资源、插件目录和工程格式保持不变。应用包在原路径通过签名校验。

## 体积优化 · 构建 7

2026-12-19 用相同口径统计整个 macOS 应用包的常规文件，包括签名、CLI、图标、示例插件包和许可。0.4.0 从 37,936,197 字节降至 23,800,293 字节（23.80 MB / 22.70 MiB），缩小 37.26%。版本号、应用标识、工程格式、命令行入口和插件目录均保持不变。

[构建脚本](../crates/geometry/build.rs)把原生图库按条目压缩，从 19,004,909 字节降到 8,544,200 字节。[图库加载器](../crates/geometry/src/library.rs)按需解压，使用原始精度。WebAssembly 继续由 Tauri 压缩。Release 构建采用 ThinLTO，并移除符号表。

优化后测试记录含 58 项 Rust 测试与两轮隔离实窗验收。新增逐条解压、顺序和原始字节校验。另用发布配置运行旧工程场景和全套图库、公式对照。新旧应用包的 Resources 目录和 CLI 帮助内容一致。实窗接力输出与下方构建 6 的 SVG、PNG 逐字节相同，PDF 的 26 段文字和边界坐标一致。构建 7 在原路径复核了签名与 CLI，图形操作在隔离调试窗口内完成。

## 初次迁移 · 构建 6

构建 6 在 Apple Silicon、macOS 27.0.1 首次完成 Rust 迁移，核对了启动路径、示例图标题和原生菜单。发布包通过本机临时签名验证。桌面可执行文件直接链接 Core Text、Core Graphics、ImageIO、WebKit 和 AppKit。原有 Swift 适配和 JavaScriptCore 几何桥接已移除。工作台的界面和事件代码保留在 WebView 中，调用本地 Rust WebAssembly。

| 检查范围 | 本机结果 |
| --- | --- |
| 编译与用例 | TypeScript、rustfmt 与 Clippy 严格检查通过。Cargo 的 57 项测试全部通过，其中两项复用了原有的 22 个文档和 4 个组件用例。另通过 3 项前端测试、59 项 Node 测试、21 项 Rust WebAssembly 对齐测试和可选的 19 项 Swift 旧版对照。 |
| 组件与公式 | [全量对照](../crates/geometry/tests/parity.rs)逐项比较 12,751 个图库条目的元数据、缩略图与绘制图元。另对 8 个基础组件各测 4 种字号，并检查 4 个公式。合计保留 12,759 项默认组件。 |
| 旧工程 | [场景对照](../crates/document/tests/scenes.rs)覆盖 minimal、branch、gallery、geology、handoff 五个工程。统一 JSON 数字表示和键顺序后，568 个图元的坐标、顺序、文字、路径与颜色均与基准一致。工作区测试覆盖打开、另存、重开、导出、冲突与恢复。 |
| 交互 | 上述 59 项中含 12 项[画布操作测试](../Tests/canvas-wasm.test.cjs)。另把原有 21 项对齐与网格用例重新交给真实 WebAssembly 执行。实窗测试覆盖参数编辑、折点、拖动、智能对齐和网格独立开关、等距吸附、Option 暂停、标尺、撤销与重做。 |
| 插件 | 实窗验证搜索、翻页、收藏、最近使用、提示词复制、示例安装、模板插入和卸载。[卸载后工程](verification/rust/paper-template.scidraw)保留快照。独立校验器已复核本轮保存的两个新工程。 |
| 外部 Agent | [接力工程](verification/rust/handoff.scidraw)经过 CLI 提交与重发、窗口撤销、最小化后 MCP 修改、手工移动折点和过期请求拒绝。保存后重开与内存文档相同，修订 6，采样带保留 15 浅、10 深。 |

### 实窗导出与 0.3.0 对照

同一台 Mac、同一份接力样图，在两轮隔离的调试窗口测试中分别完成保存、重开和三种导出。以下结果来自第二轮的最终文件。

| 产物 | 结果 |
| --- | --- |
| [SVG](verification/rust/handoff.svg) | 与[旧版 SVG](verification/tauri/handoff.svg)逐字节相同。 |
| [PNG](verification/rust/handoff.png) | 300 ppi，1843 × 1134，文件与[旧版 PNG](verification/tauri/handoff.png)逐字节相同。逐像素比较 RGBA 四个通道，最大差值均为 0。 |
| [PDF](verification/rust/handoff.pdf) | 与[Swift 对照 PDF](verification/handoff.pdf)文件字节不同。`pdftotext -bbox` 提取的 26 段文字与各段的边界坐标完全一致。`pdffonts` 检出 7 个已嵌入的字体子集，`pdfimages -list` 未检出位图。 |

自动化操作在调试窗口中派发指针事件，使用独立的工作区、剪贴板和通信实例。发布版另外验证启动与菜单。尚未逐一验证系统文件面板的手动选择、真实触控板手势、所有第三方插件、其他系统或字体环境。对比结果限于上述图稿与设备。

### 构建与复验

在仓库根目录运行以下命令，需先安装 `wasm32-unknown-unknown` 目标并缓存依赖。最后一项独立校验需要 Python 的 jsonschema。构建 6 当时还额外执行了旧版 Swift 对照，现有回归用例见[迁移记录](migration.md#回归覆盖)。

~~~sh
CARGO_NET_OFFLINE=true ./Scripts/build.sh
CARGO_NET_OFFLINE=true ./Scripts/test.sh
codesign --verify --deep --strict dist/SciDraw.app
python3 packages/contracts/verify_storage.py docs/verification/rust/*.scidraw
~~~

## 历史记录 · SciDraw 0.3.0 的 Rust 与 Tauri 2 迁移验收

2026-12-19 在 Apple Silicon、macOS 27.0.1 上执行 `CARGO_NET_OFFLINE=true ./Scripts/build.sh` 和 `CARGO_NET_OFFLINE=true ./Scripts/test.sh`。发布包通过 `codesign --verify --deep --strict`，从 Finder 所用的系统启动服务打开后，确认标题和原生菜单。签名为本机临时签名。

| 范围 | 通过的检查 |
| --- | --- |
| 工作区 | Cargo 汇总 39 项通过。包含两项复用原文档及组件用例的测试，分别调用 22 和 4 个用例。rustfmt 和 Clippy 严格检查通过。 |
| 对照测试 | 3 项前端测试、47 项共享脚本测试、19 项 Swift 原生测试通过。提示词中的可信示例可重建随附论文插件包。 |
| 画布 | 两种窗口宽度、选中与修改参数、撤销重做、移动折点、开关智能对齐和网格对齐、等距、吸附预览、Option 暂停、毫米标尺。 |
| 组件与插件 | 保留 12,759 项默认组件。搜索、翻页、收藏、插入、近期记录、论文提示词复制、示例安装、模板插入和卸载。地学示例通过实际的 macOS SVG 解析，再次安装后结果一致。 |
| 存储与恢复 | 5 个 0.2 版工程全部通过新版打开、另存、重开和三种输出。验证损坏包、重复字段、无效权限、原件变更和符号链接拒绝。模拟重启后可恢复独立副本，旧版恢复记录保留。 |
| Agent 接力 | 同一图稿完成 CLI 修改及重发、GUI 撤销、MCP 在窗口最小化时提交、恢复窗口后移动折点、拒绝过期请求。最终修订 6，采样带为 15 浅、10 深。 |

可直接检查[接力工程](verification/tauri/handoff.scidraw)、[SVG](verification/tauri/handoff.svg)、[PNG](verification/tauri/handoff.png)和[卸载插件后保存的模板工程](verification/tauri/paper-template.scidraw)。发布版已验证启动。自动化动作在隔离的调试版实窗内完成，通过 WebView 派发指针事件，使用独立剪贴板和合成样例。文件面板的人工选择、真实触控板手势、物理掉电、所有第三方插件和其他系统版本未逐一验证。

## 历史记录 · SciDraw 0.2.0 离线图库与论文制图提示词

2026-12-19 执行 `Scripts/test.sh`，19 项 Swift 和 47 项 Node 测试通过。另用独立窗口和临时工作区测试搜索、分类、翻页、收藏、插入、标题、存盘重开及三种导出。通过 16 个存储样例与 37 个无效输入检查。用户偏好、剪贴板和已安装插件目录均与实窗测试隔离。

### 默认图库

以本机 draw.io 32.7.4 的 504 个内置侧栏面板为对照。共计 13,989 项，含可选面板、重复图形和空白占位项，不含外部加载的第三方库。组合件按一个侧栏条目计。以下数据均不把 SciDraw 的 246 个原创矢量图形和原有 8 个组件计入转换量。

| 统计方法 | 数量 | 占参考条目比例 |
| --- | ---: | ---: |
| 取得可用静态几何的原条目，含重复引用 | 13,422 | 95.9% |
| 按转换时的尺寸、路径与绘制样式去重 | 12,505 | 89.4% |
| 只按有序路径序列去重，忽略配色和线宽 | 11,577 | 82.8% |

567 个未收录条目包括纯框或标签 196 项、缺名称 168 项、位图 107 项、无可绘制路径 67 项、低对比度 23 项、复合图片 4 项、退化路径 2 项。每项只归入首先触发的排除条件。按路径判重是可复跑的数值比较，视觉近似但绘制顺序不同的图形有可能分别计数。

所有 12,751 个新增矢量图形逐一通过原生 SVG 导出和白底像素检查。该检查用于发现空白、过淡和解析失败的图形，未逐一人工核对视觉完全一致性。部分样式被简化为纯色，原始动态组件和组合内部结构转为单个矢量对象。可设置标题、尺寸和主色，可拖入、吸附、连接、撤销及保存。新工程中的内置图形用类型标识引用，请用本版或兼容版打开。

[组件选集 PDF](verification/gallery.pdf) · [逐项索引](verification/shapes.json) · [渲染报告](verification/shape-render.json) · [复现方法](../Scripts/palette-audit/README.md)

### 论文模板

窗口内输入「图 2b、图 4」，验证预览全文与独立剪贴板的文本相同。执行提示词里的 Python 示例，核对归档结构、文件摘要、字段与实际样例包一致。使用原生插件存储器安装后，在组件库插入含两个节点及一条自动连线的模板，保存、卸载并重开。验证图元一致且可继续导出。该测试使用原创合成数据，没有向外部 AI 发送论文，也未验证某个外部模型的读图准确率。

[提示词窗口](verification/gui-prompt.png) · [模板导出](verification/paper-template.svg) · [实窗记录](verification/library-gui.json) · [新版对照日志](verification/test.log) · [文件校验清单](verification/sha256.txt)

# SciDraw 0.1.2 · 标尺与网格对齐

2026-12-19 执行 `Scripts/test.sh`，17 项 Swift 与 43 项 Node 测试全部通过。新增 8 项几何测试，覆盖多选、锁定、边界、小数间距、插入与两种吸附的优先级。实窗在 1440 × 900、1280 × 800、900 × 620 三种尺寸下完成截图。缩放、平移和适合窗口后，水平与垂直标尺的零点和画板左上角的偏差均小于 1 个屏幕逻辑像素。

| 实窗操作 | 结果 |
| --- | --- |
| 两个开关同时开启 | X 贴近已有矩形的 18 mm 边缘，Y 吸附到 70 mm 网格，辅助线和网格标记同时显示 |
| 单独开启 5 mm 网格对齐 | 矩形落在 (65, 35) mm，右下角缩放测试中底边落在 80 mm |
| 隐藏网格并设为 2.5 mm | 矩形落在 (62.5, 37.5) mm |
| 按住 Option 或两种对齐都关闭 | 保留指针偏移，预览无辅助线和网格标记 |

五次移动和一次缩放各可一步撤销，逐次对比撤销后的图稿。显示开关和间距设置不产生文档修订。导出的 SVG 不含标尺、网格或吸附标记。发布包资源与工作区文件一致，已通过本机签名校验。

[标尺与网格截图](verification/gui-grid.png) · [窗口记录](verification/grid-gui.json) · [新版对照日志](verification/test.log) · [当前构建及样例摘要](verification/sha256.txt)

# SciDraw 0.1.1 · 智能对齐

2026-12-19 在原测试环境执行 `Scripts/test.sh`，17 项 Swift、35 项 Node 测试全部通过，其中 13 项为新增吸附几何用例。另在隔离工作区用 WKWebView 对三个矩形派发拖动事件。关闭开关、按住 Option、两侧等距、异宽边缘和中心对齐五次拖动均通过，预览期间图稿内容未变，每次松手增加一个修订并能一步撤销。应用偏好通过 macOS UserDefaults 持久化，隔离的调试窗口只用内存设置，未改动真实用户偏好。

[拖动中截图](verification/gui-snap.png) · [窗口记录](verification/snap-gui.json) · [新版对照日志](verification/test.log)

# SciDraw 0.1.0 · M0 / M1 验收记录

2026-12-19 在 Apple Silicon、macOS 27.0.1（26A434）上实测。版本与方案见[环境记录](decisions.md)。所有图稿由合成数据生成。所列结果按开发说明书第 14、17 章整理，适用于单画板首轮实现。

## 复跑和证据

- [当时的测试脚本](https://github.com/Huan-Xee/SciDraw/blob/bc0139cd15a8f5699f50f010e4b3db6db3b12861/Scripts/test-swift.sh)用于复核旧工作台。[历史对照记录](verification/test.log)覆盖 19 项 Swift 和 48 项 Node 测试。
- [窗口测试](verification/gui.json) 在调试版 AppKit 窗口中加载 WKWebView，向真实控件派发选择、修改、撤销和拖动事件。截取 [1440 × 900](verification/gui-1440.png)、[1280 × 800](verification/gui-1280.png) 和 [900 × 620](verification/gui-900.png) 三种工作台，按色块像素校验画板确实入镜。截图只包含窗口内容区。
- [外部进程记录](verification/client.json) 来自独立 [Python 协议测试客户端](../Tests/client.py)。它启动随附 CLI 和长连接 MCP stdio 进程。调试驱动只对本次合成工作区里核对过进程来源的两个请求做自动授权。发布包没有这一入口。这里未使用实际大模型对话。
- [插件和存储附加检查](verification/extras.json) 共 21 个断言。第 7.6 节审批通过进程内桥接接口回放，插件读写使用真实的独立安装目录。工程和插件 Schema 接受 11 个合法样例，拒绝 37 个反例。[命令和错误 Schema](verification/protocol.log) 另验 3 个正例、11 个反例。
- [成品检查](verification/output.log) 使用 pdfinfo、pdffonts、pdftotext、pdfimages 和 sips 读取实际导出文件。[当前构建及示例摘要](verification/sha256.txt) 用于核对本机产物。正常重建时工程 ID、签名和 PDF 时间会变化。

## 真实接力

从示例的修订 0 开始，在右栏把 12 改成 10，撤销后到修订 2。CLI 读取选区并提交同一请求三次，均返回 tx-3，只有一次写入。GUI 再撤销到修订 4。最小化窗口后 MCP 改为 10，宿主在窗口还原前确认修订已到 5。还原窗口，拖动箭头产生手工折点，修订到 6。随后基于修订 5 的 MCP 请求被拒绝并返回 REVISION_CONFLICT。旧选区的 CLI 读取返回 SELECTION_CHANGED。保存后切换到空白文档，重新打开[修订 6 工程](../resources/examples/handoff.scidraw)，完整比较文档内容，再导出三种格式。

## 第 14 章逐项结果

“通过”仅适用于列出的操作和合成样例。“部分”表示还有该行中的目标未验证或未实现。

| 用例 | 结论 | 已验证和剩余范围 |
| --- | --- | --- |
| T01 | 部分 | [双分支例](../resources/examples/branch.scidraw)五节点五连线保存重开。场景 A 全部五分区与三路输入仍待实现。 |
| T02 | 部分 | 固定障碍、折点、固定线和无解回滚已测。没有多层 SSM 扩层功能。 |
| T03 | 通过 | 12 改 10 得 15 浅 10 深，括线和标签更新。8 与 10 被拒绝，一次撤销恢复 25 与 12。 |
| T04 | 通过 | 同一核心的三入口几何对照通过。实窗和外部进程按同一 ID 改图，返回值及基础检查一致。 |
| T05 | 部分 | MCP 在最小化时成功提交。未整体复跑最小化、英文改名、不同缩放同时发生的组合。 |
| T06 | 通过 | 重发三次仅一次提交，回执可查。换内容复用编号被拒绝。 |
| T07 | 通过 | 手动折点、过期修订和过期选区、忙碌、授权撤回和跨工程切换均有回归。 |
| T08 | 部分 | 接口和模板实测可插入示例资源，接入层有搜索和空板实例化。完整第三方客户端搜索、建图与修改操作待验。 |
| T09 | 部分 | 重复安装、精确匹配、版本并存、卸载和重装通过。默认版本回退与迁移界面未实现。 |
| T10 | 部分 | 卸载后重新打开，场景摘要、端口和外框保持一致，可编辑独立对象并[导出](verification/geology.svg)。未另用干净系统账户测试。 |
| T11 | 部分 | 归档、权限、checksum、路径、引用和 SVG 范围均有拒绝样例。未穷举全部预算及恶意组合。 |
| T12 | 通过 | PDF 页框 442.205 × 272.126 pt，7 个字体子集已嵌入，0 个位图。SVG 明确标记 156 × 96 mm。600 ppi PNG 实测 3685 × 2268。 |
| T13 | 部分 | 中文、英文、希腊字母、负号、上下标及粗斜体样例已测。未覆盖完整公式、外部字体缺失与替代审批。 |
| T14 | 部分 | 日志写入失败模拟、外部改写检测、旧文件保护、恢复为新副本、预览不恢复通过。使用新引擎读取遗留记录模拟崩溃，未实测物理断电和磁盘写满。 |
| T15 | 部分 | 选区越权、无关联线路、跨工程、同名客户端重新授权、文件覆盖均有限制。外部保存和导出尚未开放，未完成全部间接指令用例。 |
| T16 | 部分 | 三种窗口布局已核对。深色、中文输入法与全流程纯键盘未做完整验收。 |
| T17 | 通过 | 第 180 项非法时 200 项全部回滚。两个客户端从同一修订提交仅首个有效。当前使用同步局部路由，异步大型布局待后续测试。 |
| T18 | 未实现 | 普通作者从选区制作插件的向导属 M2。 |

## 已知边界与下一步

- 原型用 Swift、AppKit、JavaScriptCore 与 WKWebView，未引入 Rust/Tauri、React、ELK、MathJax 或官方 MCP SDK。插件仅支持说明书地学样例所需的声明式子集。接口差异见[桥接说明](bridge.md)、[存储说明](storage.md)和[输出说明](render.md)。
- 支持单窗口、单画板。撤销栈保留 50 步，恢复方式为每次提交写独立检查点。历史不写入共享工程。另存保留文档 ID。初版未做多实例文件协调，避免同时编辑同一份文件。修改后若检测到磁盘冲突，请另存副本。
- 自动排版只对新建分支按拓扑分列，手工折点全程保留。文本不自动换行，复杂绕障、文字遮挡、灰度对比和字体授权需人工检查。公式仅实现了常用符号、上下标和简单分数。导出前请按投稿要求复核。
- 后续优先补齐跨账户便携、插件启停和版本切换，再推进场景 A 与大图布局。第 14.2–14.4 节的人机对比、用户计时、标准大图 30 次基准未执行。记录中的单次耗时只供复查。无正式签名公证或分发验收。
