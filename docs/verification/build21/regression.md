# SciDraw 1.6.0 构建 21 发布前回归

**2026-12-21 通过。** 在 Apple Silicon、macOS 27.0.1（26A434）上，从包含未跟踪模块的工作区提取独立副本，按锁文件安装依赖，重新生成 WASM、桌面应用和 CLI。对照版本为本地标签 `v1.5.0`（`9508027`）。本轮保留构建 21，改动限于测试、独立工具锁文件、示例打包和文档。[发行包](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0)采用本机临时签名，未经 Apple 公证。

## 测试结果

| 范围 | 实测 |
| --- | --- |
| 编译及静态检查 | Rust 1.100.1、Node 26.4.0、npm 11.17.0、Python 3.9.6。TypeScript、Vite 生产构建、rustfmt、Clippy `-D warnings` 均通过。 |
| 自动测试 | Rust 调试与 Release 配置各 229 项，均无失败或忽略。前端 10 项、Node 85 项、真实 WASM 网格与对齐复测 21 项。Rust 契约测试内另有文档 23 项、图库 4 项 Node 复测，未合并计数。 |
| 工程和协议 | 论文模板可重建。独立存储校验接受 38 例、拒绝 70 例。另将 14 份仓库工程、1 份预览工程和两版实窗保存的 19 份工程送检，累计通过 82 次正例校验，全部 70 个反例仍被拒绝。协议接受 3 例、拒绝 11 例。 |
| 实窗 | [十轮 Tauri/WebKit](../../../apps/desktop/README.md)全部完成保存、重开、文档比较及 PDF、SVG、PNG 导出。覆盖工作台、接力、多画板、语言、设置、设计、外部工具、论文导出、生产工具、科研图表及照片。 |
| 图库 | 独立工具 3 项单测及 1 项 WebKit 测试通过。12,751 个矢量图形白底渲染，错误、低对比度及拒收均为零。三份图标与仓库原件逐字节一致。 |
| CLI 与 MCP | 独立 stdio 客户端和官方 TypeScript SDK 1.30.0 分别在合成工作区实际调用 13 个工具。打包后的 CLI 在七种语言下逐一验证帮助、版本、握手、13 个工具的输入与输出声明及 4 个无效调用。 |

[设计实窗](../../../Tests/tauri-design.js)补测了单击在指针处按默认尺寸放置、系统取消拖绘后松手不写入、取消下一次绘制后仍可撤销和重做上一图形。浅色与深色窗口均跑过设计场景。快捷键冲突、输入法合成、改键、恢复及设置不改图稿修订号均通过。

[WASM 手势测试](../../../Tests/design-wasm.test.cjs)对每个图库图形做四向拖绘，共 51,004 次。检查 Shift 临时切换、网格、边界及预览与提交参数。另在 6 个旋转角、5 个倾斜角、4 个翻转组合、8 个缩放柄及 4 个比例锁与 Shift 组合下测试。3,840 次缩放的对侧锚点每轴偏移均小于 0.000501 mm，锁定位置后相同操作全部被拒绝。

## 导出对照

[逐场景结果和 SHA-256](outputs.json)中的 `differingBaselineFields` 均为空。九个共同场景与 1.5.0 同机重跑的结果一致。新增的 `design` 与 1.6 构建 21 预览示例对照。各场景均检查当前画板尺寸和输出分辨率。

- SVG 和 300 ppi PNG 逐字节相同。PDF 由 Poppler 以 144 ppi 渲染，像素相同，提取的文字和位置相同。工作台、多画板、设计三组没有可提取文字。
- 设计示例为 156 × 96 mm。PDF 未检出位图，SVG 保有矩阵、渐变和透明度。按 300 ppi 用 Poppler 和 librsvg 分别渲染 PDF 和 SVG，均为 1,843 × 1,134 像素。与原生 PNG 比较，每个 RGB 通道平均绝对差均低于 0.12 / 255。
- 单独开启 CoreGraphics 详细日志，确认 PDF 解析错误来自损坏输入的拒绝用例 `raster::tests::rejects_broken_inputs_and_invalid_bounds`。该用例通过。

## 画布计算耗时

两版使用同一[基准脚本](../../../Scripts/benchmark-canvas.cjs)和各自的 Release WASM。300 个图元、285 条边，每版三轮交替运行，每轮预热 5 帧、采样 60 帧。表中是三轮中位数的中位数，含桥接和序列化，不含 WebKit 排版及屏幕绘制。

| 操作 | 1.5.0 | 1.6.0 |
| --- | ---: | ---: |
| 增量拖动 | 0.386 ms | 0.423 ms |
| 单节点选区更新 | 0.015 ms | 0.019 ms |
| 选线复用路由 | 0.017 ms | 0.017 ms |
| 缩放复用路由 | 0.669 ms | 0.682 ms |

本机增量拖动增加约 0.037 ms（约 10%），末帧返回数据从 1,482 增至 2,809 字节。后续优化可优先复查手柄和选区返回内容。

## 发行文件

应用文件合计 24,706,399 字节。主程序与 CLI 均为 arm64，签名验证通过，仅链接系统库。镜像通过校验、只读挂载、七语言资源检查及逐文件比对。Finder 窗口 560 × 372 点，仅显示 SciDraw 和 Applications。从镜像取出应用，在两个独立数据目录分别冷启动，打开四画板示例和新设计工程。窗口标题正确，关闭后两份文件均未改变。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `SciDraw-1.6.0-macOS-arm64.dmg` | 17,247,806 | `046ce187ee3ab65845cd8792604a9ee15efecff63a96f94fd485b2ae111d6717` |
| `SciDraw-1.6.0-Examples.zip` | 382,678 | `4c0a9b5242b2d958d7214beddec5fc60f7424c9b602036766a75237017a06cf7` |

[原预览校验值](verification.txt)只适用于原预览包。重新生成镜像时应重新计算校验值。

## 修复及复测

- [图库工具锁文件](../../../tools/scidraw-dev/Cargo.lock)仍引用 1.4.0，导致独立工具无法按 `--locked` 构建。仅更新三个本地包至 1.6.0，并在[主测试脚本](../../../Scripts/test.sh)加入该锁文件检查。
- 原示例 ZIP 未标记中文文件名的编码。macOS 能解压，Python 默认读取时出现乱码。[打包脚本](../../../Scripts/package-macos.sh)改用标准库写入 UTF-8 标记，经 Python 与 macOS ditto 分别解压，目录、文件名及五个文件内容均与原件一致。

在仓库根目录的 macOS 图形会话执行下列命令。需安装 wasm32-unknown-unknown 目标、Python jsonschema、librsvg 和构建依赖。脚本使用隔离的测试工作区。另见[独立工具](../../../tools/scidraw-dev/README.md)和[可选 SDK 实窗复测](../../../apps/desktop/README.md)。

```sh
set -e
export SCIDRAW_PRODUCT_DIR="$(mktemp -d)"
npm --prefix apps/desktop ci --no-audit --no-fund
./Scripts/test.sh
cargo test --release --locked --workspace
node --experimental-strip-types Scripts/benchmark-canvas.cjs
./Scripts/build.sh
./Scripts/package-macos.sh
```

实窗操作由调试版派发合成事件。发行版另做冷启动及 CLI 核验。未在其他系统版本、其他设备、真实触控板和第三方 AI 产品上逐一验证，未调用外部模型。当前系统对部分 hdiutil 子命令给出弃用提示，本轮制包和挂载均成功。
