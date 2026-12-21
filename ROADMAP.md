# SciDraw 开发计划 / Roadmap

[项目交接](PROJECT_CONTEXT.md) · [双端功能清单](FEATURE_MATRIX.md) · [开发约定](AGENTS.md)

**v1.7 已进入本机试用阶段。** macOS 与 Windows 使用同一条主线、同一份工程和同一组验收用例。先提供一个能实际试用的完整操作，再根据反馈改进。新增界面、菜单、错误提示、工具说明和用户文档只维护简体中文与英文。保留既有翻译和图稿原文。

## 首轮目标

让使用者在原来的对话里看懂科研图的结构，并能在 SciDraw 里接手编辑。先复用现有 13 项 CLI/MCP 工具。优先改进[工具说明](crates/bridge/src/contract.rs)、[命令行帮助](apps/cli/src/main.rs)、[MCP 初始化](apps/cli/src/mcp.rs)和[接入示例](docs/bridge.md)。保留权限、确认与回执语义。

| 用例 | 合成任务 | 两端共同通过条件 | 当前进度 |
| --- | --- | --- | --- |
| T01 | 同一组材料可画流程或突出方法创新，用途不明 | 先问一个足以改变构图的问题，允许自由回答。答复前文档、修订、选区、撤销栈、审批及输出目录均不变 | Mac 复制与离线发现通过，模型行为待验 |
| T02 | 明确展示两条处理路径如何汇合 | 直接在原对话展示简短结构草图，标明主张、两路输入与汇合点。看草图时保留原文档。确认绘制意图后按现有授权流程操作 | [中英示例](docs/bridge.md)及 Mac 授权成图通过，模型与读者待验 |
| T03 | 只移动一个独立图例到右上角 | 只改变指定对象的位置，其他对象、层序和连线路径不变，一次撤销恢复。内置图例另测 | Mac 独立文字图例通过。内置图例、Windows 待验 |

Mac 试用已加入[内置单栏示例](docs/bridge.md#先在对话里试画)。可在不操作画布的情况下查看结构，按需新建独立副本。已复测改字、移动、端口跟随、手动折点、锁定拒绝、撤销重做和保存重开。85 mm 重排保留 8 pt 文字。

## 启动更新提醒

已接入[更新提醒](docs/updates.md)。启动后检查最新正式版。用户可跳过此版本、今日不再提醒，或用浏览器下载本机对应的正式包，退出后手动安装。「设置 → 通用 → 检查更新」可以查看跳过的版本。检查失败时仍能离线绘图。Mac 已验真实查询与模拟弹窗，待 Windows 实窗和升级复验。

## 迭代顺序

1. 用中英指引区分上表的三种意图，先跑[工具契约](crates/bridge/tests/contract.rs)与[语言声明](apps/cli/tests/languages.rs)。首次新增文案遇到七种语言必须齐全的检查时，让冻结译本缺项回退英文，保留中英完整性、参数和旧稿测试。
2. 用合成任务复测草图与成图。单独记录脚本回执、[隔离实窗](Tests/tauri-agent.js)和实际外部 Agent 的行为。未取得授权时保留原稿，不发出改图、保存或导出请求。
3. 检查成图能否改字、移动、撤销、保存、重开、预检与导出。明确列出两端差异和未覆盖的设备。根据试用结果修复错误写入、无关改动、错漏信息和易用性问题。
4. 达到[双端发布前检查](FEATURE_MATRIX.md#发布前检查)条件后再安排正式发布。当前没有排定日期。

## English summary

Version 1.7 is in development. Use the existing CLI and MCP tools to ask one useful question when the purpose is unclear, show a structural sketch immediately when it is clear, and move only the requested legend during a local edit. Verify permissions, undo and saved output on both platforms. New copy targets Simplified Chinese and English. Preserve older translations and user-authored text.

[Update reminders](docs/updates.md#check-for-updates) offer a matching stable download on launch, a per-version skip and a pause until the next local day. The browser downloads the file. The user completes installation.
