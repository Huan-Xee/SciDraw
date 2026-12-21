# Windows 移植与验收

## 基线与开发环境

2026-12-21 · `windows-dev` · 起点为 `main@9508027`（1.5.0 build 20），Windows 1.5 基线为 `818427f`。在开发分支保留两边历史并合入 `main@1a7c6bb`（1.6.0 build 21）。首次接手先读 [AGENTS](AGENTS.md) 和 [项目现场](PROJECT_CONTEXT.md)。已有仓库先 fetch 并核对分叉。新设备可用以下命令。

```powershell
git clone --branch windows-dev https://github.com/Huan-Xee/SciDraw.git
Set-Location SciDraw
git branch -vv
git status -sb
```

复用 Rust + Tauri 2、React 19 + TypeScript、Zustand、Vite、Rust/WASM 和系统 WebView2。Mac 的视图树、文档引擎和几何已和系统服务分开。另写 C# / .NET / WPF 会重复实现手势、WASM 调用与场景同步，现阶段不采用。优先保留原渲染和编辑链路，只替换依赖 Apple 框架的环节。

### 从源码构建

- 实测 Windows 11 x64、PowerShell 7、Git、WebView2、Node.js 24 和 npm、rustup 的 stable-x86_64-pc-windows-gnu、MinGW-w64 的 dlltool 和 windres、LLVM 的 clang 和 ld.lld。Node 最低 22.13。MSVC + Windows SDK 的构建路径尚待实测。GNU 工具需要纯英文无空格开发路径或可用的 8.3 短路径。用 `rustc -vV` 确认 host。安装多个工具链时只在当前进程设置 `$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'`。
- 测试另需 rustfmt、Clippy、Python 3 和简体中文、英语的系统 OCR 包。独立 Python 环境中安装 jsonschema 执行契约检查，PyMuPDF 1.26.5 和 Pillow 11.3.0 复核输出。可选的 Poppler 工具 pdftotext 和 pdffonts 提供 PDF 校验。WebView2 实窗、CLI 和命名管道集成测试使用正常登录的交互式用户。
- 首次联网安装依赖。脚本在缺少 Vite 时按锁文件执行 npm ci。锁文件更新后在干净工作区重新运行 npm ci。已缓存依赖可传 `-Offline`。`-LocalTools` 仅供已在 target/win-tools 准备隔离工具链的开发机，普通克隆不需要。不要提交工具链、个人配置或代理设置。

```powershell
rustup target add wasm32-unknown-unknown
rustup component add rustfmt clippy
pwsh -NoProfile -File Scripts/build-windows.ps1
./target/debug/scidraw-desktop.exe
# 关闭调试窗口后再重建
pwsh -NoProfile -File Scripts/test-windows.ps1
# 选择刚完成的实窗目录。也可直接使用脚本打印的 Logs 路径
$qa = Get-ChildItem target/windows-qa -Directory | Where-Object { Test-Path (Join-Path $_.FullName 'figures.log') } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
python Scripts/check-windows-exports.py $qa.FullName
python Scripts/test-windows-scale.py
pwsh -NoProfile -File Scripts/build-windows.ps1 -Package
$zip = Get-ChildItem dist/SciDraw-Windows-*.zip | Sort-Object LastWriteTime -Descending | Select-Object -First 1
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName -Example design
```

只在本地测试自己刚构建的可信 ZIP。包内清单核对文件完整性，不提供签名认证。调试阶段可用 `-NoGui` 仅跑控制台，或在已有调试构建上用 `-GuiOnly` 重跑实窗，选配 `-Scenario workspace` 复测一项。GUI 日志在 `target/windows-qa`，每次用独立目录。实窗调试入口不编入 Release。运行便携包不需要 Node 服务，参阅[试用说明](docs/windows/START.zh-CN.md)。

## 功能对照

