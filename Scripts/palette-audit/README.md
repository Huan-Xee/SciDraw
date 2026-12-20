# 侧栏图形核对

仅供开发阶段使用。SciDraw 的启动、编辑、构建和导出均不调用此工具。

在已安装 draw.io 32.7.4、稳定版 Rust、Xcode 命令行工具和 Python 3 的 Mac 上，从项目根目录运行下列命令。需要本地图形会话。首次使用时用 Cargo 获取[独立工具包](../../tools/scidraw-dev/README.md)的锁定依赖。已缓存这些依赖时可省略第一行。

```sh
cargo fetch --locked --manifest-path tools/scidraw-dev/Cargo.toml
python3 -B Scripts/palette-audit/export.py
```

程序会在 `/private/tmp` 下新建独立目录并打印路径。也可以在命令末尾给出该目录下的新输出路径。已有同名文件时程序退出，避免覆盖旧记录。

## 统计口径

从本机 `/Applications/draw.io.app` 读取 Web 版资源并核对哈希值，随后在临时、无持久存储的 WKWebView 内实例化内置侧栏的各个面板，包含折叠和可选面板。CSP 禁止网络请求，页面仅能读取临时资源目录。工具不运行 Electron 主程序和预载脚本，不读取用户自己的图形或配置。[Rust 宿主](../../tools/scidraw-dev/src/bin/palette-host.rs)在临时目录离线编译，只接收主页面依次发出的条目和图形消息。编译产物、临时网页及本机脚本副本在运行完成后清除。

- `entries.json` 的 `palettes` 记录面板标识、名称及各自的 `offset` 和 `count`。`rows` 每项对应一次侧栏条目工厂调用，组合图形计一次。同一图形出现在不同面板会分别计数。搜索、用户临时收藏和外部图形库不计入。
- `rendered.json` 的第 i 项与 `rows[i]` 对应，按原有对象关系生成 SVG 字符串。带格式的标签压为纯文本。内置链接图像用 `file:///img/` 标记相对资源名，需从本机应用归档匹配。请勿将这些字符串当作可信的网页脚本或将临时上游资源直接打包。时间戳示例的文字和 SVG 自动生成的标识会随运行变化。
- 当前版本应返回 504 个面板、13,989 项，包含名为 Spacer 和 Spacing 的两个空白占位项。这个数只代表参考侧栏条目。SciDraw 的可用组件数和覆盖率应在转换后另行测量。

## 转换与核验

仓库已包含转换后的矢量数据，构建应用无需再执行。更新离线图库时，在项目根目录用 Python 3 与 fontTools 4.60.2 执行下列命令。将目录参数换为上一步打印的路径。转换会更新 packages/shapes/diagram.json、resources/ShapeNotices.txt 和 docs/verification/shapes.json。原始的 SVG、JavaScript 和 Electron 文件不会随应用打包。

```sh
python3 -B Scripts/generate_shapes.py /private/tmp/scidraw-audit-示例
node --test Tests/library.test.cjs
cargo run --locked --offline --release --manifest-path tools/scidraw-dev/Cargo.toml --bin audit-shapes -- /private/tmp/scidraw-audit-示例/rejected.json
```

程序对变换后的路径、视框与样式计算固定标识。端口与标题由 SciDraw 按原生节点提供。生成物仅保留受限绘图指令和元数据。exclude.json 记录本机白底渲染检查中需要排除的空白和过淡图形。新增来源时应核对来源条款、比较旧标识与新标识、检查 SVG 导出及像素报告，并复跑窗口验收。
