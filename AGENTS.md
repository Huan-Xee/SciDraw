# SciDraw 开发约定 / Development guidelines

## 从 v1.7 起 / From v1.7 onward

- 优先交付完整、易用的本机操作。先让用户能试，再按实际反馈完善。复用编辑器、绘图引擎、CLI 和 MCP，避免为未验证的需求增加基础设施。
- 新功能只维护简体中文（`zh-CN`）和英文（`en`），包括界面、原生菜单、工具说明及对外文档。冻结其余译本，保留旧稿语言、用户文字和导出兼容。新增功能不要求补齐其余五种翻译。
- 按改动选[快速测试](apps/desktop/README.md)，复用构建缓存。覆盖受影响的权限、撤销、存储及输出。交付时写清试用步骤、已测与未测范围。完整回归和分发打包安排在发布阶段。

Deliver a usable local workflow early and refine it with feedback. Reuse the existing editor, drawing engine, CLI and MCP. Maintain new UI, native menus, tool descriptions and user documentation in Simplified Chinese and English only. Keep previous translations and preserve the text and output of existing projects. Run focused tests during development, including affected permission, undo, storage and export paths. Report how to try the feature and what you verified. Run the full regression suite before release.

## Git 提交 / Git commits

提交标题使用「中文摘要 / English summary」。如有正文，用中英文分别说明相同的改动。

Write each commit subject in Chinese and English, separated by ` / `. If you include a body, describe the same changes in both languages.