| 范围 | Mac 现状 | Windows 目标和验收 |
|---|---|---|
| 文档与存储 | v1 归档、历史和恢复，Darwin 排他重命名 | 同一编解码器，验证 Unicode 路径、新建不覆盖、冲突保护、故障恢复及多画板往返。 |
| 桌面 | Tauri / WKWebView、AppKit、系统偏好 | WebView2、原生对话框、用户独立配置。沿用工作台，Ctrl 对应 Command，Alt 对应 Option。输入法、文本撤销与画布命令互不抢占。 |
| 绘图 | 共享几何和 WASM、SVG 预览 | 实窗创建、选择、拖动、缩放、编辑文字、连线、吸附、撤销重做、保存重开。比较普通与高 DPI 下的毫米位置。 |
| [1.6](docs/design-1.6.md) | 放置、比例锁、翻转与倾斜、点编辑、渐变、阴影、取色、30 项可改键命令 | 复用编辑器和源数据，在 Windows 验证变形后预检、点编辑不丢标识、样式恢复、预览取色及 Ctrl 组合。含这些新字段的工程须使用 1.6 或更高版本。 |
| 出版 | SVG、Quartz PDF 和 PNG、Core Text | 复用校验和 SVG。PDF 检查页框、嵌字、文字和图像对象。PNG 检查透明度、300/600 ppi 和尺寸。对比实际样例与字体替代，禁止整页栅格化 PDF。 |
| 扩展 | 模板、SVG/draw.io、表格、照片、Vision、PDFKit | 先验证纯 Rust 逻辑，再接解码和离线 OCR。未支持格式需明确提示，不能私自上传原稿。 |
| 外部工具 | 13 个工具，Unix socket 和进程身份验证 | 同一 contract，本机命名管道。校验用户、会话、进程、目录绑定与撤权，默认关闭。 |
| 交付 | Scripts/build.sh 与 package-macos.sh | Windows 独立脚本与平台配置。先验证解压可运行的原型，再评估分发和签名。独立记录冷启动、内存、包体和拖动延迟。 |

## 目录与验证原则

共享层就是 crates、packages、resources 和 apps/desktop/src。保留现有 Mac 路径，在 src-tauri 与相关 crate 内以 cfg 和目标依赖隔离系统实现。Mac 继续执行 Scripts/test.sh，Windows 不运行签名、DMG 或 Apple 框架脚本。先在 windows-dev 验证，再由两端复测后合并 main。

在副本上用 resources/examples 的 minimal、branch、handoff、gallery、geology、science 覆盖单页、多页、快照、图表、照片、中文、连线和顺序。Mac 生成 → Win 编辑 → Mac 再开，以及 Win 生成 → Mac 编辑 → Win 再开都要记录，区分本机往返与跨机确认。参考 [渲染阈值](docs/render.md)，156 × 96 mm 的 PNG 应为 1843 × 1134 或 3685 × 2268，PDF 各边偏差须小于 0.1 mm。检查中英混排、字形、公式、边界、虚线、图片和细线。跨系统字体差异应单独复核。

## 最新验收

2026-12-21，`windows-dev` 合入 1.6。Windows 11 x64、Node 24.14.0 / npm 11.9.0、Rust 1.100.1 GNU、MinGW-w64 和 Clang / LLD 19.1.7。使用已缓存依赖。旧阶段的逐次结果保留在对应提交。

| 本轮检查 | 实际结果 |
|---|---|
| `Scripts/test-windows.ps1 -LocalTools -Offline` | 前端 12、Node 85、WASM 重跑 21。提示包、格式和 Clippy 全目标通过。Rust 工作区 256 项通过，原生窗口另跑 1 项通过。随后新增的固定工程 SVG 测试单独通过，共 258 项。Rust 测试内的文档 23 项和图库 4 项 Node 复测单列。 |
| 契约 | 存储 46 接受、70 拒绝，协议 3 接受、11 拒绝。 |
| 回读 | main 的全部 14 份工程与 [6 份 Windows 工程](docs/verification/windows/README.md) 共 35 个画板，逐页核对文档、场景、编辑后独立回读、撤销及导出。含 300 图元、285 条连线的超大画板。 |
| 固定工程导出 | `windows_fixed_svg_exports` 从同一存档导出 13 个活动画板。7 份历史 Mac 工程和 4 份 Windows 工程与 Mac 存档 SVG 一致。design、science 与 Windows 1.6 实窗生成的 SVG 摘要一致，待 Mac 端用同一文件复测。 |
| 窗口与导出 | ui、handoff、workspace、languages、settings、design、agent、publish、production、figures 共 10 轮通过。每轮保存、重开并导出 PDF、SVG、PNG。对照 [Mac 1.6 记录](docs/verification/build21/outputs.json)，10 组物理尺寸与 PNG 宽高相同，8 组 SVG 的 SHA-256 相同。design、figures 有差异，待取得 Mac 原输出进一步核对。 |
| 存储 | 2 项单测和 12 项集成测试通过。包括 Unicode 长路径、排他新建与替换、恢复、摘要冲突与真实目录连接点。 |
| Apple Silicon 目标 | 桌面、CLI、文档、渲染、存储、桥接和互操作的 `cargo check --locked --target aarch64-apple-darwin --all-targets` 通过。未在 Mac 链接、启动或反向回读。 |

