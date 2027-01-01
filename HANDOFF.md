# FitBox 工程交接与上下文锚点

> 最后更新：2027-01-01
> 工作区：`D:\fork\FitBox`
> 分支 / 发版基线：`release` / `fa93d69`（v0.1.5）。历史前端依赖修复 `754d71d` 仅在 `main`，见 §2.24。
> 本文件是长任务的**唯一持久事实源**。进入新上下文或上下文压缩恢复后，先读 `AGENTS.md` 与本文件，再决定下一步；不要从旧聊天记录猜当前状态。

---

## 0. 新上下文恢复顺序（必须）

1. 读 `AGENTS.md` 和本文件。
2. 执行 `git status --short` 与 `git log -1 --oneline`，确认工作树和基线没有变化。
3. 查看 §3「当前唯一活动任务」；不要同时切换成发布、重构或产品设计任务。
4. 需要核对需求时，再读 `docs/product/FITBOX_PRODUCT_PLAN.md`、`FITBOX_FIT_EXPERT_NOTES.md`、`FITBOX_DESIGN_SPEC.md`。
5. 每个工作块完成后，立即更新本文件的 §2、§3、§7；验证结果必须附命令和观察事实。

---

## 1. 目标、验收标准与边界

### 1.1 产品总目标

把 FitBox 做成 **本地优先、可信、可解释、可比较的专业 FIT 运动分析桌面工作台**：

- 原生 Rust + GPUI Kit 桌面应用，不是 WebView；历史 `src/` React/Vite 项目保留不动。
- 所有 FIT 信息尽可能可探索、可联动、可解释，而不是只做固定指标卡。
- 视觉继续保持 AE 式深色扁平工作台：顶部项目栏 + 左侧活动/上传区 + 右侧概览 + 底部分析与时间轴。
- 默认中文，支持英文切换；保留中文 README 默认、英文 README 链接。
- 地图使用无需 API Key 的公共瓦片源；网络失败时可降级，不出现付费 Key 水印。

### 1.2 当前阶段目标（包含 M0.5 补全内容的 v0.1.5 已发布）

2026-12-31 用户确认“接着完成 M0.4 的裁剪预览、另存与导出”，验收见 §7.5。接着要求提交并推送这版，继续推进 M0.5。下列 M0.4 清单为历史背景。

在 M0.3 Insight Foundation 已提交的基础上，按产品方案把库、可信上下文与交付闭环补齐：

1. 本地活动库与搜索。
2. 长期训练趋势。
3. 爬坡估算和重复路线。
4. 天气与装备上下文。
5. 修复另存和完整导出。
6. 报告布局预设。

### 1.3 用户指令与历史授权

- 2027-01-01 用户要求“把历史前端的 12 条依赖安全告警处理掉”，并确认“授权提交并仅推送 main”。本轮仅修复依赖并更新交接，不推送 release、不发版。
- 2027-01-01 指令“把这版 commit 并 push，然后推送 release 分支，发个 v0.1.5”，发版结果见 §2.23。
- 2026-12-31 指令“打个 v0.1.4 标签，推送一版 release并且改为只要推送release就触发 GitHub Release 打包。”验收见 §7.8。
- 之前的指令“推送然后推送release分支”已将 §2.19 的 M0.5 改动提交并推送到 `origin/main` 和 `origin/release`。
- 此前的指令“把这版 commit 并 push，然后继续推进 M0.5 的里程碑”已完成 M0.4 的推送，见 §2.19。

- 用户已要求产品方案、原型图、设计稿；交付物已保存到 `docs/`、`design/`，不删除。
- 用户首轮工程指令：**“直接进入工程实现吧”**；随后要求继续并完成 P0。
- 最新授权：**“commit一版本然后继续推进下去，每一个里程都commit一次然后到最后”**。
- 执行方式：先提交已验证的 Milestone 0.3；再按产品路线图依次完成 Milestone 0.4 与 0.5，每个可验收里程碑提交一次。
- 用户已于 2026-12-20 明确授权 `git push` 与创建 GitHub Release（v0.1.3 已发布，见 §2.17）；**删除历史 React 项目仍未授权**。

### 1.4 M0.3 历史完成定义（DoD）

- `cargo test -p fitbox-core` 全绿，包含新增 Event/Lap/SubSport 与 tiles 单测。
- `cargo check -p fitbox-app`、`cargo build -p fitbox-app` 通过。
- 实机验证：
  - Overview 地图完整显示轨迹并被合适 zoom 框住。
  - Map 页全宽/全高自适应，不出现左上角孤岛或右侧黑块。
  - 拖拽 pan、滚轮 zoom、`重置缩放` 行为正确，面板 resize 后保持手动视图。
  - `smoke-multisport.fit` 的 All/S1/S2 分别显示 4/2/2 圈；`smoke-run.fit` 显示 Laps 空状态。
  - Data 页事件显示 `timer/start`、`lap/marker`、`timer/stop`，不显示裸数字。
  - 中英文切换后 Map、Laps、Data、健康详情无残留硬编码。
- 不修改原始 FIT；缺失字段显示 `--`/无数据，不补 0；来源标签和产品不变量保持。

---

## 2. 状态快照（最新进度见 §2.21）

### 2.1 工作树状态

- M0.4 首片代码提交：`14d804b feat: add local activity library and search`
- Milestone 0.3 已提交；交接修复提交为 `4077f67`；M0.4 首片提交为 `14d804b`，均已 push 到 `origin/main`。
- M0.4 第二片代码提交：`a52074d feat: add weekly training trend slice`，已 push。
- M0.4 第三片代码提交：`08d9b34 feat: add climb and route grouping slice`，已 push。
- M0.4 第四片代码提交：`48790dd feat: add weather and equipment context slice`，已 push。
- M0.4 第五片代码提交：`e1a9da0 feat: add export and repair preview slice`，已 push。
- M0.4 第六片代码提交：`0a42c7c feat: add report layout preset slice`，已 push。
- M0.5 第一片代码提交：`75654cb feat: add shareable local report package`，已 push。
- M0.5 第二片代码提交：`16e5e38 feat: add safe derived field registry`，已 push。
- M0.5 第三片代码提交：`f413807 feat: add fitbox-cli batch processing`，已 push。
- M0.5 第四片代码提交：`17be9bb feat: add optional cloud connector metadata`，已 push。
- M0.5 第五片代码提交：`e033815 feat: add workout templates and review`，已 push。
- 本工作块最后动作是更新 `HANDOFF.md` 并提交状态记录。
- 最近一次实机进程：`target\debug\fitbox.exe`，PID `30168`，已加载 `smoke-multisport.fit`、`smoke-ride.fit`、`smoke-run.fit`。
- M0.3 最终构建验证已完成；M0.4 首片已通过 `cargo check`、`cargo test`、`cargo build`。

### 2.2 已完成并有代码落地的能力

| 模块 | 状态 | 证据 / 说明 |
|---|---|---|
| 通用通道注册表 | ✅ 已验证 | `channels.rs`，开发者字段身份 `dev:<index>:<field>:<name>`；Data 页显示 Native/Developer/HRV 来源 |
| 开发者字段稳定排序 | ✅ 已验证 | `parse.rs` 按 `(index, field, name)` 排序；foundation 测试通过 |
| HRV 独立轨道 | ✅ 已验证 | HRV RR 数组与逐秒 record 分离；Overview/Data 显示 RR、SDNN、RMSSD 摘要 |
| 多 Session / scope 过滤 | ✅ 已验证 | Session 分段贯穿指标、图表、地图、Laps、Events；S1/S2 切换正常 |
| Event / Lap / SubSport 语义 | ✅ 已验证 | 枚举映射为 `timer/start`、`lap/marker`、`timer/stop`、`distance`/`manual`、`trail`/`road` |
| 原生 Lap 与自动区间区分 | ✅ 已实现 | `resolve_laps()` 只接受原生 LAP；无 LAP 的文件返回空 Laps 并显示空状态卡片 |
| 自动区间检测与编辑 | ✅ 已验证 | `intervals.rs`，带解释、置信度与手动覆盖；不混入 `Activity::laps` |
| 四通道多活动对比 | ✅ 已验证 | `compare.rs` + Compare 页，归一化、差值、最大差异窗口、A/B 准星；4 个测试通过 |
| PDC / 洞察卡 / 区间柱状图 | ✅ 已验证 | Overview 洞察卡可跳转；PDC 与横向区间柱状图可显示 |
| 地图与无 Key 瓦片 | ✅ 已验证 | Esri 深色主源 + OSM fallback；Canvas 统一绘制瓦片与轨迹；短路线 z16 真实底图 |
| 地图交互 | ✅ 已验证 | 自动 fit、pan、滚轮 zoom、`重置缩放`、手动视图在窗口 resize 后保持 |
| 瓦片缩放上限 | ✅ 已修复 | Esri z17 返回占位图；`TileSource.max_zoom = 16`，fit 与手动 zoom 均封顶，避免缓存占位图 |
| Overview 分隔线 | ✅ 已验证 | 向上拖到 min 300 不塌陷；向下拖地图自适应变大；越过 10px handle 仍可拖动与释放 |
| 极窄 Overview 自适应 | ✅ 已修复 | top height < 344 时指标字号/间距进入 compact 模式，300 高度下 2×2 指标不裁切 |
| 双语 UI | ✅ 已验证 | 中英切换覆盖 Map、Laps 空状态、Data 事件类别、健康 issue、图表 `No data` 与括号格式 |

