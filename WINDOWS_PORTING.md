# Windows 移植与验收

## 基线与开发环境

2026-12-21 · `windows-dev` · 从 `main@9508027`（1.5.0 build 20）分出。首次接手先读 [AGENTS](AGENTS.md) 和 [项目现场](PROJECT_CONTEXT.md)。已有仓库先 fetch 并核对分叉。新设备用以下命令获取分支。

```powershell
git clone --branch windows-dev https://github.com/Huan-Xee/SciDraw.git
Set-Location SciDraw
git branch -vv
git status -sb
```

复用 Rust + Tauri 2、React 19 + TypeScript、Zustand、Vite、Rust/WASM 和系统 WebView2。Mac 的视图树、文档引擎和几何已和系统服务分开。另写 C# / .NET / WPF 会重复实现手势、WASM 调用与场景同步，现阶段不采用。优先保留原渲染和编辑链路，只替换依赖 Apple 框架的环节。

### 从源码构建

- 实测 Windows 11 x64、PowerShell 7、Git、WebView2、Node.js 24 和 npm、rustup 的 stable-x86_64-pc-windows-gnu、MinGW-w64 的 dlltool 和 windres、LLVM 的 clang 和 ld.lld。Node 最低 22.13。MSVC + Windows SDK 的构建路径尚待实测。GNU 工具需要纯英文无空格开发路径或可用的 8.3 短路径。用 `rustc -vV` 确认 host。安装多个工具链时只在当前进程设置 `$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'`。
- 测试另需 rustfmt、Clippy、Python 3 和简体中文、英语的系统 OCR 包。独立 Python 环境中安装 jsonschema 可执行契约检查。可选的 Poppler 工具 pdftotext 和 pdffonts 提供 PDF 校验。WebView2 实窗、CLI 和命名管道集成测试使用正常登录的交互式用户。
- 首次联网安装依赖。脚本在缺少 Vite 时按锁文件执行 npm ci。锁文件更新后在干净工作区重新运行 npm ci。已缓存依赖可传 `-Offline`。`-LocalTools` 仅供已在 target/win-tools 准备隔离工具链的开发机，普通克隆不需要。不要提交工具链、个人配置或代理设置。

```powershell
rustup target add wasm32-unknown-unknown
rustup component add rustfmt clippy
pwsh -NoProfile -File Scripts/build-windows.ps1
./target/debug/scidraw-desktop.exe
# 关闭调试窗口后再重建
pwsh -NoProfile -File Scripts/test-windows.ps1
pwsh -NoProfile -File Scripts/build-windows.ps1 -Package
$zip = Get-ChildItem dist/SciDraw-Windows-*.zip | Sort-Object LastWriteTime -Descending | Select-Object -First 1
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName
```

只在本地测试自己刚构建的可信 ZIP。包内清单核对文件完整性，不提供签名认证。调试阶段可用 `-NoGui` 仅跑控制台，或在已有调试构建上用 `-GuiOnly` 重跑实窗，选配 `-Scenario workspace` 复测一项。GUI 日志在 `target/windows-qa`，每次用独立目录。实窗调试入口不编入 Release。运行便携包不需要 Node 服务，参阅[试用说明](docs/windows/START.zh-CN.md)。

## 功能对照

| 范围 | Mac 现状 | Windows 目标和验收 |
|---|---|---|
| 文档与存储 | v1 归档、历史和恢复，Darwin 排他重命名 | 同一编解码器，验证 Unicode 路径、新建不覆盖、冲突保护、故障恢复及多画板往返。 |
| 桌面 | Tauri / WKWebView、AppKit、系统偏好 | WebView2、原生对话框、用户独立配置。沿用工作台，Ctrl 对应 Command，Alt 对应 Option。输入法、文本撤销与画布命令互不抢占。 |
| 绘图 | 共享几何和 WASM、SVG 预览 | 实窗创建、选择、拖动、缩放、编辑文字、连线、吸附、撤销重做、保存重开。比较普通与高 DPI 下的毫米位置。 |
| 出版 | SVG、Quartz PDF 和 PNG、Core Text | 复用校验和 SVG。PDF 检查页框、嵌字、文字和图像对象。PNG 检查透明度、300/600 ppi 和尺寸。对比实际样例与字体替代，禁止整页栅格化 PDF。 |
| 扩展 | 模板、SVG/draw.io、表格、照片、Vision、PDFKit | 先验证纯 Rust 逻辑，再接解码和离线 OCR。未支持格式需明确提示，不能私自上传原稿。 |
| 外部工具 | 13 个工具，Unix socket 和进程身份验证 | 同一 contract，本机命名管道。校验用户、会话、进程、目录绑定与撤权，默认关闭。 |
| 交付 | Scripts/build.sh 与 package-macos.sh | Windows 独立脚本与平台配置。先验证解压可运行的原型，再评估分发和签名。独立记录冷启动、内存、包体和拖动延迟。 |

