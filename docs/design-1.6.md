# SciDraw 1.6 · Drawing and editing

[SciDraw 1.6.0](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · Build 21 · Apple Silicon · macOS 13 or later

[简体中文](#简体中文)

## Draw a shape

Double-click a shape in the library to insert a single copy at the default size. To choose where it goes, click the shape once. Its icon follows the pointer. Click on the artboard to place it, or hold the mouse button and drag to set its dimensions. Release to finish. One undo removes the whole drawing gesture. Press **Esc** to cancel before releasing.

![Drawing a 30 mm circle next to a free rectangle](verification/build21/sketch.png)

| Shape | Default behavior |
| --- | --- |
| Circle, square, photo, equation and most icons | Keep proportions |
| Rectangle, ellipse, flowchart box, ordinary arrow | Stretch independently along each axis |
| Plug-in snapshot or template | Place at the designed size. Edit individual components of editable templates after insertion. |

Hold **Shift** to switch behavior for the current drag. With the rectangle or ellipse tool, hold Shift for a square or circle. Use **Properties → Lock aspect ratio** to keep the current ratio for a particular object, including width or height edits. Hold **Option** to suspend snapping. Smart alignment and grid snapping have separate switches.

## Edit a selection

- Use the floating toolbar or right-click. Drag the blue handle to rotate. Hold **Shift** to rotate in 15° steps. Drag the orange diamond to skew. Open **Transform** for a precise angle, a flip or a reset.
- Open **Effects** to set opacity, corner radius, gradient or shadow. Compatible options depend on the selection. Changes apply together in one undo step. [Effects preview](verification/build21/effects.png)
- Press **P** to edit the points of a supported basic shape or a single vector outline. Drag an anchor or Bézier handle. Click a midpoint to split a segment. Tab moves between points. Delete removes a point when the path allows it. The first change converts a basic outline to a vector path and keeps its object ID and connectors. **⌘Z** can restore the original. [Point editing](verification/build21/vertex.png)
- Select the target and press **I** to sample a color from the artboard. Choose fill, stroke or text if available. Press **B** for Format Painter. **⌥⌘C** and **⌥⌘V** copy and paste formatting. **F4** repeats a supported edit on the current selection.
- **⌘,** opens Settings. Customize the 30 actions under Shortcuts. Use Backspace to clear a binding or Esc to cancel recording. The floating toolbar can be hidden in the canvas settings. [Shortcut settings](verification/build21/shortcuts.png)

Keep the editable `.scidraw` project. New transforms, explicit aspect locks and appearance effects require SciDraw 1.6 or later. The macOS package has an ad hoc signature and has not been notarized by Apple.

## 简体中文

### 先试一次拖绘

1. 在「基础图元」里**单击**圆形，鼠标旁会显示圆形图标和比例锁。移到画板，按住鼠标左键拖动，松手完成。直接在画板单击则按原尺寸放置。绘制途中按 **Esc** 取消，完成后按 **⌘Z** 可一次撤销。
2. 试试**双击**组件库里的矩形。画布上会直接生成一个矩形。单击后拖绘则可以自行指定位置、宽和高。
3. 圆形、正方形、照片、公式及大多数图标默认等比。矩形、椭圆、流程框和普通箭头默认自由缩放。绘制或缩放时按住 **Shift** 临时切换。矩形或椭圆工具按住 Shift 可以画正方形或正圆。
4. 在「属性 → 位置与尺寸」切换**锁定宽高比**。锁定后，单独输入宽度或高度，另一项会按当前比例更新。已有图形保留原尺寸。智能对齐、网格对齐可独立开关，拖动时按住 **Option** 暂停吸附。
5. 插件快照和模板按资源定义的尺寸放置。可编辑模板插入后可以调整其中的图形。

### 选中后继续编辑

| 想做的事 | 操作 |
| --- | --- |
| 旋转、倾斜或翻转 | 拖蓝色圆柄旋转，按住 Shift 以 15° 为步长旋转。拖橙色菱形倾斜。「变换」可输入数值、翻转或重置。 |
| 调整外观 | 浮动工具栏或右键菜单中选择「效果」。根据对象类型调整圆角、双色渐变、阴影偏移与不透明度。确认后可整组撤销。 |
| 编辑轮廓 | 按 **P**。拖动顶点和曲线控制点，点线段中点增加顶点。Tab 切换顶点，Delete 删除允许移除的顶点。仅支持兼容的基本图形和单路径矢量图形。首次修改会将基本轮廓转为可撤销的矢量路径，保留对象标识与连线。 |
| 取色和套用格式 | 先选目标，按 **I** 在画板上取色。选择来源后按 **B** 可刷格式。**⌥⌘C** 复制格式，**⌥⌘V** 粘贴格式。 |
| 重复操作 | **F4** 对当前选区重复上一次可重复的编辑，例如位移、旋转或格式修改。部分 Mac 键盘需配合 Fn。 |
| 调整快捷键 | **⌘,** 打开「设置 → 快捷键」，可修改 30 项命令。退格键清除，Esc 取消。可在「画布与对齐」关闭浮动工具栏。 |

建议保留可编辑的 `.scidraw` 原稿。含新变换、显式比例锁或外观效果的图稿和插件模板需要 SciDraw 1.6 或更新版本。此版本采用临时签名，未经过 Apple 公证。
