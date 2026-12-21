# Git 提交 / Git commits

提交标题使用「中文摘要 / English summary」。如有正文，用中英文分别说明相同的改动。

Write each commit subject in Chinese and English, separated by ` / `. If you include a body, describe the same changes in both languages.

## 新会话

1. 先看 `git status -sb`、`git branch -vv`、`git remote -v`、`git log -5 --oneline`。确认远端是 Huan-Xee/SciDraw。联网时先 fetch，检查分叉与未提交工作。只在工作树干净且可快进时同步，不丢弃他人改动。
2. 读 [项目现场](PROJECT_CONTEXT.md) 和 [Windows 路线](WINDOWS_PORTING.md)，再读 [中文概览](README.zh-CN.md)、[指南](GUIDE.md)、[桌面入口](apps/desktop/README.md)、[决策](docs/decisions.md) 和 [最近验收](docs/acceptance.md)。按任务读 [存储](docs/storage.md)、[渲染](docs/render.md)、[桥接](docs/bridge.md)、[兼容性](docs/migration.md)、相关契约、源码与测试。原始说明书是需求来源，实际版本和实现以当前分支源码为准。
3. `main` 保持稳定。Windows 工作在 `windows-dev`，已有远端分支则跟踪它。Mac 从 main 开发。查看尚未合入主线的交接信息时先执行 `git fetch origin windows-dev`，再用 `git show FETCH_HEAD:PROJECT_CONTEXT.md`。按[独立检出说明](docs/verification/windows/README.md)复测。禁止强推、擅改可见性或重写已发布历史。
4. 交接前再核对两个远端分支。Mac 端发布新版后，检查存储契约、最低版本、渲染、快捷键和新增的实窗用例。保留双方历史，重要冲突逐处核对。合入 main 前在两端验证。一次公开推送许可仅适用于用户授权的范围。

## 工程边界

- 共用一套 Rust 文档事务、几何、工程格式和 TypeScript 编辑器。系统服务走目标平台模块和定向依赖。保持 Mac 构建入口、资源路径和历史工程可用。不要复制整个应用，或让前端直接修改持久化文档。
- 以毫米、磅、基线、对象标识、画板标识、顺序和修订为准。导出取自已确认的场景。不可把窗口截图当作成品。新字段或迁移须提供读写、错误处理、旧样例和跨端往返测试。重要操作写恢复记录成功后才能提交。
- 保持本地离线能力、原生文件选择、默认关闭的桥接和最小授权。未实现的能力应明确不可用。禁止放宽到任意路径、任意网络访问或跳过原件冲突校验。
- 每阶段实际构建、运行并测试。共享变更分别记录两端结果，未执行、失败与通过分列。用合成图稿和隔离目录，不触碰用户恢复文件、剪贴板或真实授权。提交前审阅 staged diff，排除个人路径、证书、密钥、缓存与未授权素材。
- Windows 用 PowerShell 7 执行 `Scripts/test-windows.ps1`。发布前按[移植路线](WINDOWS_PORTING.md)复测 Release、原生文件窗口、缩放、固定工程导出和便携包。测试保持生产身份校验，单独记录同一存档导出与各自绘制的差异。Mac 保留 `Scripts/test.sh`。新加嵌入资源时检查 Windows 默认换行检出和锁文件。工程数据保留原字符，不对图稿内容做平台按键替换。
- 阶段结束时更新项目现场和对应路线，保留可重跑命令、分支、关键代码提交、实测环境、未通过项、下一步。用后续交接提交记代码哈希，避免自引用。合并时清理过期条目，历史报告保留原平台和版本。
