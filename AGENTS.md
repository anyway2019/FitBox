# FitBox 协作与上下文恢复协议

本文件适用于仓库内所有后续工程会话，也是上下文压缩后的第一入口。

## 每次启动 / 压缩恢复时必须执行

1. 先读 `HANDOFF.md` 的 §0–§3，再读 `docs/product/FITBOX_PRODUCT_PLAN.md` 的目标与里程碑部分。
2. 执行 `git status --short` 与 `git log -1 --oneline`，核对工作树是否与 `HANDOFF.md` §2、§4 一致。
3. 只执行 `HANDOFF.md` §3 指定的当前活动任务；不要凭旧聊天猜测范围。
4. 只有用户明确要求时，才执行 `git commit`、`git push`、创建 Release、删除历史代码或清理交付物。

## 工作过程中必须保持

- 遵守 `HANDOFF.md` §5 的 FIT 数据与产品不变量。
- 原生实现使用 Rust + GPUI Kit；历史 `src/` React/Vite 项目不改。
- 缺失数据不补 0；区分 Native / Developer / HRV / Derived / Estimated。
- 地图默认源必须无 API Key，网络异常要可降级。
- 先用 PowerShell 加载 `. .\scripts\vsenv.ps1`，再运行 cargo 命令；不要用 bash。

## 每个工作块结束时必须更新

1. 在 `HANDOFF.md` 写清：完成了什么、改了什么文件、跑了什么命令、结果是什么。
2. 更新「当前唯一活动任务」和下一步；无法验证的项目明确标为待验证。
3. 若用户允许提交，记录最新 commit hash；否则明确保持未提交状态。

若压缩摘要、旧聊天与本文件冲突，以本文件 + 当前 `git status` + 实际源码和测试结果为准。