## 目录与验证原则

共享层就是 crates、packages、resources 和 apps/desktop/src。保留现有 Mac 路径，在 src-tauri 与相关 crate 内以 cfg 和目标依赖隔离系统实现。Mac 继续执行 Scripts/test.sh，Windows 不运行签名、DMG 或 Apple 框架脚本。先在 windows-dev 验证，再由两端复测后合并 main。

在副本上用 resources/examples 的 minimal、branch、handoff、gallery、geology、science 覆盖单页、多页、快照、图表、照片、中文、连线和顺序。Mac 生成 → Win 编辑 → Mac 再开，以及 Win 生成 → Mac 编辑 → Win 再开都要记录，区分本机往返与跨机确认。参考 [渲染阈值](docs/render.md)，156 × 96 mm 的 PNG 应为 1843 × 1134 或 3685 × 2268，PDF 各边偏差须小于 0.1 mm。检查中英混排、字形、公式、边界、虚线、图片和细线。跨系统字体差异应单独复核。

## 实测记录

2026-12-21 Windows 11 x64，Node 24.14.0 / npm 11.9.0，Rust 1.100.1 GNU，MinGW-w64，Clang / LLD 19.1.7。交接基线 8e9eca7。GNU dlltool 和 ld 在有空格及中文的项目路径下失败，使用同一目录的 8.3 路径指定 Cargo target，并使用 clang + lld 后通过。无短路径时建议用简单英文开发路径。工程文件读写支持 Unicode。

| 实际执行 | 结果 |
|---|---|
| npm --prefix apps/desktop test | 类型检查、Rust/WASM release、Vite 生产构建、8/8 测试通过。 |
| node --experimental-strip-types --test "Tests/*.test.cjs" | 81/81，包含参考与真实 WASM。设置 SCIDRAW_RUST_CANVAS=1 重跑 alignment 和 grid，21/21。 |
| cargo test --locked --workspace --exclude scidraw-desktop --exclude scidraw-cli --exclude scidraw-rendering | 135/135，含 11 项 storage。新建、替换、忙锁、摘要冲突、恢复、中文路径、旧版编辑与四画板照片回读通过。 |
| cargo clippy --locked -p scidraw-storage --all-targets -- -D warnings | 通过。Windows 拒绝末级重解析点，尚未单独验证链接场景。 |

### Windows 渲染阶段

存储提交 3700393。2026-12-21 在上述环境运行 `cargo test --locked -p scidraw-rendering -- --nocapture`，4 项单元测试和 10 项导出集成测试通过。执行 `cargo test --locked -p scidraw-document --test legacy_projects -p scidraw-interop --test roundtrip`，6 项旧工程及 8 项互操作通过。用 Apple Silicon 目标对存储和渲染执行 cargo check --all-targets 通过，未链接 Mac 应用。

- 两端共享路径语法、资源预算、SVG、场景与预检规则。Windows 用 kurbo 计算贝塞尔精确边界，usvg 排版同一份内部 SVG，resvg 输出带分辨率的 PNG，svg2pdf 嵌入字体子集。只加载本机字体，不随程序分发。照片经受限解码并重编码。
- handoff 场景与历史 SVG 逐行相同。PDF 在本机通过 pdftotext 与 pdffonts 的文本内容和嵌入检查，尚未确认不同字体的逐词位置等同。测试还覆盖透明 PNG、300/600 ppi 尺寸、无照片的 PDF 不含位图、曲线极值及超限拒绝。
- 差异需保留：handoff 300 ppi 的 8,359,848 个 RGBA 通道中 148,648 个值不同（1.78%），超过既有 Mac 同环境 1% 门槛。原 Mac 字体与坐标断言保持不变。Windows 另测平均绝对误差除以 255 为 0.427%，临时回归阈值为 1%。这两项指标含义不同，仍须复查局部字体、字重与偏移。不能把当前结果当成两端逐像素一致。

### 桌面集成中的长路径修复

