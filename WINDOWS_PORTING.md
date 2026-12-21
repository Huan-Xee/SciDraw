# Windows 移植与验收

## 基线与开发环境

macOS 与 Windows 现在共用 `main`。移植历史保留在 `windows-dev`。2026-12-21 核验的移植分支末端为 `1884113`，起点为 `main@9508027`（1.5.0 build 20），Windows 1.5 基线为 `818427f`。在开发分支保留两边历史并合入 `main@1a7c6bb`（1.6.0 build 21）。首次接手先读 [AGENTS](AGENTS.md) 和 [项目现场](PROJECT_CONTEXT.md)。已有仓库先 fetch 并核对分叉。新设备可用以下命令。

```powershell
git clone --branch main https://github.com/Huan-Xee/SciDraw.git
Set-Location SciDraw
git branch -vv
git status -sb
```

复用 Rust + Tauri 2、React 19 + TypeScript、Zustand、Vite、Rust/WASM 和系统 WebView2。Mac 的视图树、文档引擎和几何已和系统服务分开。另写 C# / .NET / WPF 会重复实现手势、WASM 调用与场景同步，现阶段不采用。优先保留原渲染和编辑链路，只替换依赖 Apple 框架的环节。

### 从源码构建

- 实测 Windows 11 x64、PowerShell 7、Git、WebView2、Node.js 24 和 npm、rustup 的 stable-x86_64-pc-windows-gnu、MinGW-w64 的 dlltool 和 windres、LLVM 的 clang 和 ld.lld。Node 最低 22.13。Windows Server 2025 x64 的 MSVC 调试构建和无窗口测试已在 [GitHub Actions](https://github.com/Huan-Xee/SciDraw/actions/runs/50808970129/job/156801966272) 通过。Windows 11 的实窗和便携包验收使用 GNU。GNU 工具需要纯英文无空格开发路径或可用的 8.3 短路径。用 `rustc -vV` 确认 host。安装多个工具链时只在当前进程设置 `$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'`。
- 测试另需 rustfmt、Clippy、Python 3 和简体中文、英语的系统 OCR 包。独立 Python 环境中安装 jsonschema 执行契约检查，PyMuPDF 1.26.5 和 Pillow 11.3.0 复核输出。本地额外的 PDF 校验使用 Poppler 的 `pdftotext` 和 `pdffonts`。用 `Get-Command pdftotext,pdffonts` 和 `pdftotext -v` 核对来源。若 PATH 中先找到 Xpdf 的同名命令，需把 Poppler 的 bin 目录放在当前进程 PATH 前面。WebView2 实窗、CLI 和命名管道集成测试使用正常登录的交互式用户。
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
cargo test --locked --release --workspace --no-fail-fast
cargo test --locked --release -p scidraw-desktop platform::tests::native_file_panels -- --ignored --exact --test-threads=1
$proofs = Join-Path target ("print-" + [guid]::NewGuid())
cargo run --locked --release -p scidraw-document --example fixed_exports -- $proofs
python Scripts/check-windows-exports.py --fixed $proofs --match-ui $qa.FullName
pwsh -NoProfile -File Scripts/build-windows.ps1 -Package
$zip = Get-ChildItem 'dist/SciDraw-Windows-*/SciDraw-*-Windows-*.zip' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName -Example design
pwsh -NoProfile -File Scripts/test-windows-package.ps1 -Archive $zip.FullName -Example structure
$folder = Join-Path $zip.DirectoryName $zip.BaseName
python Scripts/verify-packaged-cli.py (Join-Path $folder 'bin/scidraw.exe')
```

只在本地测试自己刚构建的可信 ZIP。包内清单核对文件完整性，不提供签名认证。调试阶段可用 `-NoGui` 仅跑控制台，或在已有调试构建上用 `-GuiOnly` 重跑实窗，选配 `-Scenario workspace` 复测一项。GUI 日志在 `target/windows-qa`，每次用独立目录。实窗调试入口不编入 Release。运行便携包不需要 Node 服务，参阅[试用说明](docs/windows/START.zh-CN.md)。

从 1.7 起，提交号和时间戳保留在构建目录名中，发布附件使用 `SciDraw-<版本>-Windows-x64.zip` 等固定命名。保持 ZIP 完整并保留架构名，参阅[启动更新提醒](docs/updates.md)。

## 功能对照

共同功能、各自实窗结果、设备差异和发布前检查集中维护在[双平台功能清单](FEATURE_MATRIX.md)。新增 Windows 原生处理时，在本文件补充环境、运行命令和特殊限制。提交和接力步骤见[项目交接](PROJECT_CONTEXT.md)。

## 目录与验证原则

共享层就是 crates、packages、resources 和 apps/desktop/src。保留现有 Mac 路径，在 src-tauri 与相关 crate 内以 cfg 和目标依赖隔离系统实现。Mac 继续执行 Scripts/test.sh，Windows 不运行签名、DMG 或 Apple 框架脚本。从同一主线建立短期功能分支，共享修改在两端按相同提交验证。

在副本上用 resources/examples 的 minimal、branch、handoff、gallery、geology、science 覆盖单页、多页、快照、图表、照片、中文、连线和顺序。Mac 生成 → Win 编辑 → Mac 再开，以及 Win 生成 → Mac 编辑 → Win 再开都要记录，区分本机往返与跨机确认。参考 [渲染阈值](docs/render.md)，156 × 96 mm 的 PNG 应为 1843 × 1134 或 3685 × 2268，PDF 各边偏差须小于 0.1 mm。检查中英混排、字形、公式、边界、虚线、图片和细线。跨系统字体差异应单独复核。

## 最新验收

2026-12-21，`windows-dev` 通过 [a70d343](https://github.com/Huan-Xee/SciDraw/commit/a70d34368b0708e8de634f69df14097529e9584a) 合入 1.6。Windows 11 x64、Node 24.14.0 / npm 11.9.0、Rust 1.100.1 GNU、MinGW-w64 和 Clang / LLD 19.1.7。使用已缓存依赖。旧阶段的逐次结果保留在对应提交。

| 本轮检查 | 实际结果 |
|---|---|
| `Scripts/test-windows.ps1 -LocalTools -Offline` | 调试版退出码 0。前端 12、Node 85、WASM 重跑 21。提示包、格式和 Clippy 全目标通过。Rust 常规 258 项加原生窗口 1 项，共 259 项通过。Rust 测试内的文档 23 项和图库 4 项 Node 复测单列。 |
| Release | `cargo test --locked --release --workspace --no-fail-fast` 258 项通过。单独运行原生窗口 1 项通过，共 259 项。另跑 CLI 的 Release Clippy 通过。 |
| GitHub 干净检出 | a70d343 在 Windows 默认 `core.autocrlf=true` 的独立克隆中离线安装锁定依赖，重建 WASM、前端、原生程序及 CLI。19 个前端产物逐字节一致。当时 258 项 Rust、10 轮实窗通过，导出复核报告与本机最新回归逐字节一致。随后加测了无关宿主拒绝。 |
| 契约 | 标准脚本存储检查接受 46 例、拒绝 70 例。另将仓库全部 20 份工程、开发目录与新克隆实窗各写出的 10 份工程一起送检，累计接受 90 例、拒绝 70 例。协议 3 例接受、11 例拒绝。 |
| 回读 | main 的全部 14 份工程与 [6 份 Windows 工程](docs/verification/windows/README.md) 共 35 个画板，逐页核对文档、场景、编辑后独立回读、撤销及导出。含 300 图元、285 条连线的超大画板。 |
| 固定工程导出 | `windows_fixed_svg_exports` 对比 13 个活动画板。7 份历史 Mac 工程和 4 份 Windows 工程与归档 Mac SVG 一致。另两份与 Windows 实窗 SVG 摘要一致。Mac 已用同一文件复测。 |
| 独立印刷样例 | [fixed_exports](crates/document/examples/fixed_exports.rs) 从 8 份固定工程生成 32 份输出，Release 单次耗时 5.869 s，不含编译。其中 7 组 SVG 和两档 PNG 的调试与优化输出逐字节相同。对照 Windows 实窗，SVG 和 300 ppi PNG 逐字节相同，PDF 以 144 ppi 渲染的像素、文字及位置、路径和字体清单一致。8 组 600 ppi 尺寸、密度和非空检查通过，误标反例被拒绝。见[实测表](docs/verification/windows/README.md#固定工程印刷样例)。 |
| 窗口与导出 | ui、handoff、workspace、languages、settings、design、agent、publish、production、figures 共 10 轮通过。每轮保存、重开并导出 PDF、SVG、PNG。对照 [Mac 1.6 记录](docs/verification/build21/outputs.json)，10 组物理尺寸与 PNG 宽高相同，8 组独立绘制的 SVG 摘要相同。design、figures 有差异。Windows 直接打开主线自带的 Mac 科研工程再导出，SVG 与 Mac figures 摘要一致。 |
| 存储 | 2 项单测和 12 项集成测试通过。包括 Unicode 长路径、排他新建与替换、恢复、摘要冲突与真实目录连接点。 |
| Apple Silicon 目标 | 桌面、CLI、文档、渲染、存储、桥接和互操作的 `cargo check --locked --target aarch64-apple-darwin --all-targets` 通过。此行记录 Windows 上的交叉检查，Mac 原生结果见下。 |

### Mac 主线合并复测

2026-12-21 · Apple Silicon，macOS 27.0.1。独立检出 `1884113` 后，Mac 通过 [20 份工程、35 个画板的编辑回读与 13 项固定 SVG 对照](docs/verification/windows/README.md)。8 套固定工程的 300 / 600 ppi PNG 尺寸与 Windows 表一致，PDF 页面尺寸和字体嵌入检查通过。部分字体数量依平台而异。

首次运行 `Scripts/test.sh` 时，图库开发工具独立锁文件缺少渲染依赖。`6464eab` 仅同步该锁文件，保留 `--locked`。重跑后 Rust 245 项、前端 12 项、Node 85 项、WASM 复测 21 项和十轮实窗均通过。每轮均保存、重开并导出，SVG、PNG 文件与像素、PDF 144 ppi 渲染及文字位置均与 [Mac build 21 基线](docs/verification/build21/outputs.json) 一致。图库工具另测 3 项及 WebKit 宿主 1 项通过。

仍需两台物理设备之间的[手工编辑往返](docs/verification/windows/README.md)、跨屏缩放、输入法、键盘、剪贴板和字体差异复核。Windows 签名安装包、ARM64 和 MSVC 实窗尚未在本轮 Windows 实机验收。

### 合并后的自动检查

[`95e3422` 双端运行](https://github.com/Huan-Xee/SciDraw/actions/runs/50808970129)在同一份源码上完成两端调试构建。Windows Server 2025 x64 MSVC 的 Rust 测试通过 259 项，`native_file_panels` 需交互桌面，保留在 Windows 本机完整回归中。Mac arm64 通过 246 项。两端各通过前端 12 项、Node 85 项及 WASM 复测 21 项。21 份工程共 37 个画板、15 项同稿 SVG 对照均通过。语言识别与 PDF 字体校验见[功能清单](FEATURE_MATRIX.md)。

[工作流](.github/workflows/desktop.yml)只给临时 Windows 运行机准备系统组件。首次检查发现该镜像缺少中文 OCR，预装 Xpdf 也不支持测试使用的 Poppler 参数。现为 Server 2025 build 26100 取用微软官方介质中的中文 Basic 和 OCR 组件，按固定字节范围和 SHA-256 校验，使用本地源安装。更换系统构建号或介质时重新核对文件名、位置、长度及摘要。Windows 本机开发按上面的环境说明准备依赖。

## 已验证的行为和限制

### 新电脑、文件和恢复

- 从 GitHub 克隆 00391aa 后，Windows 默认 `core.autocrlf=true` 改写了嵌入的提示文本，19 个前端产物仅 12 个匹配。5f19e89 修正后，独立克隆实测 19 个均逐字节相同。完整回归又发现开发说明书中的 CRLF 使两个桥接契约测试找不到 JSON 代码块。现已在 [.gitattributes](.gitattributes) 固定 Markdown 和 draw.io 等嵌入资源行尾，并单测 Windows 编辑器写出的 CRLF。无需更改全局 Git 设置。
- GNU 工具在含空格和中文的源码目录中曾链接失败。脚本选取同一目录的 8.3 路径并使用 clang 和 lld。工程文件本身支持 Unicode。3a085ab 用扩展长度路径修复深层目录中保存版本和旧稿标记的 Win32 错误 3。超过 260 字符的路径已通过新建、冲突拒绝和替换测试。
- [Windows 平台模块](apps/desktop/src-tauri/src/windows/platform.rs) 负责 Win32 原生窗口与本机偏好。应用支持通过绝对路径打开工程或插件。完整脚本在交互式桌面额外跑 `native_file_panels`，普通 cargo test 会跳过这一项。测试仅向自身对话框输入合成路径，核对中英文、希腊字母、空格、自动补 .pdf、打开和另存取消、原件及进程工作目录不变。测试回调不编入应用，实窗 QA 不写真实偏好或剪贴板。
- Windows 临时测试目录中的 NTFS 连接点不能作为恢复根目录或授权输出目录。经连接点访问的下级输出目录也被拒绝。此项用 PowerShell 7 创建仅指向测试目录内部的连接点，须在普通 Windows 用户环境运行。

### 授权与识图

- 首次 Windows Release 回归有两项 CLI 子进程测试失败。发布版会拒绝将 Cargo 测试程序识别为桌面宿主，调试版才接受指定测试父进程。[集成测试](apps/cli/tests/bridge.rs)现按实际便携包布局创建独立测试目录，运行同一构建的 CLI 和隔离测试宿主，校验实际命令、stdio 进程、旧实例变量优先级和撤销。另测无关宿主被拒绝且处理函数未被调用。产品端的身份鉴别和授权范围未改。

- [本机管道](crates/bridge/src/windows.rs) 拒绝远程客户端，按用户 SID 和登录会话隔离。访问控制表限制管道与临时内存映射，连接时校验进程路径、PID、启动时间和用户。独立 CLI 绑定调用方，stdio 会话按进程区分。复用 Mac 的挑战、消息认证和长度限制。普通用户桌面上测试，不因受限沙箱拒绝命名管道而放宽权限。设计参考 [Microsoft 命名管道访问控制](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)。
- [授权输出](crates/storage/src/windows/output.rs) 绑定本机卷和目录文件标识，写入时持有父目录链，拒绝重解析点、网络路径、设备路径及备用数据流。默认关闭桥接，授权和撤权经过相同的 Workspace 检查。
- PDF 选区的左上原点、磅值、图片方向、中文与英文流程图读回通过。WinRT 按词返回矩形，合并时需按行和横向位置排序，不能只按字顶端高度排序。系统没有返回置信分值，识别结果标为待确认。本机有 en-US、zh-CN OCR。图像识别和论文文字层提取各自独立。
- WinRT 在原尺寸未返回文字时尝试缩小后识别，并还原坐标。实测简体中文和英语，全图与局部。其他五种界面在缺少 OCR 包时验证提示和切换，尚无对应文字识别结果。

### 便携包和性能

a70d343 的本机未签名 x64 ZIP 为 20,244,110 字节。根目录是 GUI 应用，CLI 在 bin 下，避免大小写冲突。附 GNU 构建使用的 WebView2Loader.dll。包只在本机生成，SHA-256 为 `065ca867928aaace3317205bd10e9f83c226e4540e0bafa1360eb38452faa3e8`。打包写入构建时间，重新构建应检查自己的清单。

两轮独立解压到含中文与空格的新目录，核对清单中 16 项，隔离数据，只保留系统 PATH。四画板 science.scidraw 至标题出现耗时 1,896 ms，主进程工作集 67.8 MiB。两画板 design.scidraw 为 1,502 ms、67.2 MiB。均为单次观测，不含 WebView2 子进程，标题出现时间不能代表首帧。默认桥接不可达，窗口正常退出，原件摘要不变。另用[命令行复核](Scripts/verify-packaged-cli.py)验证七种语言的版本、帮助、13 项工具的输入输出声明、stdio 握手、拒绝无效请求及后续 ping。该脚本不发起文档修改。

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