下一步先在独立 Mac 工作目录按[接手步骤](docs/verification/windows/README.md)运行回读及真实编辑。双端对照字体和导出，再验收跨物理显示器、实际输入法、键盘与剪贴板。签名、安装包、Windows ARM64 及 MSVC 仍未验证。合入主线前需完成双端验收。

## 已验证的行为和限制

### 新电脑、文件和恢复

- 从 GitHub 克隆 00391aa 后，Windows 默认 `core.autocrlf=true` 改写了嵌入的提示文本，19 个前端产物仅 12 个匹配。5f19e89 修正后，独立克隆实测 19 个均逐字节相同。完整回归又发现开发说明书中的 CRLF 使两个桥接契约测试找不到 JSON 代码块。现已在 [.gitattributes](.gitattributes) 固定 Markdown 和 draw.io 等嵌入资源行尾，并单测 Windows 编辑器写出的 CRLF。无需更改全局 Git 设置。
- GNU 工具在含空格和中文的源码目录中曾链接失败。脚本选取同一目录的 8.3 路径并使用 clang 和 lld。工程文件本身支持 Unicode。3a085ab 用扩展长度路径修复深层目录中保存版本和旧稿标记的 Win32 错误 3。超过 260 字符的路径已通过新建、冲突拒绝和替换测试。
- [Windows 平台模块](apps/desktop/src-tauri/src/windows/platform.rs) 负责 Win32 原生窗口与本机偏好。应用支持通过绝对路径打开工程或插件。完整脚本在交互式桌面额外跑 `native_file_panels`，普通 cargo test 会跳过这一项。测试仅向自身对话框输入合成路径，核对中英文、希腊字母、空格、自动补 .pdf、打开和另存取消、原件及进程工作目录不变。测试回调不编入应用，实窗 QA 不写真实偏好或剪贴板。
- Windows 临时测试目录中的 NTFS 连接点不能作为恢复根目录或授权输出目录。经连接点访问的下级输出目录也被拒绝。此项用 PowerShell 7 创建仅指向测试目录内部的连接点，须在普通 Windows 用户环境运行。

### 授权与识图

- [本机管道](crates/bridge/src/windows.rs) 拒绝远程客户端，按用户 SID 和登录会话隔离。访问控制表限制管道与临时内存映射，连接时校验进程路径、PID、启动时间和用户。独立 CLI 绑定调用方，stdio 会话按进程区分。复用 Mac 的挑战、消息认证和长度限制。普通用户桌面上测试，不因受限沙箱拒绝命名管道而放宽权限。设计参考 [Microsoft 命名管道访问控制](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)。
- [授权输出](crates/storage/src/windows/output.rs) 绑定本机卷和目录文件标识，写入时持有父目录链，拒绝重解析点、网络路径、设备路径及备用数据流。默认关闭桥接，授权和撤权经过相同的 Workspace 检查。
- PDF 选区的左上原点、磅值、图片方向、中文与英文流程图读回通过。WinRT 按词返回矩形，合并时需按行和横向位置排序，不能只按字顶端高度排序。系统没有返回置信分值，识别结果标为待确认。本机有 en-US、zh-CN OCR。图像识别和论文文字层提取各自独立。
- WinRT 在原尺寸未返回文字时尝试缩小后识别，并还原坐标。实测简体中文和英语，全图与局部。其他五种界面在缺少 OCR 包时验证提示和切换，尚无对应文字识别结果。

### 便携包和性能

5f19e89 的本机未签名 x64 ZIP 为 20,065,742 字节。根目录是 GUI 应用，CLI 在 bin 下，避免大小写冲突。包内附 GNU 构建使用的 WebView2Loader.dll。实测解压到含中文与空格的新目录，核对 15 项清单并隔离数据，仅保留系统 PATH。打开四画板 science.scidraw 至显示标题耗时 1,840 ms，主进程工作集 55.4 MiB。该单次观测不含 WebView2 子进程，也不表示首帧时间。CLI 枚举 13 项，默认桥接不可达，窗口正常退出。未上传发布页。

`node Scripts/benchmark-canvas.cjs` 在本机测 300 图元、285 条连线。1.5（818427f）与 1.6 交替各跑 3 轮，每轮预热 5 帧，采样 60 帧。按各轮统计量取中位数，增量拖动中位耗时 0.794 → 0.922 ms，P95 为 0.886 → 1.064 ms，末帧 JSON 由 1,482 增至 2,809 字节。1.6 新增控制柄和交互后需持续观察开销。包含 WASM、传参与几何，不含 WebView2 布局和绘制。

