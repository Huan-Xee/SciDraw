# 在本机用 CLI 和 MCP 改图 · SciDraw 1.7 开发版

本版支持打开的 SciDraw 工作区。多个版本并存时，仅在当前使用的版本中开启连接。更新后在新版「外部 Agent」面板重新复制 MCP 配置，确保命令行路径指向新版应用。外部连接默认关闭。只在准备交给外部客户端的图稿里启用它。已经发出的内容可能由客户端传给模型。退出或断开不会删除对方已经收到的数据。

SciDraw 1.7 沿用 13 个以 `scidraw_` 开头的工具。以前的工具调用名称可作为输入别名，仍需通过同样的参数和权限检查。旧配置中的程序路径必须更新，首次连接需要重新配对。

## 先在对话里试画

**不连接 AI 也可试用。** 在「外部 Agent → 先看结构草图」展开「预览 85 mm 单栏草图」。此处显示随应用附带的合成图，不会读取或修改当前图稿。点「用此示例新建图稿」后按常规流程处理未保存的修改，打开独立副本。选中底部「共享项图例」改字或拖动，按撤销复原。保存时选择新的文件位置。示例保留 8 pt 文字和 5 条连线，修改采样带参数需安装内置的地学示例插件。

[中文单栏示例](../resources/examples/structure-85.zh-CN.scidraw) · [预览](../apps/desktop/src/editor/structure-85.zh-CN.svg) · [英文单栏示例](../resources/examples/structure-85.en.scidraw)

进入「外部 Agent → 先看结构草图」。可复制[中文指引](../apps/desktop/src/editor/drawing-guide.zh-CN.txt)并附上自己的材料，也可展开「用同一份材料试两种问法」。分别把两个示例粘到新的 AI 对话中。示例只复制文字，桥接可保持关闭。绘图指引由外部模型执行，SciDraw 负责工具调用的权限和事务检查。

1. **画项目框架图**。用途未定，先问一个会改变构图的问题。例如“读者最需要理解采集到输出的流程，还是两个分支如何复用数据？”说明各自布局、推荐理由并接受自由回答。回答后直接沿用决定。
2. **突出算法创新**。用途明确，直接展示结构。下例给审稿人看第 14–25 项如何被两路复用。图例同时给出编号，让灰度读者也能辨认。单次预测和评分表另列。

~~~text
      A      B      C     D
    1–6    7–13  14–19 20–25
    □□□□□□ □□□□□□□ ■■■■■■ ■■■■■■
            ├── 全局 1–25  ──┐
            └── 局部 14–25 ──┴→ 拼接 → 输出特征
    ■ 两路共享
~~~

3. **只把图例移到右上角**。先打开[合成工程](../resources/examples/structure.scidraw)的副本，选中左下角独立文字，再按下文配对，选「预览后确认」。用 `context` 的范围，仅提交 `node.move`，目标左上角为 `[156,4]` mm。批准后用 `result` 查回执，再撤销一次。图表内置图例没有独立对象时停止，不能移动整张图表。

需要从空白画板复现成图时，在「管理插件」安装随附的地学示例，在 200 × 72 mm 空白画板配对，替换[示例请求](../resources/examples/structure.json)的文档、修订、范围和请求编号。示例组件不附带求和公式。打开现成工程查看和移动图例无需安装插件。仅看结构时不要发送示例请求。`create` 会切换工程，`change` 的 preview 会生成审批单。

## Sketch in the current chat

**Try a drawing offline.** In External Agent, expand **Preview an 85 mm single-column sketch**. The bundled [example](../resources/examples/structure-85.en.scidraw) opens as a [read-only preview](../apps/desktop/src/editor/structure-85.en.svg) until you choose **Start a new drawing from this example**. Save any pending work when prompted. You can rename or move the legend at the bottom of the new drawing, undo and save a separate copy. Editing the sampling band parameters requires the bundled geology plug-in.