### 2.3 本轮最终验证证据

命令均在 PowerShell 加载 `. .\scripts\vsenv.ps1` 后执行，全部通过：

```powershell
cargo fmt --all
git diff --check
cargo check -p fitbox-app
cargo test -p fitbox-core
cargo build -p fitbox-app
cargo run -p fitbox-core --example make_smoke -- target\fitbox-smoke
```

测试结果：

- `fitbox-core` 单元测试：1 通过（tiles 默认源与 fallback、`max_zoom=16`）。
- `compare`：4 通过。
- `fit_file`：11 通过（新增无 LAP 文件保留 records/session 且 `laps.is_empty()`）。
- `foundation`：10 通过。
- doctest：1 通过。

最终构建实机观察（PID 30168）：

- Overview 轨迹完整，起点/终点/计圈点与速度着色正常；点击轨迹后 white cursor 与下方图表准星、readout 同步。
- Map 页全宽全高铺满；S2 短路线 fit 为 `zoom 16`，底图是真实街区，不再出现 “Map data not yet available”。
- 连续滚轮放大被封顶在 `zoom 16`；手动缩到 `zoom 14` 后最大化窗口仍保持 `zoom 14`，地图自动拼齐瓦片。
- Map 页拖拽 pan 后右上出现 `重置缩放`；点击后轨迹重新完整 fit。
- Overview splitter：向上拖至 300px 时地图仍可用且右侧 2×2 指标不裁切；向下拖时地图明显增大，下方时间轴仍可滚动访问。
- `smoke-run.fit`（无 LAP）在 Laps 页显示空状态卡片；英文为 “No laps in this range”。
- `smoke-multisport.fit` Laps：All 4 圈、S1 2 圈、S2 2 圈；Data All 6 个事件、S2 过滤为 3 个事件，显示 `timer/start`、`lap/marker`、`timer/stop`。
- 中英切换后 Map、Laps、Data 与健康提示正常；未发现本轮涉及的硬编码中文残留。

### 2.4 本轮“目标受限不能继续”排查验证

- 现象：`HANDOFF.md` 的 §3 仍把“提交 Milestone 0.3”作为当前唯一活动任务，但 HEAD 已是 `fd62ab8`，工作树没有 M0.3 候选改动。
- 处理：仅更新 `HANDOFF.md`，把 HEAD、当前阶段、当前唯一活动任务、文件清单状态和下一步改为 post-M0.3 / 进入 M0.4。
- 验证命令（PowerShell 加载 `scripts/vsenv.ps1`）：
  - `git diff --check`：通过，无 whitespace 错误。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，1 + 4 + 11 + 10 个测试与 1 个 doctest 全绿。

### 2.5 M0.4 首片：本地活动库与搜索

- 范围：只实现“本地活动库与搜索”的最小可验收切片，不扩展其他 M0.4 项。
- Core：
  - 新增 `crates/fitbox-core/src/library.rs`，JSON 索引只保存路径与轻量元数据，不复制原始 FIT。
  - 启动时读取 `%APPDATA%\FitBox\library.json`（支持 `FITBOX_LIBRARY_FILE` 覆盖）；无文件时返回空库。
  - `upsert_activity()` 按规范化路径去重；`search()` / `matches()` 支持路径、文件名、运动、设备、开始时间过滤。
- App：
  - `views.rs` 启动时若未传 CLI 文件，则从本地库恢复有效 FIT 路径并加载。
  - 成功导入/加载后写入本地库；重复路径去重。
  - 项目面板新增搜索输入，实时过滤当前已加载活动；空结果显示 `没有匹配的活动` / `No matching activities`。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 3 个 library 测试；总计 4 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.6 M0.4 第二片：长期训练趋势

- 范围：只做“周训练量、周次数、总距离/时长、最大功率峰值”的最小趋势切片。
- Core：
  - 新增 `crates/fitbox-core/src/trends.rs`，按周一开始的周桶聚合 `LibraryEntry`。
  - `WeeklyTrend` 提供 `week_start`、`week_end`、次数、距离、移动时间、爬升、热量、TSS、平均功率、最大功率。
  - `LibraryEntry` 扩展爬升、平均/最大/标准化功率、TSS、热量字段；新字段带 `serde(default)`，兼容旧 `library.json`。
- App：
  - 项目面板在搜索框上方新增 `周趋势 / Weekly trend` 轻量卡片，显示最近 4 周。
  - 每行显示周期、次数、距离和最大功率；无功率时显示 `--`。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 trends 测试；总计 6 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.7 M0.4 第三片：爬坡估算和重复路线

- 范围：只做本地轨迹爬坡检测、路线签名、重复路线分组，不接入外部路线服务。
- Core：
  - 新增 `crates/fitbox-core/src/routes.rs`，提供 `detect_climbs()`、`route_signature()`、`repeated_routes()`。
  - 爬坡结果包含长度、爬升、平均/最大坡度、VAM、起止 record 索引。
  - 路线签名使用 5x5 GPS occupancy grid；只保存在本地库，不上传文件。
  - `LibraryEntry` 新增 `route_signature` 字段，带 `serde(default)`，兼容旧 `library.json`。
- App：
  - 项目面板新增 `爬坡 / 路线` 轻量卡，显示当前活动前 3 条爬坡和本地库重复路线组数。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 routes 测试；总计 8 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.8 M0.4 第四片：天气与装备上下文

- 范围：天气只做无 Key 历史天气接口占位与解析，不自动联网；装备先展示本地库可扩展上下文，不伪造未知装备。
- Core：
  - 新增 `crates/fitbox-core/src/weather.rs`，提供 Open-Meteo archive URL、JSON 解析和 `fetch_weather()`。
  - 天气结果包含时间、温度、降水、风速、天气代码；网络失败可明确返回 `WeatherError`。
  - `LibraryEntry` 新增 `equipment_name`，用设备名作为初始上下文；`equipment_usage()` 按名称聚合次数、距离、时间、爬升。
- App：
  - 项目面板新增 `天气 / 装备` 轻量卡，显示设备/装备聚合和可选无 Key 天气源提示。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 weather 测试；总计 10 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.9 M0.4 第五片：修复另存和完整导出

- 范围：实现只读导出与修复预览，不重写原始 FIT。
- Core：
  - 新增 `crates/fitbox-core/src/export.rs`，提供 `export_json()`、`export_csv()`、`export_gpx()`、`repair_preview()`。
  - JSON 包含活动元数据、汇总指标和修复问题；CSV 保留缺失字段为空；GPX 输出有效轨迹点。
  - `repair_preview()` 只报告问题并保持 `can_export`，不声称会修改源文件。
- App：
  - 项目面板新增 `导出 / 修复` 轻量卡，显示 JSON/CSV/GPX 可用性与修复预览状态。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 3 个 export 测试；总计 13 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.10 M0.4 第六片：报告布局预设

- 范围：定义 Overview/Analyze/Compare/Report 四个预设，并在项目面板提供最小入口。
- Core：
  - 新增 `crates/fitbox-core/src/presets.rs`，提供 `WorkspacePreset` 和 `layout_presets()`。
  - 每个预设带 `tab_index` 与可见面板清单；Report 当前映射到 Overview。
- App：
  - 项目面板新增 `布局预设` 卡，点击预设切到现有页签。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 presets 测试；总计 15 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.11 M0.5 第一片：可分享本地报告包

- 范围：只生成本地只读报告包，不自动上传。
- Core：
  - 新增 `crates/fitbox-core/src/report.rs`，`write_report_package()` 生成 `summary.json`、`records.csv`、`track.gpx`、`report.md`。
- App：
  - 导出卡片文案加入 `报告包`，明确这是本地侧车文件，不修改原 FIT。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 report 测试；总计 17 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.12 M0.5 第二片：自定义派生字段/插件

- 范围：只做安全注册表，不执行任意插件代码。
- Core：
  - 新增 `crates/fitbox-core/src/derived.rs`，提供 `DerivedFieldRegistry`、`DerivedFieldSpec`、`valid_expression()`。
  - 内置 `power_to_weight` 和 `grade_smoothed` 两个派生字段说明。
  - 拒绝包含 `unsafe`、`include`、`load`、`http` 等高风险表达式。
- App：
  - 项目面板新增 `派生字段 / 插件` 卡，显示内置安全注册表数量。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 derived 测试；总计 19 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.13 M0.5 第三片：CLI 批处理