### 出版质量

- 两端共享路径语法、资源预算、SVG、场景与预检规则。Windows 用 kurbo 计算贝塞尔精确边界，usvg 排版同一份内部 SVG，resvg 输出带分辨率的 PNG，svg2pdf 嵌入字体子集。只加载本机字体，不随程序分发。照片经受限解码并重编码。
- [独立质量检查](docs/verification/windows/README.md) 使用 PyMuPDF 和 Pillow。handoff 的 SVG 与历史 Mac 参考逐行一致。PDF 的 40 个矢量对象最大几何偏差约 0.000022 mm。83 个非空白字符一致，文字原点水平最大偏差 0.335 mm，基线最大偏差 0.000016 mm。已验证字体嵌入、透明 PNG、300/600 ppi 尺寸、无照片的 PDF 不含位图。
- 系统字体回退原先会把整行混排文字替换成常规中文字体。Windows 现在按文字分段和字重排版，保持公开 SVG 不变。为限制排版成本，超过 512 字节或超过 16 段交替的中英文标签使用整行中文字体。修复后实测 PNG 归一化平均误差 0.332%，不同通道占 1.65%，依然存在字体差异。不同通道比例超过原 Mac 同环境的 1% 门槛。保留 Mac 断言，Windows 另用归一化平均绝对差小于 1% 作回归监测。两种指标不能混用。投稿前复查字体、标签宽度和图形边界。

### 论文 PDF 正文

2026-12-21，004cc9d 后接入 [Windows 文字层读取](apps/desktop/src-tauri/src/windows/pdf_text.rs)。选取文件后只向界面返回一次性标识，后台按当前文档、画板和修订核对请求。Windows.Data.Pdf 核对页数，系统 PDF 过滤器从内存流读取正文。只取前 40 页内最多 16,000 个 UTF-16 单元，输入不超过 32 MiB。禁用嵌入文档，忽略文件属性，不把论文凭据用于模型、识图或照片读取。此实现使用本机验证过的系统组件标识，仍需验证不同 Windows 版本。过滤器不可用、无文字层或页数关系异常时提示粘贴。复杂阅读顺序、部首和公式须人工核对。参考 [IFilter 接口](https://learn.microsoft.com/en-us/windows/desktop/api/Filter/nn-filter-ifilter) 和 [GetText 返回规则](https://learn.microsoft.com/en-us/windows/desktop/api/Filter/nf-filter-ifilter-gettext)。

论文相关 8 项测试通过，涵盖 Mac 样例、Windows 矢量 PDF、超长文本、43 页、空白页、无文字、损坏和超限输入。出版实窗读取中英文正文后原稿修订不变。

### 缩放和快捷键

调试构建后运行 `python Scripts/test-windows-scale.py`。通过 [WebView2 本进程测试选项](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags) 在不同用户数据目录分别启动 workspace、design，逐次核对窗口报告的 devicePixelRatio。2026-12-21 实测 1 / 1.25 / 1.5 / 2 倍共 8 轮通过。1280 CSS 像素宽的工作台画布均为 674 CSS 像素。125% 下，1121 CSS 像素的目标折合 1401.25 个物理像素，实测可能为 1122 CSS 像素。测试同时检查 1120 及以上相邻宽度的实际媒体查询和工具栏边界。

首轮设计场景漏报缩放比例，修正后发现 125% 下 26 mm 的矩形高度曾变成 25.999 mm。WebView2 将 CSS 宽高独立取整，SVG 会有微小居中偏移。[输入换算](apps/desktop/src/editor/session.ts)按画布实际变换读取原点和统一比例，沿用 WASM 的毫米精度。设计测试用画板坐标定位，两组矩形的起点和宽高均精确断言，贝塞尔手柄按相同画板距离拖动。

workspace 覆盖参考线、对齐、编组和多画板。design 覆盖拖绘、点编辑、变换、取色、效果和快捷键。每组在四档缩放下保存重开，按首次出现的次序替换随机 UUID 后，document.json、styles.json、resources.lock.json 一致。SVG、PDF、PNG 分别按字节相同。合成键盘事件触发 Ctrl+Y 重做、Ctrl+逗号打开设置，以及自定义 Ctrl+Shift+U 取色、清空和恢复默认。输入框、组合输入和 AltGr 未误触重做。跨物理显示器切换、真实输入法与物理键盘待测。