In External Agent, choose **Copy drawing guide** or try the two sample requests in separate chats. Leave the bridge off. The [English guide](../apps/desktop/src/editor/drawing-guide.en.txt) is also available as `instructions` in `scidraw help --lang en --json` and the MCP initialize response. The external model follows the guide. SciDraw checks permissions and transactions.

For a project diagram with an ambiguous audience, ask one question about the choice of layout, explain the recommendation and accept a free answer. For the method request, immediately sketch a single row of 25 cells. Branches using 1–25 and 14–25 join at concatenation. Leave the single prediction and scores out of the main figure. Sketching requires no document switch or proposal.

To test a local edit, open a copy of [structure.scidraw](../resources/examples/structure.scidraw). Select only the lower-left legend, pair with preview approval and request a single `node.move` to `[156,4]` mm. Review the proposal, approve and check the receipt, then undo once. Leave the other objects and all five connectors intact. Never move a whole chart for a built-in legend.

### 选择工具语言

在「外部 Agent」复制配置时，启动参数会包含当前界面语言。语言代码为 `zh-CN`、`zh-Hant`、`en`、`fr`、`ja`、`de`、`es`。更换语言后，重新复制配置并重启客户端可更新工具说明。CLI 优先采用 `--lang`，其次依次读取 `SCIDRAW_LANG`、`LC_ALL`、`LC_MESSAGES`、`LANG`，系统语言不受支持时使用英语。工具标识、字段、文件名、图稿正文和插件提供的名称保持原样。

### 图表和实验照片的读取范围

