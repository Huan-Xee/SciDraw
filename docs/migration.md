# 从旧桌面端迁移到 Rust

SciDraw 1.0 的正式应用已由 Rust 和 Tauri 2 构建。本次清理移除了旧 Swift 包、并行桌面程序、旧命令行程序和单独的测试入口。运行 [构建脚本](../Scripts/build.sh) 与 [回归脚本](../Scripts/test.sh) 即可，不需要旧版应用。macOS SDK 仍用于调用系统窗口、字体和绘图框架。

## 旧工程和未保存稿

- 以前的 `.scidraw` 和 `.sfig` 可在「文件 → 打开」中读取。首次保存 `.sfig` 时请选择新的 `.scidraw` 文件。应用不会写回旧格式。
- 以前的恢复记录按副本打开，保留旧记录。恢复只包含已提交的操作，待确认的 AI 提案和授权不会随图稿恢复。磁盘原稿被外部修改后，保存会提示冲突。
- 工程内的插件快照可以继续显示、打印和导出。安装匹配原快照的插件后，参数恢复可编辑。其他对象仍能单独编辑。
- 外部助手应从「外部 Agent」重新复制本机 [MCP 配置](bridge.md#mcp-stdio)，指向新应用内的 `scidraw` 命令。旧工具名的兼容入口沿用相同的配对和范围检查。

## 回归覆盖

旧套件有 19 个测试方法。以下按原来的测试分组列出承接它们的 Rust 用例。同一条断言只需在对应引擎中维护。

| 原测试范围 | 现有验证入口 |
| --- | --- |
| 连接与协议 2 项 | [请求格式和示例](../crates/bridge/tests/contract.rs)、[真实命令行和两个独立 MCP 会话](../apps/cli/tests/bridge.rs)，含实例隔离、重连和错误码 |
| 渲染 9 项 | [SVG、PDF、PNG、曲线边界和预检](../crates/rendering/tests/export.rs)、[路径命令数上限](../crates/rendering/src/geometry.rs)、[PDFKit 页框和多语种文字选择](../apps/desktop/src-tauri/src/paper.rs) |
| 归档与 JSON 3 项 | [归档兼容性](../crates/archive/tests/compatibility.rs)，含路径、压缩边界、校验清单损坏、重复键与嵌套上限 |
| 插件与保存 5 项 | [插件声明](../crates/packages/tests/packages.rs)、[工作区](../apps/desktop/src-tauri/src/workspace.rs)、[原子保存和链接处理](../crates/storage/tests/projects.rs)，含冲突版本、卸载、重装和快照 |

另有两类端到端检查。工作区测试在独立目录内保存、重开工程，验证人工确认的双分支图、地学模板及保存冲突后的恢复。实窗测试由 [Tauri 测试入口](../apps/desktop/src-tauri/src/qa.rs) 启动，覆盖鼠标操作、吸附、插件、外部助手接力、多画板、投稿工具、版本恢复和导出。保留的历史工程、SVG、PNG、PDF 用作比对数据。

历史验收报告中的命令和截图对应当时的版本。当前复测入口为 `./Scripts/test.sh`，需要 macOS 图形会话。系统 PDFKit 会直接检查导出 PDF 的文字选择和物理尺寸。若安装了 Poppler，还会比对参考 PDF 的词坐标和字体嵌入情况。
