# Windows 移植与验收

## 基线与开发环境

2026-12-21 · `windows-dev` · 从 `main@9508027`（1.5.0 build 20）分出。首次接手先读 [AGENTS](AGENTS.md) 和 [项目现场](PROJECT_CONTEXT.md)。已有仓库先 fetch 并核对分叉。新设备在分支发布后可执行

```powershell
git clone --branch windows-dev https://github.com/Huan-Xee/SciDraw.git
Set-Location SciDraw
git branch -vv
git status -sb
```

优先复用 Rust + Tauri 2、React 19 + TypeScript、Zustand、Vite、Rust/WASM 和系统 WebView2。本机 Windows 11 x64，已有 MinGW-w64 和 WebView2，缺 npm、Rust、MSVC 和 Windows SDK。先在隔离工具目录试用 GNU Rust 与 Node 24，保留 MSVC 验证项。开发需要 Node 22.13+、npm、Rust stable、wasm32-unknown-unknown。运行成品不依赖 Node 服务。不要提交本机工具链或代理设置。

| 范围 | Mac 现状 | Windows 目标和验收 |
|---|---|---|
| 文档与存储 | v1 归档、历史和恢复，Darwin 排他重命名 | 同一编解码器，验证 Unicode 路径、新建不覆盖、冲突保护、故障恢复及多画板往返。 |
| 桌面 | Tauri / WKWebView、AppKit、系统偏好 | WebView2、原生对话框、用户独立配置。沿用工作台，Ctrl 对应 Command，Alt 对应 Option。输入法、文本撤销与画布命令互不抢占。 |
| 绘图 | 共享几何和 WASM、SVG 预览 | 实窗创建、选择、拖动、缩放、编辑文字、连线、吸附、撤销重做、保存重开。比较普通与高 DPI 下的毫米位置。 |
| 出版 | SVG、Quartz PDF 和 PNG、Core Text | 复用校验和 SVG。PDF 检查页框、嵌字、文字和图像对象。PNG 检查透明度、300/600 ppi 和尺寸。对比实际样例与字体替代，禁止整页栅格化 PDF。 |
| 扩展 | 模板、SVG/draw.io、表格、照片、Vision、PDFKit | 先验证纯 Rust 逻辑，再接解码和离线 OCR。未支持格式需明确提示，不能私自上传原稿。 |
| 外部工具 | 13 个工具，Unix socket 和进程身份验证 | 复用 contract。具备同用户限制、对端身份、授权目录绑定和撤权测试前关闭入口，不用裸 TCP 替代。 |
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
- WinRT 在原尺寸未返回文字时尝试缩小后识别，并还原坐标。实测简体中文和英语，全图与局部。其他五种界面在缺少 OCR 包时验证提示和切换，尚无对应文字识别结果。论文 PDF 文字层暂用粘贴文本。
- `cargo test --locked --workspace --no-fail-fast` 216 项通过，Clippy 全目标拒绝警告检查通过。后续识图调整另跑 3 项通过。前端 9 项通过。Apple Silicon 目标复查桌面和 CLI 的全部目标通过。仍须在 Mac 上链接、启动与回读。