渲染提交 cde4c0b。首次集成桌面端时，历史版本及旧稿标记在较深的临时目录中触发 Win32 错误 3。修复后使用同一父目录的扩展长度路径执行排他移动。2026-12-21 运行 storage 的 1 项 Win32 单测和 11 项集成测试全部通过，覆盖超过 260 字符的中文路径、新建冲突和替换。复测 5 项版本测试和旧稿恢复均通过。

### WebView2 绘图原型

2026-12-21，长路径基线 3a085ab。Windows 在本地构建 `cargo build --locked -p scidraw-desktop -p scidraw-cli`，运行 `target/debug/scidraw-desktop.exe`。用 `cargo test --locked --workspace --no-fail-fast` 实测 205 项通过、0 失败。前端 npm test 9 项通过。Apple Silicon `cargo check --locked --target aarch64-apple-darwin -p scidraw-desktop --all-targets` 通过，依赖编译器使用 clang 和 llvm-ar。这里没有 Mac 链接、启动或反向读回结果。

- Win32 的打开、另存、确认、剪贴板和本地偏好由 [Windows 平台模块](apps/desktop/src-tauri/src/windows/platform.rs) 实现。正式程序接收绝对工程或插件路径。快捷键和提示映射 Ctrl、Alt，另支持 Ctrl+Y 重做。QA 不写真实偏好或剪贴板，原生文件面板、输入法与物理键盘仍须手测。
- 实窗参数 `--qa-ui`、`--qa-workspace`、`--qa-production` 和 `--qa-publish` 通过。每轮保存后重新打开并逐项比较工程，再导出 PDF、SVG 和 PNG。覆盖窄窗、对齐、网格、组件、样式、路径、画板、图层、组合图、公式和出版检查。调试模式会将测试文件写到系统临时目录中的 scidraw-client-*。
- PDF 选区的左上原点、磅值、图片方向、中文与英文流程图读回通过。WinRT 按词返回矩形，合并时需按行和横向位置排序，不能只按字顶端高度排序。系统没有返回置信分值，识别结果标为待确认。本机有 en-US、zh-CN OCR。图像识别和论文文字层提取各自独立。

### 本机桥接与七语界面

2026-12-21，桌面基线 8b01da3。初版在开启桥接、复制配置和多语言 PDF 预览时中止。接入本机通信、处理缺语言包提示和法语紧凑布局后，分别实跑 `--qa-settings`、`--qa-figures`、`--qa-agent`、`--qa-handoff`、`--qa-languages` 通过，包含全部 13 个工具、最小化交接、识图建板、撤销重做、七语切换、保存重开和三格式导出。

- [本机管道](crates/bridge/src/windows.rs) 拒绝远程客户端，按用户 SID 和登录会话隔离。访问控制表限制管道与临时内存映射，连接时校验进程路径、PID、启动时间和用户。独立 CLI 绑定调用方，stdio 会话按进程区分。复用 Mac 的挑战、消息认证和长度限制。普通用户桌面上测试，不因受限沙箱拒绝命名管道而放宽权限。设计参考 [Microsoft 命名管道访问控制](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)。
- [授权输出](crates/storage/src/windows/output.rs) 绑定本机卷和目录文件标识，写入时持有父目录链，拒绝重解析点、网络路径、设备路径及备用数据流。默认关闭桥接，授权和撤权经过相同的 Workspace 检查。
- WinRT 在原尺寸未返回文字时尝试缩小后识别，并还原坐标。实测简体中文和英语，全图与局部。其他五种界面在缺少 OCR 包时验证提示和切换，尚无对应文字识别结果。
- `cargo test --locked --workspace --no-fail-fast` 216 项通过，Clippy 全目标拒绝警告检查通过。后续识图调整另跑 3 项通过。前端 9 项通过。Apple Silicon 目标复查桌面和 CLI 的全部目标通过。仍须在 Mac 上链接、启动与回读。

### Windows 本机打包

2026-12-21，桥接基线 75ca092。PowerShell 7 通过 `Scripts/test-windows.ps1 -LocalTools -Offline` 完整执行，退出码 0。前端 9/9，Node 81/81，WASM 复测 21/21，Rust 216/216，忽略 0 项，九轮实窗全部通过。格式、Clippy、提示包校验、存储契约 35 接受 / 63 拒绝、协议 3 接受 / 11 拒绝通过。脚本已修复 PowerShell 消耗双横线、误认 -p 和拆分单参数的问题。

