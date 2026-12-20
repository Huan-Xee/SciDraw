# SciDraw 图库和图标开发工具

这是 macOS 上独立的 Rust 工具包。生产应用不打包这些命令。请在仓库根目录执行，第一次构建需下载依赖，后续可为 Cargo 加上 `--offline`。

~~~sh
manifest=tools/scidraw-dev/Cargo.toml
cargo fetch --locked --manifest-path "$manifest"
cargo test --locked --manifest-path "$manifest"
cargo test --locked --manifest-path "$manifest" --test host -- --ignored
~~~

最后一条命令需要 Mac 图形会话。它用临时合成页面测试 WebKit 的消息顺序、非 ASCII 内容和输出防覆盖，无需安装 draw.io。完整离线侧栏导出另见[侧栏核对步骤](../../Scripts/palette-audit/README.md)。

## 生成应用图标并核对

~~~sh
out=$(mktemp -d)
cargo run --locked --manifest-path "$manifest" --bin icon -- "$out"
cmp "$out/docs/icon.png" docs/icon.png
cmp "$out/resources/SciDraw.icns" resources/SciDraw.icns
cmp "$out/apps/desktop/src-tauri/icons/SciDraw.icns" apps/desktop/src-tauri/icons/SciDraw.icns
~~~

工具按每种尺寸重新绘制原生矢量路径，再调用系统 `iconutil` 输出图标。不同 macOS 版本的编码结果可能有差异。要更新三份仓库资源，可在核对后将输出目录改为仓库根目录。

## 在白底检查所有图库矢量图形

~~~sh
out=$(mktemp -d)
cargo run --locked --release --manifest-path "$manifest" --bin audit-shapes -- "$out/rejected.json"
cat "$out/rejected.report.json"
~~~

审计工具读取 Rust 内置图库，逐条生成图元、校验 SVG，并用正式导出器的 Quartz 绘制逻辑在白底上渲染。最长边固定 152 像素，`peak` 是单像素 RGB 通道相对白色的最大差值，`ink` 为折合全对比度的像素数。峰值低于 48 或墨量小于 20 时记为过淡。峰值低于 8、墨量小于 1 或渲染出错时另列入拒收清单，进程返回 1。此操作只生成报告，未修改图库和排除规则。