- 范围：新增最小 `fitbox-cli` crate，不修改原 FIT。
- Core/CLI：
  - 新增 `crates/fitbox-cli`，支持 `--format summary|json|csv|gpx` 与 `--out DIR`。
  - 多文件逐个处理；summary 输出路径、运动、距离、时间、爬升。
  - json/csv/gpx 可打印到 stdout 或写入本地目录。
- App：
  - 项目面板新增 `CLI 批处理` 提示卡。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo check -p fitbox-cli`：通过。
  - `cargo test -p fitbox-core`：通过。
  - `cargo build -p fitbox-app`：通过。
  - `cargo build -p fitbox-cli`：通过。

### 2.14 M0.5 第四片：可选云平台导入连接

- 范围：只做连接器元数据和本地 token 校验边界，不实现 OAuth/上传。
- Core：
  - 新增 `crates/fitbox-core/src/connectors.rs`，提供 Strava/Garmin Connect/Intervals.icu 三个默认关闭连接器。
  - `token_is_local_only()` 只做最基础本地字符串校验，不记录、不发送 token。
- App：
  - 项目面板新增 `云平台导入` 提示卡，显示当前启用连接器数量。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 connectors 测试；总计 21 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.15 M0.5 第五片：训练结构回顾与区间模板

- 范围：结构化训练模板和回顾评分，不冒充设备原生 lap。
- Core：
  - 新增 `crates/fitbox-core/src/training.rs`，提供 threshold、VO2max、tempo 三个模板。
  - `review_workout()` 将检测出的区间与模板步骤匹配，输出匹配数、匹配时长和平均置信度。
  - 匹配规则支持功率或心率任一通道命中，不要求两个通道同时存在。
- App：
  - 项目面板新增 `训练模板` 提示卡。
- 验证：
  - `cargo fmt --all`：通过。
  - `git diff --check`：通过。
  - `cargo check -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：通过，新增 2 个 training 测试；总计 23 + 4 + 11 + 10 测试与 1 doctest。
  - `cargo build -p fitbox-app`：通过。

### 2.16 项目面板溢出重叠修复（M0.4/M0.5 引入的布局回归）

- **现象**：概览页左侧项目面板的内容被底部分析区遮盖。面板里的状态卡画到了下方 readout 提示条、洞察卡与时间轴分析之上，左列出现半截文字、图例与卡片边框互相叠压。
- **归属**：**M0.4（Library & Trust）引入的布局回归**，M0.5 各片继续加卡后加剧。
  - M0.3 的项目面板以「文件列表」收尾，`import_panel()` 的根容器是定高 `h_full()`，既没有滚动区也没有裁剪约束。
  - M0.4 第二片（`a52074d`）起陆续往面板里追加状态卡：周趋势 → 爬坡/路线 → 天气/装备 → 导出/修复 → 布局预设 → 派生字段/插件 → CLI 批处理 → 云平台导入 → 训练模板。
  - 面板内容高度超过定高容器，而 GPUI 默认不裁剪溢出，于是卡片被画到了下方区域；文件列表反而被 `flex_1` 挤到零高度而完全看不见。
- **修复**（`crates/fitbox-app/src/views.rs`，提交 `feaac20`）：
  - 项目面板根容器补 `min_h_0()` + `overflow_hidden()`，标题栏以下内容统一进入一个 `overflow_y_scroll` 滚动区（`#project-panel-scroll`），任何内容都不会再溢出到下方分析区。
  - 文件列表不再用 `flex_1` 抢高度，改为内容自适应 + `max_h(168px)` + 自身滚动条，文件条目始终可达。
  - 9 张状态卡收进新增的折叠行「状态与功能」（`#project-status-toggle`，默认收起、可展开），面板默认回到产品方案 §5.1 的结构：当前活动摘要 → 状态与功能（折叠）→ 搜索 → 文件列表。
- **验证**（命令均在 PowerShell 加载 `. .\scripts\vsenv.ps1` 后执行）：
  - `cargo fmt --all` 后 `cargo fmt --all -- --check`：无 diff。
  - `git diff --check`：通过，无 whitespace 错误。
  - `cargo build -p fitbox-app`：通过。
  - `cargo test -p fitbox-core`：23 + 4 + 11 + 10 个测试与 1 个 doctest 全绿。
  - 实机（PID 44504，`target\debug\fitbox.exe` + `smoke-multisport.fit` / `smoke-ride.fit` / `smoke-run.fit`）：
    - 收起态：面板底部停在「文件列表」边界，下方 readout 提示条、洞察卡（区间 / HR / 质量）与时间轴分析完整可见，无叠字、无压盖。
    - 展开态：点击「状态与功能」后周趋势、爬坡/路线卡片正常显示，面板仍在自己列内，下方分析区不被遮挡。
    - 可访问性树中 `#project-status-toggle` 暴露为 `按钮 状态与功能卡片`，可被辅助技术命中。
### 2.17 发布 v0.1.3（GitHub Release）

- **触发**：用户于 2026-12-20 明确授权「push 一版并推送一版 release」，这正是 §1.3 里一直挂着的待授权项。
- **版本**：工作区版本从 `0.1.2` 升到 `0.1.3`（根 `Cargo.toml` 的 `[workspace.package] version`，`fitbox-core` / `fitbox-app` / `fitbox-cli` 全部继承），提交 `e22e9e1 chore: release v0.1.3`，`Cargo.lock` 同步更新。
- **标签**：`v0.1.3`（annotated），指向 `e22e9e1`，已推送；工作树与 `origin/main` 一致（0 ahead / 0 behind）。
- **CHANGELOG**：新增 `## [0.1.3] - 2026-12-20` 条目，覆盖 M0.3 / M0.4 / M0.5 全部能力与本次面板修复，提交 `46ed912 docs: add v0.1.3 changelog entry`。
- **CI**：`.github/workflows/release.yml` 由 `v*` tag 触发，四个 job（windows / macos / linux / release）。
  - 本次运行 `50601381350`：windows ✅、linux ✅、release ✅；macos 按 `continue-on-error` 设计被取消，不阻塞发布。
  - 产物：`FitBox-0.1.3-windows-x86_64-setup.exe`（NSIS 安装包）、`FitBox-0.1.3-windows-x86_64-portable.zip`、`FitBox-0.1.3-linux-x86_64.tar.gz`、`FitBox_0.1.3_amd64.deb`。
  - Release 地址：<https://github.com/anyway2019/FitBox/releases/tag/v0.1.3>
- **已知偏差**：release job 用 `body_path: CHANGELOG.md`，读的是**标签提交**里的 CHANGELOG，所以首次发布的正文缺少 v0.1.3 条目；已用 `gh release edit v0.1.3 --notes-file CHANGELOG.md` 覆盖为含 v0.1.3 的完整正文。
  - 下次发版顺序：**先提交 CHANGELOG，再打 tag**，否则正文会缺一条。
- **本地产物验证**（PowerShell 加载 `. .\scripts\vsenv.ps1` 后执行）：
  - `cargo build --release -p fitbox-app -p fitbox-cli`：通过。
  - `target\release\fitbox.exe` 启动正常：窗口标题 `FitBox`、常驻内存 93 MB、响应正常。
  - `target\release\fitbox-cli.exe target\fitbox-smoke\smoke-ride.fit --format summary`：输出 `cycling 27.14 km 59:59 188 m`。
- **仍未授权**：删除历史 React 项目。
---

### 2.18 M0.4 裁剪预览、另存与导出（2026-12-31）

