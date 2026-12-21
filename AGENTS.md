# SciDraw 开发约定 / Development guidelines

## 从 v1.7 起 / From v1.7 onward

- 优先交付完整、易用的本机操作。先让用户能试，再按实际反馈完善。复用编辑器、绘图引擎、CLI 和 MCP，避免为未验证的需求增加基础设施。
- 新功能只维护简体中文（`zh-CN`）和英文（`en`），包括界面、原生菜单、工具说明及对外文档。冻结其余译本，保留旧稿语言、用户文字和导出兼容。新增功能不要求补齐其余五种翻译。
- 按改动选[快速测试](apps/desktop/README.md)，复用构建缓存。覆盖受影响的权限、撤销、存储及输出。交付时写清试用步骤、已测与未测范围。完整回归和分发打包安排在发布阶段。

Deliver a usable local workflow early and refine it with feedback. Reuse the existing editor, drawing engine, CLI and MCP. Maintain new UI, native menus, tool descriptions and user documentation in Simplified Chinese and English only. Keep previous translations and preserve the text and output of existing projects. Run focused tests during development, including affected permission, undo, storage and export paths. Report how to try the feature and what you verified. Run the full regression suite before release.

## Git 提交 / Git commits

提交标题使用「中文摘要 / English summary」。如有正文，用中英文分别说明相同的改动。

Write each commit subject in Chinese and English, separated by ` / `. If you include a body, describe the same changes in both languages.

## 两端接力 / Working across desktops

1. 查看 `git status -sb`、`git branch -vv`、`git remote -v`、`git log -5 --oneline`。确认仓库是 Huan-Xee/SciDraw，联网时 `git fetch origin`。两端共用 `main`，旧 `windows-dev` 仅保留历史。仅在工作区干净且可以快进时，用 `git switch main` 和 `git merge --ff-only origin/main` 同步主线。分叉或有本地修改时先保护现场，核对差异。
2. 先读[双端项目交接](PROJECT_CONTEXT.md)，按[功能清单](FEATURE_MATRIX.md)核对目标和验证入口，规划功能时读[开发计划](ROADMAP.md)。再按任务读[桌面入口](apps/desktop/README.md)、[Windows 验收](WINDOWS_PORTING.md)、[存储](docs/storage.md)、[渲染](docs/render.md)、[桥接](docs/bridge.md)、[兼容性](docs/migration.md)、相关契约、源码与测试。当前源码和实测优先于历史设计。
3. 一个功能用一条短期分支。换机时带上已推送的分支、提交和验收状态，另一台接续同一提交。两机并行做不同任务时分开分支。共用版本、工程格式、功能目标和验收样例，保留各端原生交互。合并前核对双方变更与相关测试，正式发布从同一提交和标签构建两个平台。
4. 不强推、不重写已发布历史、不擅改可见性。推送仅限用户授权范围。区分本地试用、已提交、已推送和正式发布。

Use one `main` branch for both platforms. Hand off short-lived feature branches by commit. Keep versions, file formats and acceptance cases in sync. Use the same commit and tag for both release builds.

## 工程边界

- 共用一套 Rust 文档事务、几何、工程格式和 TypeScript 编辑器。系统服务走目标平台模块和定向依赖。保持 Mac 构建入口、资源路径和历史工程可用。不要复制整个应用，或让前端直接修改持久化文档。
- 以毫米、磅、基线、对象标识、画板标识、顺序和修订为准。导出取自已确认的场景。不可把窗口截图当作成品。新字段或迁移须提供读写、错误处理、旧样例和跨端往返测试。重要操作写恢复记录成功后才能提交。
- 保持本地离线能力、原生文件选择、默认关闭的桥接和最小授权。未实现的能力应明确不可用。禁止放宽到任意路径、任意网络访问或跳过原件冲突校验。
- 按影响范围实际构建、运行并测试。共享变更分别记录两端结果，未执行、失败与通过分列。用合成图稿和隔离目录，不触碰用户恢复文件、剪贴板或真实授权。提交前审阅 staged diff，排除个人路径、证书、密钥、缓存与未授权素材。
- Windows 用 PowerShell 7 执行 `Scripts/test-windows.ps1`，可单独指定场景。发布前按[移植路线](WINDOWS_PORTING.md)复测 Release、原生文件窗口、缩放、固定工程导出和便携包。测试保持生产身份校验，单独记录同一存档导出与各自绘制的差异。Mac 保留 `Scripts/test.sh`。新加嵌入资源时检查 Windows 默认换行检出和锁文件。工程数据保留原字符，不对图稿内容做平台按键替换。
- 版本以 Rust 工作区、桌面配置和两端包为准。可用 `python3 Scripts/check-versions.py`（Windows 用 `python`）快速核对。[Desktop checks](.github/workflows/desktop.yml) 检查 `main`、面向主线的拉取请求和手动指定的分支。按同一提交核对 Mac 和 Windows 两项结果，实窗与发布验收另记。
- 阶段结束时在 `PROJECT_CONTEXT.md` 更新进度。新增或修改功能时在 `FEATURE_MATRIX.md` 维护可复现操作、Mac 与 Windows 各自结果和证据。计划变化时更新 `ROADMAP.md`。标明仍待验证的内容，历史报告保留原平台和版本。