授权读取图表会返回工程内保存的表格副本，包括选择保留的未绘制列。分享前请在「编辑数据与图表」中核对列。照片的尺寸、标注与标定参数属于图稿内容。读取和预览不会传回照片像素。单独授权的保存和导出会将照片写入本机文件。通过「AI 论文识图」手动发送选区给本机视觉模型是一个单独操作。[识图与审核指南](../GUIDE.md#用-ai-识图和局部改图)

## 先验证连接

1. 在工作台选中示例的「区间采样带」。从外部 Agent 面板启用连接，复制随附的 scidraw 绝对路径。
2. 在同一个终端设定下方的 SCIDRAW，路径带空格时保留引号。运行 doctor 可检查可达性，不触发配对，不读取文档。
3. 首次运行 context 将返回 PAIRING_REQUIRED。核对窗口内待配对的客户端及选区，通常用「预览后确认」，再运行同一命令。只读授权可以查询。要看到图像，还需勾选「读取预览图」。
4. 核对返回中的 documentId、revision、scope、selection 和 permission。scope 限制可改动的对象，permissions 列出额外授权。切换选区后需要重新授权。

~~~sh
SCIDRAW="/请替换为实际路径/SciDraw.app/Contents/MacOS/scidraw"
"$SCIDRAW" help --lang en --json
"$SCIDRAW" doctor --json
"$SCIDRAW" context --json
"$SCIDRAW" catalog --query 采样 --json
"$SCIDRAW" schema change --json
~~~

应用按本机进程区分来源。CLI 以直接父进程为单位，同一终端启动的子命令可能共用授权。不要将该终端交给不信任的脚本使用。另开一个终端、用独立脚本启动或让工具每次重建 shell，都可能形成新身份。MCP 每个持续运行的 stdio 进程是一个单独客户端。重启桥接或应用须重新配对。

## 四项独立授权

每次连接的额外权限默认都关闭。只勾选这次工作所需的项目。要停止访问，可在「外部 Agent」撤销该连接或断开全部连接。切换选区、关闭桥接或重新配对后，不要复用旧的授权信息。

| 选项 | 允许的范围 |
|---|---|
| 读取预览图 | 各访问方式均可单独开启。只渲染授权对象，或本次连接提交的待审批方案。 |
| 新建工程 | 「受限直改」下可从空白画板或已安装的模板开始。有未保存的修改或待处理提案时会停止。 |
| 保存工程 | 「受限直改」下允许保存全部画板。已绑定工程可更新原件，首次保存需要在配对时由用户选择文件夹。 |
| 导出当前画板 | 「受限直改」下可导出整张当前画板，包括选区外的图形与照片。只能在用户指定的文件夹内新建文件。 |

### 新建、预览、保存与导出

先取得 `context`。下面四个命令中的 `doc-7`、`41`、`8` 分别代表当前的 `documentId`、`revision`、`selectionVersion`。每次都要替换为同一份最新上下文里的值。写入还要传唯一的 `requestId`。示例相互独立。

~~~sh
"$SCIDRAW" create --document doc-7 --revision 41 --selection-version 8 \
  --request-id draft-1 --title "Figure 2" --width-mm 156 --height-mm 96 --json

"$SCIDRAW" preview --document doc-7 --revision 41 --selection-version 8 \
  --ids n12 --format png --json

"$SCIDRAW" save --document doc-7 --revision 41 --selection-version 8 \
  --request-id save-1 --directory-handle "$HANDLE" --file-name Figure2.scidraw --json

"$SCIDRAW" export --document doc-7 --revision 41 --selection-version 8 \
  --request-id export-1 --directory-handle "$HANDLE" --file-name Figure2.png \
  --format png --ppi 600 --json
~~~

- **新建**　宽高单位为毫米，每边 10 至 1000。可用 `--template-type` 指定组件目录中类型为模板的条目。成功后，旧文档的其他连接和回执失效。当前连接须重新获取 `context`，按新 `scope` 编辑。
- **预览**　省略 `--ids` 可请求当前允许的全部对象。若含实验照片，请用 `--ids` 缩小到其他对象。加上 `--proposal-id demo-001` 可在批准前查看该提案。默认 PNG 最长边 960 像素，支持 SVG。返回画板和对象坐标。CLI 在 `data` 中返回 Base64。MCP 把 PNG 放入独立的 `image` 内容块，元数据保留在 `structuredContent`，SVG 数据保留在 `data`。
- **保存**　当 `permissions.saveTarget` 为 `new` 时，将 `permissions.directoryHandle` 原样作为 `$HANDLE` 传入。它只在该连接中有效。变为 `bound` 后省略目录句柄和文件名。遇到 `changed` 时请在桌面核对文件并重新配对。若 `historyComplete` 为 `false`，本次写入已完成，但历史版本记录不完整。
- **导出**　支持 PDF、SVG、PNG。仅 PNG 接受 `--ppi 300` 或 `--ppi 600`，默认 600。预检存在错误时停止。成功时返回文件名、字节数、尺寸及检查统计，不扩大读取授权。
- **文件名**　只能传单个文件名，禁止路径。无后缀时会补上格式对应的后缀。首次保存和导出不会覆盖同名文件。更新已绑定的工程前会核对原件。内容未变化的重试请复用同一请求编号，可用 `result` 查询回执。每次连接保留最近 500 个请求的回执和仍待审批的回执。

## 给选中节点增加一个分支

在编辑器中选中带有输出端口的节点。让客户端请求连接，选择「局部重绘 · 可增删，逐次确认」。默认的「预览后确认」和「受限直改」保留原有边界。选区为空时不显示局部重绘。

1. 客户端获取 `context`，确认 `permission` 为 `redraw`。参考[局部重绘示例](../resources/examples/redraw.json)，替换文档、修订、选区版本、已有编号 `selected` 和端口。根据画板空白位置调整 `atMm`。`$check` 只在本次操作中引用新对象。
2. 只在需要时保留 `scope.allowCreate` 和 `scope.allowDelete`。新增连线的两端需是已授权对象或本批新节点。`object.delete` 同时检查关联连线和编组，未选中的关联连线不能被级联移除，锁定项不可删。
3. 即使请求为 `apply`，局部重绘也只返回 `pending`。核对「修改前」与「修改后」，绿色为新增，蓝色为内容或位置修改，红色虚线为移除，紫色虚线为改道。可切换到全图或展开操作明细，逐次决定应用或拒绝。接受后可一次撤销整批改动。
4. 预览有效期 5 分钟，图稿、选区或组件变化后应重新预览。授权在 30 分钟无写入后过期，或由用户主动撤销。

## 最小改图

下面用第 7 章的合成标识演示。实际调用时，把 documentId 换为 context 中的值，baseRevision 填其 revision，scope 复制实际对象，id 填目标采样带的标识。每个新意图用新的 requestId。以下内容可保存到 change.json。

~~~json
{
  "apiVersion": 1,
  "requestId": "demo-001",
  "documentId": "doc-7",
  "baseRevision": 41,
  "mode": "preview",
  "scope": {
    "boardId": "b1",
    "nodeIds": ["n12"],
    "selectionVersion": 8,
    "edgePolicy": "incident-routes"
  },
  "ops": [
    {"op":"node.setParams", "id":"n12", "patch":{"highlight":10}}
  ],
  "checks": ["geometry","ports","bounds","fonts"]
}
~~~

~~~sh
"$SCIDRAW" change --stdin --json < change.json
"$SCIDRAW" result --request-id demo-001 --json
"$SCIDRAW" check --json
~~~

预览返回 pending 和退出码 3。在工作台确认或拒绝，再查 result。只有 committed 表示已写入。受限直改要求 GUI 已授予相应权限，并且请求的 mode 设为 apply。提交回执包含检查结果。示例原有 25 格，改后会得到 15 个浅色格和 10 个深色格。可在工作台整步撤销。

| 收到的提示 | 下一步 |
|---|---|
| APP_UNAVAILABLE | 确认工作台已打开连接且指向同一目录下的随附命令。 |
| PAIRING_REQUIRED、SCOPE_DENIED | 在工作台核对来源和允许范围。不要擅自扩大选区。 |
| REVISION_CONFLICT | 读取 changes 和 context，保留人工改动，以新请求编号重新预览。 |
| SELECTION_CHANGED | 请使用者核对选区，断开旧的授权并重新配对。 |
| REQUEST_ID_REUSED | 原样重试会返回原回执。若修改请求内容，请先查 result，再用新编号提交。 |
| UNSAVED_CHANGES、OBJECT_BUSY | 先保存当前工程、结束拖动或处理已有提案，再刷新上下文。 |
| STALE_PREVIEW、PREVIEW_LIMIT | 重新提交预览，或缩小预览对象范围。 |
| EXPORT_EXISTS、FILE_CONFLICT | 更换新文件名或检查被移动、替换的原件和文件夹。更改参数时使用新请求编号。 |
| PARAM_RANGE、OBJECT_LOCKED | 核对参数范围或改动对象。外部工具不能解除手工锁。 |

## MCP stdio

客户端配置字段因软件而异。程序路径使用工作台显示的绝对路径。示例只表示启动命令和参数。这里无需设置密钥、监听地址或工作目录。

~~~json
{
  "command": "/实际安装位置/SciDraw.app/Contents/MacOS/scidraw",
  "args": ["mcp", "--stdio", "--lang", "zh-CN"]
}
~~~

本版锁定 [MCP 2025-11-25 初始化流程](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)，按[工具协议](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)提供 tools/list、tools/call。采用逐行 UTF-8 JSON-RPC 2.0，握手顺序为 initialize、notifications/initialized，然后调用工具。工具返回 structuredContent 和等价的 JSON 文本。协议错误返回 JSON-RPC error。业务失败通过 isError 和结构化 code 表达。pending 需要人工决定，未提交。客户端须保持原进程运行，在用户授权后重试 scidraw_context。SciDraw 使用 Rust 实现 stdio 适配器。已用官方 TypeScript SDK 1.30.0 的客户端核对 13 个工具。尚未逐个验证第三方 AI 产品，也未实现通用任务取消。

| MCP 名称 | CLI 命令 | 用途 |
|---|---|---|
| scidraw_context | context | 当前授权、文档与选区摘要 |
| scidraw_catalog | catalog --query 采样 | 按关键词查组件 |
| scidraw_read | read --ids n12,n13 | 查看授权对象 |
| scidraw_changes | changes --document doc-7 --since 41 | 只读限定范围内的增量 |
| scidraw_create | create --stdin | 新建空白或模板草稿 |
| scidraw_change | change --stdin | 预览或提交一批操作 |
| scidraw_result | result --request-id demo-001 | 当前会话的请求回执 |
| scidraw_preview | preview --stdin | 读取选择范围或待批提案的 PNG 或 SVG |
| scidraw_check | check | 当前范围预检 |
| scidraw_export | export --stdin | 导出当前画板到授权文件夹 |
| scidraw_save | save --stdin | 保存所有画板到已授权工程位置 |
| scidraw_undo | undo --document doc-7 --transaction-id tx-42 --base-revision 42 --selection-version 8 | 只撤销本会话位于栈顶的事务 |
| scidraw_cancel | cancel --request-id demo-001 | 撤回自己的待确认提案 |

普通命令默认返回一份 JSON，接受 --json。也可用 --stdin 传完整参数对象。doctor、help、schema 只在 CLI 可用。退出码 0 表示成功，2 输入错误，3 待授权或待确认，4 版本与请求冲突，5 业务校验失败，6 连接失败，7 文件失败。

校验范围以 [change.schema.json](../packages/contracts/change.schema.json) 和桌面文档服务为准。最多 200 个操作、1 MiB 参数，拒绝重复键。基础操作包括 node.setParams、node.setText、node.move、node.create、edge.connect、edge.setWaypoints、layout.reflow。普通授权只在空白画板中新建。局部重绘另支持 node.resize、style.patch、object.delete 和在非空画板新建。工程保存与画板导出都需要额外授权。安装插件和解锁对象由用户在桌面执行。`context` 和 `read` 按文档顺序返回授权对象的详情。每次最多 1,000 项，按字节预算也可能提前分页。`total` 是匹配数量。若 `truncated` 为真，保留原筛选条件、修订号和授权，使用 `nextOffset` 作为下次的 `offset`。可用 `scidraw read --limit 50 --offset 0 --json` 自定页长。空白图可按 [双分支预览](../resources/examples/branch-preview.json) 替换 documentId、画板编号和当前修订后提交。

## 开发与验证

本机 Unix 域套接字置于当前用户专用的 0700 目录。启动时生成短期密钥，权限为 0600，停止后移除。系统提供同用户校验、对端进程标识和可执行文件路径。桥接仅接受同目录的 scidraw。每次请求使用新随机挑战，消息经 HMAC-SHA256 验证。进程标识、启动时间和本次桥接实例共同区分客户端。应用独立检查每个会话的权限、版本与操作范围。本方案面向本机开发验证，尚未加入代码签名身份验证，不能防御已完全控制当前系统账户的其他软件。未启动 TCP 服务。

~~~sh
cargo test --locked -p scidraw-bridge -p scidraw-cli
cargo run --locked -p scidraw-cli -- schema change --json
~~~

[命令行测试](../apps/cli/tests/bridge.rs)使用隔离实例启动实际 CLI 和独立的 MCP 子进程，验证客户端身份、未启动及停止后的拒绝、工具发现和协议错误。[协议测试](../crates/bridge/tests/contract.rs)核对第 7 章样例和工具声明。Rust [协议模块](../crates/bridge/src/contract.rs)在编译时读取 [change.schema.json](../packages/contracts/change.schema.json)。修改该文件后，可用上方第二条命令查看编译后的请求格式。

在 Mac 图形会话中运行 [`./Scripts/test.sh`](../Scripts/test.sh) 时，[调试版测试窗口](../apps/desktop/src-tauri/src/qa.rs)自动启动 [GUI 接力客户端](../Tests/client.py)。双方设置相同的 SCIDRAW_BRIDGE_INSTANCE，仅允许 1 至 24 位英文、数字和横线。仅使用新建的测试目录与合成图。调试进程启动客户端，依次交换 cli-ok、gui-undo、mcp-ready、mcp-go、mcp-ok、gui-move、done 信号。窗口最小化后才发出 mcp-go，客户端随后提交第二次改动，失败写 client-failed。client.json 记录各次调用的墙钟耗时、修订、检查与结论。单次接力读数不能代替第 14 章的性能基准。