- 恢复时工作树已有未提交的 `crates/fitbox-core/src/lib.rs`、`scripts/vsenv.ps1` 和未跟踪的 `crates/fitbox-core/src/repair.rs`。§2.9 仅有预览和导出字符串，桌面端未接通保存。
- 已核对 `git status --short`、`git log -1 --oneline`。PowerShell 加载 `. .\scripts\vsenv.ps1` 后 `cargo test -p fitbox-core repair` 基线 8 项通过，发现距离未归一、多 Session 失真和空字段需补验。
- 核心工作块：`crates/fitbox-core/src/{repair,metrics,parse,synth,export,report,lib}.rs` 统一闭区间预览与写回、距离归一、运动分段、无定位/距离字段、FIT 派生来源、CSV 开发者字段、GPX 分段、报告和新文件保护。`crates/fitbox-cli/src/main.rs` 复用防覆盖写入。两处 Cargo.toml 和 Cargo.lock 引入 tempfile 和桌面 PNG 所需的 resvg。保留已有 PowerShell ASCII 修复，在 `scripts/vsenv.ps1` 恢复 FITBOX_RC_PATH（否则 winres 寻找 bin\x64\rc.exe 失败）。
- 首次离线检查缺 tempfile 缓存，联网检查拉取锁定版本后修复上述 rc 路径。`cargo check --workspace --offline` 通过，`cargo test -p fitbox-core --offline --quiet` 35 + 4 + 11 + 10 项和 1 doctest 通过。仍未提交。
- 桌面工作块：`crates/fitbox-app/src/views.rs`、`views/export.rs`、`views/export/{output,snapshot}.rs` 接入顶部导出、项目折叠区和数据健康入口。按活动、Session 或图表范围初始化双语预览，可编辑段内时间、恢复范围、返回分析页。后台通过原生对话框保存新 FIT、JSON、CSV、GPX、PNG 或本地报告包。操作说明在 `README.md` 与 `README.en.md`。
- 实机发现程序设置输入框值不会触发 InputEvent::Change，已在“恢复当前范围”后显式刷新并复测。FIT 复制采用增强速度、海拔字段，避免旧字段上限截断。距离按 FIT 厘米精度输出。原生分圈、事件、HRV、开发者字段和设备等原始元数据不写入 FIT 副本，界面预先提示。CSV 另外保留数值型开发者通道。PNG 为本地选区通道图，不包含桌面截图或底图。
- 最终命令均在 PowerShell 加载 `. .\scripts\vsenv.ps1` 后运行。`cargo fmt --all`、`cargo fmt --all -- --check`、`git diff --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline --quiet`、`cargo build -p fitbox-app -p fitbox-cli --locked --offline` 通过。共 64 项（App 2、Core 36 + 4 + 11 + 10、doctest 1）。App 测试逐项核对独立导出与报告包字节、源文件和同名目标保护。
- 附加检查：默认 MSVC 未安装 Clippy，GNU 缺 dlltool。按本机 Rust manifest 的 SHA-256 校验对应 MSVC Clippy 并解压到 `target\local-clippy`，通过本地 `cargo-clippy.exe clippy --workspace --all-targets --offline --message-format short`，已有代码仍有 Core 10、App 12 项警告，新增裁剪和导出模块无警告。日志为 `target\local-clippy\lint.txt`，未修改系统工具链。
- 本版基于 `55c2e63`，用户已授权提交和推送。含新增 `crates/fitbox-core/src/repair.rs` 与 `crates/fitbox-app/src/views/` 下三个文件，不含测试产物，未发版或改动历史 `src/`。

### 2.19 M0.4 提交推送与 M0.5 续作（2026-12-31）

- 已按用户要求执行 `git diff --cached --check`、`git commit -m "feat: preview FIT trims and safely export selected activity ranges"`、`git push origin main`。此前已复跑格式、工作区检查、64 项测试、App 和 CLI 构建，均通过。`git ls-remote --heads origin refs/heads/main` 与本地均为 `85a43933fae39f021efa7741476af7efe18380c3`，推送后工作树干净，未发版。
- M0.5 核查发现 §2.12 只注册公式，§2.15 用原始瓦数和 bpm 直接比较百分比，§2.13 缺报告包和失败退出码。优先推进本地分析和批量报告。云平台仍保持默认关闭。
- 本地分析工作块涉及 `crates/fitbox-core/src/{derived,derived/formula,channels,export,report,lib}.rs` 和 `tests/derived_fields.rs`。新增受限公式解析和逐条计算，区分开发者数字身份、按运动段计算坡度。缺值、歧义、除零不补 0。CSV 保留逐条值，JSON 记录来源、表达式、单位、样本数和极值，Markdown 附公式。原始 FIT 不写入派生字段。
- 训练回顾涉及 `crates/fitbox-core/src/{training,metrics,intervals}.rs`。公开 `review_workout` 现在需要第三个参数 `&Athlete`，平均检测置信度改为 `Option<u8>`。使用平均 W / FTP 和平均 bpm / 最大心率比较，保留任一通道命中、70%–135% 时长容差。按轮次与顺序约束重复，记录命中依据、计划之外的区间。自动和手动范围的时间加权均截至末采样，手选不产生原生分圈。
- 桌面涉及 `crates/fitbox-app/src/{session,chart,i18n,views,views/fields,views/workout,views/export,views/export/output}.rs`。分析页可添加、移除、查看当前活动的派生字段，按分段显示覆盖率、曲线和准星读数，缺测断线。区间页可用三种模板回顾检测结果或图表选区并回跳。多运动先选分段。修正 FTP 不足提示、5/10/20 分钟估算来源及图表边缘借用相邻分段采样的问题。选区 CSV/JSON/报告重算公式。
- 批处理涉及 `crates/fitbox-cli/{Cargo.toml,src/main.rs,tests/batch.rs}` 和 `Cargo.lock`（测试复用已有 tempfile）。支持重复 `--field`、`--format report --out DIR`、`--help`、`--`，拒绝覆盖，单项失败继续并返回 1，参数错误返回 2。使用说明已写入 `README.md`、`README.en.md`。
- 分步验证在 PowerShell 加载 `. .\scripts\vsenv.ps1` 后进行。运行了 `cargo test -p fitbox-core --test derived_fields --locked --offline`、`cargo test -p fitbox-cli --offline`、`cargo test -p fitbox-core --locked --offline --quiet` 和工作区验证。桌面与 CLI 证据见 §7.6。M0.5 以 `85a4393` 为开发基线，提交及推送结果见 §2.20。未改历史 `src/`，未发布 Release。GitHub 推送时提示默认分支有 12 项依赖告警，本任务未进行漏洞核查。

### 2.20 M0.5 提交与分支同步（2026-12-31）

- 用户要求先推送当前版本，再推送 `release` 分支。核对 `git status --short`、`git log -1 --oneline`、`git ls-remote --heads origin`。起点为 `85a4393`，远端仅有 `main`，工作树与 §2.19 一致。范围为 §2.19 的源码、测试、Cargo 配置和中英文说明，以及本交接记录，共 25 个文件。
- `.github/workflows/release.yml` 只响应 `v*` 标签。本次仅同步分支，保持版本号与既有发布产物不变。
- 已执行 `git diff --cached --check`、`git commit -m "feat: add derived channels, workout review and batch reports"`，功能提交为 `431efbcfab8a08955d01b8c41ae23d10a9f1b10d`。先执行 `git push --no-follow-tags origin refs/heads/main:refs/heads/main`，再执行 `git push --no-follow-tags origin refs/heads/main:refs/heads/release`，两个分支已同步，未强推。随后的交接提交只更新 `HANDOFF.md`，同步到相同的两个分支。

### 2.21 发布 v0.1.4 与 release 分支打包（2026-12-31 至 2027-01-01）

- 从 `bb2aea9` 开始，`Cargo.toml` 和 `Cargo.lock` 三个工作区包改为 0.1.4，`CHANGELOG.md` 新增本版说明。`README.md`、`README.en.md` 同步发版方法。
- `.github/workflows/release.yml` 仅由推送 `release` 触发，读取 Cargo 版本并传给各平台，仅发布作业有写权限。旧 macos-14 运行器不受支持，切换为 macos-latest。发布等待所有构建结束，Windows 和 Linux 必需，macOS 可选。
- `scripts/release-info.ps1` 解析标签实际提交和本版变更记录。新版本自动使用 `vX.Y.Z`，同版本不同提交生成 `vX.Y.Z-build.<短哈希>` 预发布版，保护已发布的标签和产物。
- `git diff --cached --check` 通过，执行 `git commit -m "chore: release v0.1.4 and package on release branch pushes"`、`git tag -a v0.1.4 -m "FitBox v0.1.4"`，用 `git push --atomic --no-follow-tags origin refs/heads/main:refs/heads/main refs/heads/main:refs/heads/release refs/tags/v0.1.4:refs/tags/v0.1.4` 一次推送。使用 `git fetch --no-tags origin refs/heads/release:refs/heads/release` 快进本地 release。