首个本机测试 ZIP 为 20,055,810 字节。Release 程序使用 GUI 子系统，CLI 在 bin 下，避免文件名大小写冲突。GNU 运行时所需 WebView2Loader.dll 与锁定依赖的 x64 文件 SHA-256 相符。核对清单 15 项，解压到含中文与空格的新目录，隔离本机数据，仅保留系统 PATH。读取随附四画板 science.scidraw 至显示标题耗时 2,060 ms，主进程工作集 55.5 MiB。该单次观测不含 WebView2 子进程，也不表示首帧时间。CLI 枚举 13 项，默认桥接不可达，窗口正常退出。只生成本机未签名包，未上传发布页。

### 回读与导出质量

2026-12-21，从 4e85de8 继续。[五份 Windows 工程和两端复测方法](docs/verification/windows/README.md) 覆盖 12 个画板。Windows 实测 Rust 223/223、Clippy、格式、前端 9、Node 81、WASM 复测 21、存储契约 42 接受 / 63 拒绝、协议 3 接受 / 11 拒绝、九轮窗口和独立导出脚本均通过。Apple Silicon 目标的桌面、CLI、文档和渲染全目标 cargo check 通过。

系统字体回退原先会把整行混排文字替换成常规中文字体。Windows 现在按文字分段和字重排版，保持公开 SVG 不变。为限制排版成本，超过 512 字节或超过 16 段交替的中英文标签使用整行中文字体。修复后实测 PNG 归一化平均误差 0.332%，不同通道占 1.65%，依然存在字体差异。

`node Scripts/benchmark-canvas.cjs` 在本机测 300 图元、285 条连线，预热 5 帧后采样 60 帧。拖动完整重算中位 / P95 为 6.373 / 7.573 ms，增量为 0.832 / 1.266 ms，末帧 JSON 从 245,704 降至 1,482 字节。包含 WASM、传参与几何，不含 WebView2 布局和绘制。

### 论文 PDF 正文

2026-12-21，004cc9d 后接入 [Windows 文字层读取](apps/desktop/src-tauri/src/windows/pdf_text.rs)。选取文件后只向界面返回一次性标识，后台按当前文档、画板和修订核对请求。Windows.Data.Pdf 核对页数，系统 PDF 过滤器从内存流读取正文。只取前 40 页内最多 16,000 个 UTF-16 单元，输入不超过 32 MiB。禁用嵌入文档，忽略文件属性，不把论文凭据用于模型、识图或照片读取。此实现使用本机验证过的系统组件标识，仍需验证不同 Windows 版本。过滤器不可用、无文字层或页数关系异常时提示粘贴。复杂阅读顺序、部首和公式须人工核对。参考 [IFilter 接口](https://learn.microsoft.com/en-us/windows/desktop/api/Filter/nn-filter-ifilter) 和 [GetText 返回规则](https://learn.microsoft.com/en-us/windows/desktop/api/Filter/nf-filter-ifilter-gettext)。

论文相关 8 项测试通过，涵盖 Mac 样例、Windows 矢量 PDF、超长文本、43 页、空白页、无文字、损坏和超限输入。出版实窗读取中英文正文后原稿修订不变。整套离线脚本 230 项 Rust、前端 9、Node 81、WASM 复测 21、九轮实窗、Clippy 和契约通过。独立导出复查通过。Apple Silicon 目标的桌面、CLI、文档、渲染全目标编译检查通过，未链接或运行。

### 缩放和快捷键

调试构建后运行 `python Scripts/test-windows-scale.py`。通过 [WebView2 本进程测试选项](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags) 在不同用户数据目录启动 4 次，逐次核对窗口实际报告的 devicePixelRatio。2026-12-21 实测 1 / 1.25 / 1.5 / 2 倍均通过。1280 CSS 像素宽的工作台画布均为 674 CSS 像素。125% 下，1121 CSS 像素的目标折合 1401.25 个物理像素，实测可能为 1122 CSS 像素。测试同时检查 1120 及以上相邻宽度的实际媒体查询和工具栏边界。

每轮完成参考线拖放、对齐、编组缩放、多画板操作和保存重开。按首次出现的次序替换随机 UUID 后，document.json、styles.json、resources.lock.json 一致。SVG、PDF、PNG 分别按字节相同。合成键盘事件触发 Ctrl+Y 重做、Ctrl+逗号打开设置，输入框、组合输入和 AltGr 未误触重做。跨物理显示器切换、真实输入法与物理键盘待测。