- [FitBox v0.1.4](https://github.com/anyway2019/FitBox/releases/tag/v0.1.4) 已正式发布，UTC 时间 2026-12-31 16:07:28，本机时间 2027-01-01 00:07:28。CI 运行 `52994191728` 全部成功，三种系统共 5 个文件。版本提交和 release 分支保留在 `8a11bc5`，仅 main 追加本次验收记录，避免再触发打包。

### 2.22 M0.5 剩余功能（2027-01-01）

- `crates/fitbox-core/Cargo.toml`、`Cargo.lock`、`connectors.rs` 和 `connectors/{archive,remote,strava}.rs` 增加显式只读导入、压缩包预览和按内容去重。模型、解析、通道、裁剪与报告保留 Strava 来源，桌面导出不允许将平台数据流写为原始 FIT。
- `fitbox-app/src/views/{cloud,preset,fields,workout,export}.rs`、`views.rs`、`session.rs`、`i18n.rs` 接入导入确认、活动库重载、公式预设、显式默认字段与自定义计划。平台读请求使用用户已有的临时访问令牌或个人 API Key，不持久化凭据，没有登录、自动刷新或上传功能。
- `fitbox-core/src/presets.rs`、`presets/files.rs`、`training.rs` 增加版本化 JSON 和校验。`metrics.rs`、`compare.rs`、`library.rs`、`trends.rs`、`routes.rs` 区分缺失与实测零值。活动库、周趋势、装备和重复路线中可能缺失的总量改用 Option，可读原有数值型 JSON。
- `fitbox-cli/src/main.rs` 和 `tests/batch.rs` 接入 `--fields` 预设，`fitbox-core/tests/workout_replay.rs` 支持本地设备样本重放。中英文 README、`docs/examples/{fields,workout}.json` 补充用法。基线 main `7fb1b67`，本块结束时暂未提交，后续发版见 §2.23。历史 React 项目未动。

### 2.23 发布 v0.1.5（2027-01-01）

- 用户授权发布 §2.22 的改动。发布前 `git status --short` 和 `git log -1 --oneline` 与交接一致，`git ls-remote` 核对远程 main 为 `7fb1b67`、release 为 `8a11bc5`，尚无 v0.1.5 标签。上一版为正式版 v0.1.4。
- 根 `Cargo.toml` 和 `Cargo.lock` 中的三个工作区包同步至 0.1.5，`CHANGELOG.md` 添加本版说明。沿用现有仅推送 release 触发的工作流。
- 38 个文件通过 `git diff --cached --check`，执行 `git commit -m "feat: release FitBox v0.1.5 with activity imports, formula presets and workout plans"` 得到 `fa93d69b955518c28cd65eb01f000bad30e6ca0b`。先执行 `git push --no-follow-tags origin refs/heads/main:refs/heads/main`，再创建附注标签 `git tag -a v0.1.5 fa93d69 -m "FitBox v0.1.5"`。使用 `git push --atomic --no-follow-tags origin fa93d69b955518c28cd65eb01f000bad30e6ca0b:refs/heads/release refs/tags/v0.1.5:refs/tags/v0.1.5` 发布，`git fetch --no-tags origin refs/heads/release:refs/heads/release` 快进本地 release。
- 推送时 GitHub 提示 12 条 Dependabot 告警。按清单文件查询 `gh api repos/anyway2019/FitBox/dependabot/alerts`，均来自历史前端 `package.json`，其中 Vite 有 1 条严重和 2 条高危。此次未改历史项目。

- [FitBox v0.1.5](https://github.com/anyway2019/FitBox/releases/tag/v0.1.5) 已于 2027-01-01 04:52:09 UTC（本机 12:52:09）正式发布，标记为最新版本。版本提交、release 分支和标签均保留在 `fa93d69`，发版后只在 main 追加本次交接记录。

### 2.24 历史前端依赖安全修复（2027-01-01）

- 用户要求处理 §2.23 的 12 条安全告警。基线为 main `a91cf81`，`git status --short` 为空。用 GitHub API 复核，12 条都指向根 `package.json` 的直接开发依赖 Vite，分别为 1 条严重、2 条高危、6 条中危和 3 条低危。项目未跟踪前端锁文件，`.gitignore` 忽略了 `package-lock.json`。
- 仅调整根 `package.json`。将 Vite 最低版本提升到 6.4.6、React 插件提升到 4.7.0，移除仅声明兼容 Vite 2 且未启用的 `vite-plugin-react-worker`。项目使用 Vite 内置 `?worker`。相关版本见 [GitHub 安全公告](https://github.com/advisories/GHSA-p4f5-76q4-ffq7) 和 [Vite 支持范围](https://vite.dev/releases)。
- 在 npm 全依赖审计中还发现两条独立依赖链，更新 `react-router-dom` 至 ^7.18.8，并仅对 `sort-by` 的 `object-path` 使用 npm override 固定到 0.11.8。参见 [React Router 公告](https://github.com/advisories/GHSA-x8j4-g9rr-8j87) 与 [object-path 公告](https://github.com/advisories/GHSA-8v63-cqqc-6r2c)。当前前端工具链在 Node 22.22.0、npm 10.9.4 下验证，React Router 7 需要 Node 20 以上。临时锁文件、依赖、产物及测试脚本位于 `target/frontend-audit-20270101-125440/`，未改历史 `src/`、现有 `dist/` 或 Rust 工程。

- `git commit -m "fix(deps): patch legacy Vite, React Router and object-path dependencies"` 得到 `754d71de45358a7b086bd5b384d31700e4102904`，提交仅含 `package.json`。执行 `git push --no-follow-tags origin refs/heads/main:refs/heads/main` 后，GitHub 将 12 条原始告警全部标为 fixed，未手动关闭或忽略。验收记录只追加到 main。

## 3. 当前唯一活动任务：历史前端 12 条依赖安全告警已修复，等待新指令

用户指定的裁剪预览、另存与导出已实现并验证，证据见 §2.18、§7.5。M0.5 以产品方案 §9 和 §2.11–2.15 的已实现范围为起点。

### 3.1 v0.1.3 历史完成状态

- Milestone 0.3 工程实现与实机验收已完成，§7 验收项全部勾选，并已提交为 `fd62ab8`。
- M0.4 首片“本地活动库与搜索”已实现、验证并提交为 `14d804b`。
- M0.4 第二片“长期训练趋势”已实现、验证并提交为 `a52074d`。
- M0.4 第三片“爬坡估算和重复路线”已实现、验证并提交为 `08d9b34`。
- M0.4 第四片“天气与装备上下文”已实现、验证并提交为 `48790dd`。
- M0.4 第五片“修复另存和完整导出”已实现、验证并提交为 `e1a9da0`。
- M0.4 第六片“报告布局预设”已实现、验证并提交为 `0a42c7c`。
- M0.5 第一片“可分享本地报告包”已实现、验证并提交为 `75654cb`。
- M0.5 第二片“自定义派生字段/插件”已实现、验证并提交为 `16e5e38`。
- M0.5 第三片“CLI 批处理”已实现、验证并提交为 `f413807`。
- M0.5 第四片“可选云平台导入连接”已实现、验证并提交为 `17be9bb`。
- M0.5 第五片“训练结构回顾与区间模板”已实现、验证并提交为 `e033815`。
- 当前 HANDOFF 已无下一阶段；M0.4 与 M0.5 的全部最小切片均完成并 push。
- 所有者已要求每个 worker 完成并验证通过后自动 push；本轮已 push 到 `origin/main`。
- 项目面板溢出重叠修复已提交为 `feaac20 fix: keep project panel content inside its column`（M0.4 布局回归，详见 §2.16）。
- GitHub Release **v0.1.3** 已发布：tag `v0.1.3` → `e22e9e1`，CI 产出 Windows 安装包/便携包与 Linux deb/tar.gz，见 §2.17。
- 用户已授权 GitHub Release，v0.1.3 已发布；删除历史 React 项目仍未授权。

### 3.2 关键语义决定（后续不要回退）

- **Lap 只来自 FIT 原生 `lap` 消息。**
  - `parse.rs::resolve_laps()` 在 `pending.is_empty()` 时直接返回空，不再合成伪 lap。
  - `metrics::auto_lap_ranges()` 仍保留为公共工具，但解析器不调用它；未来若要展示“自动分段”，必须以 Derived 来源单独呈现。
  - `make_smoke.rs` 中 `smoke-run.fit` 使用 `sample_file_without_laps()`，用于保证 Laps 空状态可验证。
- **地图缩放必须服从瓦片源上限。**
  - 默认 Esri `World_Dark_Gray_Base` 的 z17 是服务器占位图，`TileSource.max_zoom` 设为 16；`fit_zoom` 与 `zoom_by` 都使用该上限。
  - 设置 `FITBOX_TILE_URL` 覆盖源时上限放宽到 19；OSM fallback 仍保留。
- **Overview splitter 的最小高度 300px 是产品布局约束。**
  - 高度低于 344px 时，右侧距离/2×2 指标使用 compact 字号与间距；不要把 `min_h` 再降到 300 以下。
  - handle 的鼠标移动/释放监听在 `overview-root`，不要只挂在 10px splitter 子元素上。
- **项目面板是定高列。**
  - 面板根容器必须有 `overflow_hidden`，标题栏以下的内容一律放进 `overflow_y_scroll` 滚动区（需要滚动能力时元素必须先有 `.id()`，`overflow_y_scroll` 来自 gpui 的 `StatefulInteractiveElement`）。
  - 新增面板内容一律收进 `#project-status-toggle` 折叠区，不要直接追加在固定高度容器里，否则会压到下方分析区。
  - 文件列表用内容自适应 + `max_h` + 自身滚动条，不要用 `flex_1` 与其它内容抢高度。

### 3.3 下一步执行顺序

本轮前端依赖修复验收见 §2.24、§7.11。保留 `src/`、原生工程、历史交付物、release 分支和标签。v0.1.5 发版情况见 §2.23、§7.10，未来推送 release 会自动发布。

1. M0.5 实现与离线验收见 §2.22、§7.9。桌面重启后的默认公式、活动库恢复、导入标题及稀疏 Strava 数据的界面仍待复核。
2. 在线导入已接入桌面。真实账号授权、权限和响应仍待联调，凭据只在客户端输入，不要写入交接或仓库。
3. 上述待验证事项留待后续指令。再次提交、推送、创建 Release 或清理交付物须按用户新指令执行。

---

## 4. 工作树文件清单

### 4.1 已包含在 HEAD `fd62ab8` 中的 M0.3 文件

```text
HANDOFF.md
crates/fitbox-app/Cargo.toml
crates/fitbox-app/build.rs
crates/fitbox-app/src/chart.rs
crates/fitbox-app/src/i18n.rs
crates/fitbox-app/src/map_view.rs
crates/fitbox-app/src/session.rs
crates/fitbox-app/src/tables.rs
crates/fitbox-app/src/theme.rs
crates/fitbox-app/src/views.rs
crates/fitbox-core/src/format.rs
crates/fitbox-core/src/lib.rs
crates/fitbox-core/src/metrics.rs
crates/fitbox-core/src/model.rs
crates/fitbox-core/src/parse.rs
crates/fitbox-core/src/synth.rs
crates/fitbox-core/src/tiles.rs
crates/fitbox-core/tests/fit_file.rs
```

### 4.2 已随 `fd62ab8` 提交且必须保留的交付物

```text
AGENTS.md
crates/fitbox-core/examples/
crates/fitbox-core/src/channels.rs
crates/fitbox-core/src/compare.rs
crates/fitbox-core/src/intervals.rs
crates/fitbox-core/tests/compare.rs
crates/fitbox-core/tests/foundation.rs
design/
docs/
```

`design/` 包含原型与导出图；`docs/product/` 包含 FIT 专家笔记、产品方案、设计规范。不要清理或覆盖。`target\` 下是本地构建、缓存与烟测产物，不属于提交内容。

### 4.3 关键文件职责

| 文件 | 职责 |
|---|---|
| `crates/fitbox-core/src/parse.rs` | FIT 解析、Event/Lap/SubSport 语义、原生 lap 解析、开发者字段排序 |
| `crates/fitbox-core/src/channels.rs` | native/developer/HRV 通道注册表与唯一身份 |
| `crates/fitbox-core/src/intervals.rs` | 自动区间检测、解释、置信度、手动编辑 |
| `crates/fitbox-core/src/compare.rs` | 多活动对比、归一化、差值、最大差异窗口 |
| `crates/fitbox-core/src/tiles.rs` | 公共无 Key 瓦片源、fallback、z16 上限、缓存与网络加载 |
| `crates/fitbox-app/src/views.rs` | 界面结构、地图交互、overview splitter、compact metrics 与状态管理 |
| `crates/fitbox-app/src/chart.rs` | 自绘图表、准星、缩放、事件标记与双语空标签 |
| `crates/fitbox-app/src/map_view.rs` | 地图 viewport、统一 canvas 绘制、自动 fit 与 zoom 上限 |
| `crates/fitbox-app/src/i18n.rs` | 中英文文案与映射 |
| `crates/fitbox-app/src/session.rs` | 界面侧派生模型与 scope 过滤 |
| `crates/fitbox-core/examples/make_smoke.rs` | 三个烟测 FIT（含无 lap 的 `smoke-run.fit`） |
| `docs/product/FITBOX_PRODUCT_PLAN.md` | 产品目标、竞品定位、里程碑与验收 |
| `docs/product/FITBOX_FIT_EXPERT_NOTES.md` | FIT 语义与领域约束 |
| `docs/product/FITBOX_DESIGN_SPEC.md` | 布局、视觉与交互规范 |
| `design/prototype/index.html` | 可交互原型 |
| `design/exports/` | 设计稿导出图 |

---
## 5. 产品不变量（不要为修 UI 破坏）

1. Local-first；原始 FIT 只读；修复/裁剪/合并必须另存。
2. 缺失字段显示“无数据/--”，绝不补 0。
3. 区分 Native / Developer / HRV / Derived / Estimated 来源。
4. 一个 FIT Activity 可以有多个 Session，不能只保留最后一个。
5. Record 采样间隔不固定，不能假设 1Hz。
6. HRV RR 数组与逐秒 record 分离。
7. 自动区间必须可解释、带置信度，并支持手动覆盖。
8. 结论必须关联时间轴、区间、地图与字段来源。
9. 中文默认，英文可切换；语言切换不能破坏图表/映射 key。
10. 保持 AE 式深色扁平工作台，不退回高密度工程化表格；控件要有清晰层级与圆角。
11. 地图必须可无 Key 使用，不引入强制 Key 的服务作为默认依赖。
12. 历史 React/Vite 代码不动，除非用户明确批准删除或下线。
13. `Activity::laps` 只表示 FIT 文件原生声明的 `lap` 消息；自动检测区间属于 Derived 分析，必须留在 Analysis，不能伪装成原生 lap。

---

## 6. 构建、测试与运行命令（PowerShell）

> 只用 PowerShell，不要用 bash（本机无可用 WSL bash）。
> 编译前必须加载 MSVC + 免安装 Windows SDK 环境；本机 SDK 方案见 §9 与 `scripts/vsenv.ps1`。

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
Set-Location 'D:\fork\FitBox'
. .\scripts\vsenv.ps1
```

重建前停止占用 exe 的进程：

```powershell
Get-Process fitbox -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -like 'D:\fork\FitBox\target\debug\fitbox.exe' } |
  Stop-Process -Force
```

最终检查：

```powershell
cargo fmt --all
git diff --check
cargo check -p fitbox-app
cargo test -p fitbox-core
cargo build -p fitbox-app
```

启动三个合成烟测文件：

```powershell
$p = Start-Process -FilePath (Resolve-Path 'target\debug\fitbox.exe') -ArgumentList @(
  (Resolve-Path 'target\fitbox-smoke\smoke-multisport.fit'),
  (Resolve-Path 'target\fitbox-smoke\smoke-ride.fit'),
  (Resolve-Path 'target\fitbox-smoke\smoke-run.fit')
) -PassThru
$p.Id
```

生成烟测文件（需要时）：

```powershell
cargo run -p fitbox-core --example make_smoke
# 产物默认位于 target\fitbox-smoke\
```

---

## 7. 验收清单（§7.1–7.4 为历史验收）

### 7.1 地图

- [x] Overview 地图轨迹完整框住，速度着色、起终点、计圈点正常。
- [x] Map 页铺满容器，无左上孤岛/右侧黑块（普通与最大化窗口均确认）。
- [x] 拖拽 pan 后出现 `重置缩放`，点击可恢复自动 fit。
- [x] 滚轮 zoom 后出现 `重置缩放`，点击可恢复自动 fit。
- [x] 手动缩放到 z14 后最大化窗口，视图保持 z14 不被自动覆盖。
- [x] z16 上限内短路线显示真实底图；连续滚轮放大保持 `zoom 16`，不再请求 Esri z17 占位瓦片。
- [x] 点击 Overview 轨迹可选中 cursor 点，readout 与图表准星同步。
- [x] 切换文件或 scope 后重新 fit 到对应轨迹。

### 7.2 `smoke-multisport.fit` / Laps / Data / Splitter

- [x] Laps All scope：4 圈（跑步时间触发 2 + 骑行距离触发 2）。
- [x] Laps S1（跑步）：2 圈；S2（骑行）：2 圈。
- [x] `smoke-run.fit` 无原生 lap 时显示 Laps 空状态卡片，不是空表头黑页。
- [x] Data 事件时间线显示 `timer / start`、`lap / marker`、`timer / stop`，无数字 code/空文本。
- [x] 切换 S2 scope 后事件从 6 个过滤为 3 个，事件归属正确。
- [x] 图表出现青色事件标记（All scope）。
- [x] Overview splitter 向上拖到 300px 不塌陷/不裁切；向下拖地图自适应放大。
- [x] 极窄 Overview 下右侧 2×2 指标与距离/移动时间/速度全部可见。

### 7.3 国际化

- [x] 顶部 `EN` 切换后：Map 标题/提示、Route/Route playback、Laps 空状态、Data 事件类别、健康 issue 正常英文。
- [x] 图表 `无数据 / No data` 标签与 FTP/最大心率来源括号格式中英正确。
- [x] 切回中文正常；动态派生文本已本地化。
- [x] 本轮涉及的硬编码中文残留复查通过。

---
### 7.4 项目面板（2026-12-20 回归修复）

- [x] 收起态下面板内容不再压到下方 readout / 洞察卡 / 时间轴分析区域。
- [x] 展开态下 9 张状态卡正常显示，且仍限制在面板列内。
- [x] 文件列表条目不被挤没，文件数量多时自身滚动。
- [x] 面板底部裁切干净，无半截文字与叠压边框。

---

### 7.5 M0.4 裁剪与导出（2026-12-31）

- [x] 核心预览和 FIT 回读通过，覆盖不等间隔采样、缺失值、多 Session、派生来源及防覆盖。
- [x] Windows 实机使用隔离的 `FITBOX_LIBRARY_FILE` 和三份 smoke FIT。PID 25748 中英文切换，All 共 180 条，S1 显示无功率，S2 选 0:15–1:49 提示保留 95 条、移除 85 条。定位回分析页后重新导出保留选区。另存 `target\fitbox-smoke\trim-1231-223423\ride-15.fit` 并导出同目录的 `smoke-multisport-trimmed-report`。取消 JSON 对话框没有产生文件，重复生成报告被拒绝，5 个文件的 `Get-FileHash` SHA-256 均未改变。
- [x] PID 41444 复测 S2，开始 2:00 晚于结束 1:49 时按钮禁用，恢复范围后 0:00–1:49、110 条记录、按钮可用。三个原始 smoke FIT 的 SHA-256 与测试前相同。
- [x] 最终构建用 `rustc --edition=2021 --extern fitbox_core=…` 编译 `target\fitbox-smoke\trim-1231-223953\verify.rs`，执行同目录的 `verify.exe` 输出到新目录，校验最终增强字段、源文件和拒绝覆盖。跑步 70 条、骑行 95 条、跨段 61 条（2 个 Session），三个副本回读均无 CRC 警告。用 `target\debug\fitbox-cli.exe --format json`、`Import-Csv`、`ConvertFrom-Json` 和 XML 解析核对，骑行 94 秒、777.74 米，CSV 与 GPX 各 95 条，运动类型为 cycling / road。
- [x] 格式、测试、构建结果见 §2.18。仅验证 Windows 与合成 FIT，第三方软件导入、其它操作系统待验证。

### 7.6 M0.5 本地分析和批量报告

- [x] CLI 用 `target\debug\fitbox-cli.exe --format report --out target\fitbox-smoke\reports-m05-1231-233312 --field 'speed_kmh[km/h]=speed*3.6' --field 'balance=dev(0,0)'` 批处理 ride、run、multisport 三份 smoke FIT。用 `Import-Csv`、`ConvertFrom-Json` 和 `Get-FileHash` 比对全部 6180 条速度换算、来源与有效数量。开发者字段为 0/3600、0/2400、180/180，原始 FIT 的 SHA-256 未变。集成测试覆盖中文路径、坏参数、遇错继续和防覆盖。
- [x] Windows 隔离活动库实机 PID 41212。分析页添加速度与 30 m 坡度，重复名称被拒，英文界面分别显示 3600 与 3594 个有效值。拖选 12:31–15:34，区间页显示 122.7% FTP、97.2% 最大心率，阈值模板未匹配，VO₂max 由心率命中。点击时间返回分析，导出同一选区的报告到 `target\fitbox-smoke\m05-1231-233332\smoke-ride-trimmed-report`。核对 5 个文件、时长 183 秒、184 条速度与 CLI 对应时间戳和数值一致，坡度 180 条，边缘留空。
- [x] PID 12580 复测短骑行分段，明确显示 FTP 数据不足，手输 `test_watts[W]=power * 2`，S2 显示 110/110，S1 显示无可用数据。切换骑行文件后 VO₂max 从 8 段中匹配 6 段，合计 21:34。两个测试窗口均已退出。仅使用合成 FIT，真实设备文件与其它操作系统待验证。
- [x] 最终构建 PID 30232 再验。多运动 S1 配速纵轴为 5′12″–5′57″/km，已排除 S2 骑行的首个点。骑行文件 VO₂max 前 6 段显示心率命中，后 2 段显示超出计划次数或顺序，窗口已退出。
- [x] PowerShell 加载 `. .\scripts\vsenv.ps1`，`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline --quiet`、`cargo build -p fitbox-app -p fitbox-cli --locked --offline` 和 `git diff --check` 通过。共 76 项测试（App 3、CLI 4、Core 39 + 4 + 4 + 11 + 10、doctest 1）。使用 §2.18 的本地 MSVC Clippy 运行 `cargo-clippy.exe clippy --workspace --all-targets --offline --message-format short` 通过，仍有 Core 10、App 12 项既有警告，详见 `target\local-clippy\lint.txt`。

### 7.7 M0.5 分支推送验收

- [x] PowerShell 加载 `. .\scripts\vsenv.ps1` 后，复跑 `cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline --quiet`、`cargo build -p fitbox-app -p fitbox-cli --locked --offline`，均通过，76 项测试全绿。文件清单匹配，`git diff --check` 通过。
- [x] 功能推送后 `git ls-remote --heads origin refs/heads/main refs/heads/release` 返回两个 `431efbcfab8a08955d01b8c41ae23d10a9f1b10d`，`git status -sb` 工作树干净。核对最新交接提交时用同一命令对照 `git rev-parse HEAD`。

### 7.8 v0.1.4 发布验收

- [x] PowerShell 加载 `. .\scripts\vsenv.ps1` 后 `cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline --quiet`、`cargo build --release --locked --offline -p fitbox-app -p fitbox-cli` 通过，共 76 项测试。Windows 程序 ProductVersion 和 FileVersion 均为 0.1.4，CLI 骑行样本汇总 27.14 km、59:59、188 m。
- [x] `go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.9 .github/workflows/release.yml` 通过。用 `cargo metadata --locked --no-deps --format-version 1` 核对版本，在 target 隔离目录执行发布脚本，验证新标签、已有附注标签、同版不同提交和仅提取当前版本的正文。
- [x] `git ls-remote` 确认两个远端分支与附注标签 v0.1.4 的实际提交都是 `8a11bc52133269c47753d8b0fa406df337dcc1ea`。本地复验已有标签，本版选择正式发布。Release CLI 复验 3 份样本的 6180 条记录，输出位于 `target\fitbox-smoke\reports-v014-1231-235229`，原始文件哈希未变。
- [x] 查询该提交的 GitHub Actions push 记录只有 [52994191728](https://github.com/anyway2019/FitBox/actions/runs/52994191728)，`gh run view` 确认事件为 push，分支为 release，版本读取成功。
- [x] `gh run view 52994191728` 返回 completed / success，version、windows、linux、macos、release 全部成功。`gh release view v0.1.4` 确认目标为 `8a11bc5`、非草稿、非预发布，正文与 CHANGELOG 中 0.1.4 条目一致。`gh release view` 确认最新版本为 v0.1.4。
- [x] 用 `gh release download v0.1.4` 下载到 `target\release-checks\v0.1.4`。Windows x86_64 安装包与便携 ZIP、Linux x86_64 tar.gz 与 amd64 DEB、macOS arm64 DMG 的大小及 `Get-FileHash -Algorithm SHA256` 全部与 GitHub 资产元数据一致。ZIP 内程序版本 0.1.4，`tar.exe` 核对 Linux 可执行文件和 DEB control 的版本 0.1.4，DMG 尾标识为 koly。
- [x] `Get-AuthenticodeSignature` 显示 Windows 安装包及便携程序均为 NotSigned。本轮未更改证书或签名配置。没有在实际系统上安装这 5 个发布包，跨平台安装及运行待验证。

### 7.9 M0.5 补全验收

- [x] PowerShell 加载 `. .\scripts\vsenv.ps1` 后执行 `cargo check -p fitbox-core` 拉取依赖，`cargo test --locked --offline -p fitbox-core connectors:: --quiet` 8 项通过。验证本地压缩包、只读请求与错误处理、来源、重载、去重和禁止覆盖，平台响应使用离线样本。
- [x] `cargo test -p fitbox-core -p fitbox-cli --locked --offline --quiet` 阶段通过 83 项。用 `FITBOX_REPLAY_FILES` 指定 3 份 fitparser 样本、2 份本地活动和 smoke-multisport，执行 `cargo test --locked --offline -p fitbox-core --test workout_replay -- --nocapture`，共 10,002 条记录、11 个分段，其中一份有 5 个分段。逐段公式、坡度、时间加权均值和训练回顾断言通过，前后 Get-FileHash 一致。
- [x] Windows 隔离目录 `target\fitbox-smoke\m05-final-0101-122345`，设置 `FITBOX_LIBRARY_FILE`。实测 ZIP 预览、逐项确认、两项入库，默认速度公式写入独立文件，合并双字段 JSON 后三条曲线各有 3600 条样本。自定义计划导入、英文切换和另存 workout.json 成功。初次 Clippy 检查仅有原有的 Core 10、App 12 条警告。
- [x] 修正平台来源、标题和缺测统计后，PowerShell 加载 VS 环境执行 `cargo fmt --all`、`cargo test --workspace --locked --offline --quiet`（88 项通过）、`cargo build --locked --offline -p fitbox-app -p fitbox-cli --message-format short` 成功。使用 CLI `--format report --fields docs/examples/fields.json --field 'kw[kW]=power/1000'` 生成骑行、多运动、模拟稀疏 Strava 三份报告，均有四个派生字段，稀疏样本距离为空、功率标为 Estimated。
- [ ] 新版隔离程序 `fitbox-review.exe` 已启动，用户停止 Computer Use，重启后界面验收未完成。Clippy 和差异检查复跑结果见 §7.10。
- [ ] 用用户在客户端自行授权的账号联调各平台。Garmin 在线接口需要开发者计划权限。

### 7.10 v0.1.5 发布验收

- [x] PowerShell 加载 `. .\scripts\vsenv.ps1`，`cargo metadata --locked --offline --no-deps --format-version 1` 显示三个包均为 0.1.5。首次格式检查发现 `views.rs` 中两处布局代码需重新格式化，执行 `cargo fmt --all` 后 `cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo test --workspace --locked --offline --quiet`（88 项）和 `git diff --check` 通过。
- [x] 本地 `cargo-clippy.exe clippy --workspace --all-targets --locked --offline --message-format short` 成功，仍有 Core 10 条、App 12 条既有警告。隔离目录 `target\release-check-015-0101-123441` 中执行 `scripts/release-info.ps1`，确认提取本版 CHANGELOG、标签 v0.1.5、prerelease=false。
- [x] `cargo build --release --locked --offline -p fitbox-app -p fitbox-cli` 成功，Windows ProductVersion、FileVersion 均为 0.1.5。使用 Release CLI 的 `--format report --fields docs/examples/fields.json --field 'kw[kW]=power/1000'` 处理 3 份样本，得到 6180 条记录、每份 4 个字段。CSV 行数、JSON 和 Markdown 文件核验通过，原始文件哈希未变，输出见 `target\fitbox-smoke\release-v015-0101-123755`。
- [x] 用发布脚本复核附注标签与提交一致，`git ls-remote` 确认推送后的 main、release 和 v0.1.5 解引用后均为 `fa93d69`。`gh run view 53089421969` 确认 [Release packages](https://github.com/anyway2019/FitBox/actions/runs/53089421969) 由 release 分支的 push 触发。
- [x] `gh run view 53089421969` 返回 completed / success，version、windows、linux、macos、release 五个作业均成功。`gh release view v0.1.5`、`gh api repos/anyway2019/FitBox/releases/tags/v0.1.5` 和最新版本接口确认正式版指向 `fa93d69`，正文与 0.1.5 的 CHANGELOG 对应段落一致。5 个文件均为 uploaded，大小大于 0 且均有 SHA-256 摘要，包含 Windows x86_64 安装程序和便携 ZIP、macOS arm64 DMG、Linux x86_64 tar.gz 和 amd64 DEB。未逐包安装测试。

### 7.11 历史前端安全修复验收

- [x] `gh api repos/anyway2019/FitBox/dependabot/alerts` 记录初始告警 #1、#2、#4–#13。使用 npm 自带的 semver 逐项比对受影响范围及修复下限，`^6.4.6` 与 12 个受影响范围均无交集。所有原始 GHSA 编号与提交后结果一一匹配，2027-01-01 05:02:26–27 UTC 均已 fixed，开放数为 0。
- [x] 隔离目录内执行 `npm.cmd install --ignore-scripts --no-fund --no-audit`、`npm.cmd audit --json`、`npm.cmd run build`。npm 审计按受影响依赖计数，原清单为 8，仅升级 Vite 相关包后为 4，完整修复后为 0。无强制升级、审计排除或 peer 依赖绕过。
- [x] 使用隔离锁文件执行 `npm.cmd ci --no-audit --no-fund --prefer-offline`、`npm.cmd ls --all --json`。一次 npm 审计备用接口返回 400，直接重试 `npm.cmd audit --registry=https://registry.npmjs.org --json` 成功，含开发依赖共 519 项，0 个漏洞。执行 `npm.cmd run build -- --outDir build-check`，865 个模块构建通过，两次输出的 JS、CSS 和 Worker 哈希一致。保留旧包弃用提示、主包体积提示。
- [x] Vite 中间件转换首页、路由及 `?worker` 正常。Node 与 jsdom 测试生产包的文件名排序、首页、搜索、返回导航。模拟 Worker 消息读取骑行、跑步和多运动 FIT，合计 6180 条记录、4 个运动段。路由测试提示缺少 HydrateFallback，不影响断言。未进行真实浏览器全流程或在线地图测试。
- [x] `git diff --check`、`git diff --cached --check` 通过。`git ls-remote` 确认 release 分支和 v0.1.5 标签仍指向 `fa93d69`。

## 8. 长时间任务 / 多次上下文压缩的防丢失方案

这是本项目采用的固定做法，后续每轮继续执行：

### 8.1 持久事实源优先于聊天记忆

- 根目录 `AGENTS.md`：新上下文自动读取，强制先读 `HANDOFF.md`。
- `HANDOFF.md`：保存目标、当前阶段、唯一活动任务、文件状态、验证证据与下一步。
- `docs/product/` 与 `design/`：保存产品与设计决策，不依赖聊天里的临时描述。
- 每次压缩后的第一步不是“重讲历史”，而是读取这些文件并核对 `git status`。

### 8.2 目标用稳定 ID + 完成定义管理

- 每个阶段目标写成可核对的列表与验收条件（本次见 §1.2、§1.4）。
- 修改前先确认当前活动目标；没有完成证据不标记为完成。
- 目标变更必须用户明确确认；未授权事项写入 §1.3（本轮禁止 release）。

### 8.3 小步提交与状态更新

- 以“可验证的垂直切片”推进：解析修复 → 测试 → Map 修复 → 实机 → Events/Laps → 实机 → 双语 → 最终验证。
- 每个切片结束后更新 `HANDOFF.md` 的状态、证据、下一步；这样即使下一次压缩丢掉细节，也能从最新 checkpoint 恢复。
- 只有用户允许时才 commit；commit 后把 hash 写进 `HANDOFF.md`，降低靠对话找进度的风险。

### 8.4 证据而非口头结论

- 每项完成附：命令、测试结果、实机 PID/截图观察或文件路径。
- 未验证的项目明确写“待验证”，不要写成已完成。
- 每次恢复时复核工作树，不覆盖用户已做的改动。

### 8.5 红线

- 不在压缩后擅自扩大范围、发布或清理未跟踪交付物。
- 不因 UI 改动破坏 §5 产品不变量。
- 不把“代码写完”当“功能完成”；必须跑测试与实机验证。

---

## 9. 历史背景与工具链事实（保留）

- 本机只有 VS 2022，没有管理员权限安装完整 Windows SDK；已用 NuGet 解压 `Microsoft.Windows.SDK.CPP` 到 `D:\fork\_toolchain\winsdk`，由 `scripts/vsenv.ps1` 注入 INCLUDE/LIB/PATH 与 `GPUI_FXC_PATH`。
- 编译前每次都要执行 `. .\scripts\vsenv.ps1`，PowerShell 执行策略需 Bypass。
- Rust 工具链：`stable-x86_64-pc-windows-msvc`；依赖走 rsproxy 镜像。
- gpui-kit 0.13 实际依赖 `gpui-pre 0.3.16` + `gpui-fast 0.1.22`；查 API 以 `%USERPROFILE%\.cargo\registry\src\...` 对应版本源码为准，不要参考其他 gpui 版本。
- `fitparser 0.12` 的 developer fields 来自 HashMap，必须显式排序；FIT profile 枚举映射以 `fitparser::profile::field_types` 为准。
- 原 JS 项目：`src/`、`package.json`、`vite.config.js` 未修改，等待用户决定是否下线。

---

## 10. 交接结论

**已完成 Milestone 0.3**：通用通道、Session/Event/Lap 语义、HRV、区间、对比、PDC、洞察、地图、无 Key 瓦片、双语与全部实机验收均已完成，提交为 `fd62ab8`。
**M0.4 首片**：本地活动库与搜索已实现、验证并提交为 `14d804b`，已 push。
**M0.4 第二片**：长期训练趋势已实现、验证并提交为 `a52074d`，已 push。
**M0.4 第三片**：爬坡估算和重复路线已实现、验证并提交为 `08d9b34`，已 push。
**M0.4 第四片**：天气与装备上下文已实现、验证并提交为 `48790dd`，已 push。
**M0.4 第五片**：修复另存和完整导出已实现、验证并提交为 `e1a9da0`，已 push。
**M0.4 第六片**：报告布局预设已实现、验证并提交为 `0a42c7c`，已 push。
**M0.5 第一片**：可分享本地报告包已实现、验证并提交为 `75654cb`，已 push。
**M0.5 第二片**：自定义派生字段/插件已实现、验证并提交为 `16e5e38`，已 push。
**M0.5 第三片**：CLI 批处理已实现、验证并提交为 `f413807`，已 push。
**M0.5 第四片**：可选云平台导入连接已实现、验证并提交为 `17be9bb`，已 push。
**M0.5 第五片**：训练结构回顾与区间模板已实现、验证并提交为 `e033815`，已 push。
**项目面板溢出重叠修复**：`feaac20`，归属 M0.4 布局回归，M0.5 加剧；修复内容与验证见 §2.16。
**发布 v0.1.3**：已推送 tag 并由 CI 发布 GitHub Release（含 Windows 安装包与便携包、Linux deb 与 tar.gz），见 §2.17。
**当前进度**：v0.1.4 已发布，发布基线为 `8a11bc5`。后续只在准备打包时推送 `release` 分支，详见 §2.21、§7.8。
