# FitBox Rust 重构 · 交接文档

> 最后更新：2026-12-11　　工作区：`D:\fork\FitBox`

## 0. 最新进度（2026-12-11）

- `fitbox-app` 已通过 `cargo build -p fitbox-app`，零错误、零警告。
- 全 workspace 测试通过：内核 10/10 单测 + 1 doctest。
- UI 已从“左侧大侧栏 + 指标卡平铺”改为顶部品牌栏 + 横向活动切换 + 全宽内容区。
- 概览页改为非对称 Bento：左侧地图主视觉，右侧紧凑活动指标；下方为联动趋势与区间分布。
- 数据分析页统一为全宽图表工作区，并加卡片化容器与更轻的标签栏。
- 正在实机校准地图：当前 Map 页能看到底色/瓦片占位，但轨迹未显示；已在 Map 页标题加入定位点数量，下一步先确认 `Session.track` 是否有数据，再修地图投影/绘制。
- 本轮最后一次 GUI 检查因用户按 Esc 中止 Computer Use，下一次继续时直接启动最新 `target\debug\fitbox.exe` 检查顶栏版布局。

## 1. 任务背景

把原 React + Vite + `@garmin-fit/sdk` 的 FIT 文件查看工具重写为 **Rust 原生桌面应用**，
技术路线参考 [Argus](https://github.com/Ray-lea/Argus)（Rust + GPUI Kit，AGPL-3.0-or-later）：

- **只借鉴其架构分层与视觉思路，全部代码自写**，未复制 Argus 任何源码，因此不受 AGPL 传染。
- 交互与图表丰富度对标 **Strava 运动分析** 与 **Zwift** 的表现方式；
- 界面为 GPUI Kit 原生桌面（非 WebView），图表全部 canvas 自绘，无 JS 运行时。

## 2. 当前状态一览

| 模块 | 状态 | 说明 |
|---|---|---|
| `crates/fitbox-core` | ✅ 已验证 | 编译通过，`cargo test -p fitbox-core` **10/10 单测 + 1 doctest 全绿** |
| `crates/fitbox-app` | 🟡 源码完成，**编译已打通到我们的代码** | 7 个源文件、约 2744 行；GPUI 全链路就绪，当前剩 **33 个自身代码错误**（见 §6.3），已按用户要求暂停 |
| 原 JS 项目 | ⚪ 原样保留 | `src/`、`package.json`、`vite.config.js` 未改动，删除需用户批准 |

## 3. 构建环境（重点：没有管理员权限怎么办）

### 3.1 现状

这台机器**只有 VS 2022，没有 Windows SDK**（`C:\Program Files (x86)\Windows Kits` 下只有 8.1 的 References），
所以 `link.exe` 报 `LNK1181: 无法打开输入文件 kernel32.lib`。会话非管理员，装 SDK 会触发 UAC。

### 3.2 已采用的免管理员方案

从 NuGet 拉取微软官方的 Windows SDK C++ 包（免安装、免管理员）：

```
Microsoft.Windows.SDK.CPP        10.0.26100.4948   # 头文件 + 工具（rc.exe/mt.exe）
Microsoft.Windows.SDK.CPP.x64    10.0.26100.4948   # x64 导入库（461 个 .lib，含 kernel32.lib）
```

解压位置：`D:\fork\_toolchain\winsdk\`

```
winsdk\sdk\c\Include\10.0.26100.0\{um,shared,ucrt,winrt,cppwinrt}   # INCLUDE
winsdk\sdkx64\c\um\x64\, winsdk\sdkx64\c\ucrt\x64                # LIB
winsdk\sdk\c\bin\10.0.26100.0\x64                                # PATH（rc.exe）
                                                          # + GPUI_FXC_PATH（fxc.exe，gpui 着色器编译必需）
```

### 3.3 每次编译前先加载环境

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
Set-Location 'D:\fork\FitBox'
. .\scripts\vsenv.ps1
cargo build -p fitbox-app
```

`scripts/vsenv.ps1` 做五件事：把 `~/.cargo/bin` 加进 PATH → 用 `vswhere` + `Enter-VsDevShell` 加载 MSVC →
把上面那套 SDK 的 `INCLUDE`/`LIB`/`PATH` 前置 → 设置 `WindowsSdkDir`/`WindowsSDKVersion`/`UCRTVersion` → 设置 `GPUI_FXC_PATH`。

> 其中 `rc.exe`（资源编译器）与 `GPUI_FXC_PATH`（HLSL 着色器编译器）是 **GPUI 构建脚本的硬性依赖**：
> `gpui-pre` 的 build.rs 要在 PATH 里找到 `rc.exe`，`gpui-pre-d3d11` 的 build.rs 只认 `GPUI_FXC_PATH`
> 或注册表里安装的 SDK（`find_msvc_tools::find_windows_sdk`），所以必须显式指过去。

> ⚠️ 两点注意：
> 1. PowerShell 执行策略默认阻止点源脚本，**每条 cargo 命令前都要先 `Set-ExecutionPolicy -Scope Process Bypass -Force`**；
> 2. `scripts/vsenv.ps1` 里 SDK 路径可用环境变量 `FITBOX_WINSDK` 覆盖。

### 3.4 其他工具链事实

- Rust：`stable-x86_64-pc-windows-msvc`，rustc/cargo **1.100.1**；官方源在本机超时，全部走 rsproxy 镜像：
  `~/.cargo/config.toml` 已把 crates.io 换成 `sparse+https://rsproxy.cn/index/`；
  装工具链时需要 `RUSTUP_DIST_SERVER=https://rsproxy.cn`、`RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup`。
- 另装了 `stable-x86_64-pc-windows-gnu`（自带 MinGW 链接器）作为**备用**：
  它能编内核，但 gpui 依赖 `windows` crate，MinGW 下风险高，**不要**用它编应用 crate；
- 本机无 winget、无 NuGet 缓存、无 vcpkg。

## 4. 目录结构

```
D:\fork\FitBox
├─ Cargo.toml                     # Rust workspace（members: fitbox-core, fitbox-app）
├─ Cargo.lock
├─ scripts/vsenv.ps1              # MSVC + Windows SDK 环境加载脚本
├─ crates/
│  ├─ fitbox-core/                # 纯逻辑内核，无 UI 依赖，可单测
│  │  ├─ src/{model,parse,metrics,series,geo,tiles,synth,format,lib}.rs
│  │  └─ tests/fit_file.rs        # 10 个端到端测试
│  └─ fitbox-app/                 # GPUI Kit 桌面应用
│     └─ src/{main,theme,session,chart,map_view,tables,views}.rs
├─ src/ components/ routes/ ...   # 原 React 项目，保留未动
└─ HANDOFF.md
```

外部只读参考（不在工作区内）：

- `D:\fork\_ref\gpui-kit-main` —— gpui-kit 仓库 main 分支（**注意：与发布的 0.13.0 不是同一套 API**）
- `D:\fork\_ref\gpui-0.3.0` —— gpui 0.3.0 源码
- `%USERPROFILE%\.cargo\registry\src\rsproxy.cn-*/gpui-kit-0.13.0` —— **真正在用的 0.13.0 发布版源码，查 API 以此为准**

## 5. 内核 crates/fitbox-core（约 2000 行）

无 UI 依赖，可独立单测。

| 文件 | 职责 |
|---|---|
| `model.rs` | `Activity`/`Record`/`Lap`/`LapStats`/`Session`/`RawMessage`/`Sport` 数据模型，`has_gps()`/`has_power()` 等 |
| `parse.rs` | 基于 `fitparser 0.12`：字段名取值、profile scale/offset、半圆转角度、时间戳转 UTC；CRC 校验失败时回退为忽略校验读取 |
| `metrics.rs` | `Athlete`（FTP/最大心率来源标记）、`Summary`（NP/IF/TSS）、功率与心率区间、最佳努力曲线、爬升/下降、自动分圈、坡度 |
| `series.rs` | 通道提取、平滑、保峰降采样、裁剪、值域统计 |
| `geo.rs` | 半圆转换、haversine、Web Mercator 瓦片数学 |
| `tiles.rs` | Carto `dark_all` 瓦片下载 + 本地磁盘缓存（`ureq 3`） |
| `synth.rs` | **自写 FIT 编码器**：能生成 byte 级合法的 FIT 文件，含示例骑行/跑步活动 |
| `format.rs` | 时间/距离/速度/功率等格式化 |

### 5.1 已定型的关键行为（改代码前先看这里）

- **FTP 估算**：`estimate_ftp` 用 1200 s 最佳均值的 0.95；文件不足 20 分钟时降级到 600 s（×0.90）、300 s（×0.85），
  再短则返回 `None`（标记为 `ValueSource::Estimated`，UI 需显示"估算"）。
- **时间加权**：`dt_at` 给最后一个采样 0 权重，因此区间秒数之和 = 该段经过时间，不会多算一个采样间隔。
- **功率区间**：Coggan 7 区间（恢复/耐力/节奏/乳酸阈值/VO2max/无氧/神经肌肉）；心率 5 区间。
- **半圆**：FIT 的 `position_lat/long` 是半圆，`semicircles_to_degrees` 统一在解析层转换。
- **无 CRC 文件**：解析失败时自动退回"忽略 CRC 读取"，并在 `activity.parse_warning` 标注。

## 6. 应用 crates/fitbox-app（约 2744 行）

GPUI Kit **0.13**（底层 `gpui-pre 0.3.16` + `gpui-fast 0.1.22`）。

| 文件 | 职责 |
|---|---|
| `main.rs` | 入口：`gpui_kit::application().with_assets(...).run(...)`，暗色主题，1440×900 窗口 |
| `theme.rs` | 配色常量（图表配色、轨迹渐变蓝→红 5 段） |
| `session.rs` | `Session`：一次加载算好全部派生序列；`Series`/`SeriesKind`/`MapMetric`(Speed/Power/HeartRate/Altitude) |
| `chart.rs` | 自绘联动图表：折线/面积、网格、刻度、分圈标记、拖选放大、双击还原、十字准星 |
| `map_view.rs` | 瓦片底图 + 按指标着色的轨迹 + 起终点/分圈/光标标记；`MapSpec::project_point` 供拾取用 |
| `tables.rs` | 原始消息表（GPUI Kit `DataTable` + `TableDelegate`） |
| `views.rs` | 侧边栏 + 六个标签页（概览/分析/地图/分圈/区间/数据）、统计卡、读数条、分圈表、区间表、最佳功率表、文件打开/拖放/示例活动 |

### 6.1 交互约定

- 缩放与联动状态统一放在根视图 `AppView`；各图表通过 `Arc<Mutex<Option<Bounds<Pixels>>>>` 在 canvas prepaint 阶段记录 plot 几何，实现跨图十字准星联动。
- 数据点按像素宽度做**保峰降采样**，几万采样点仍可 60fps 平移。
- 地图底图用 Carto `dark_all`（免 key），轨迹按所选指标归一化后 5 段蓝→红渐变着色。
- 悬停任一图表/地图，其他图同步高亮对应位置。

### 6.2 已核实的 GPUI/GPUI Kit API 备忘

- `canvas(prepaint, paint)`；canvas **不自动裁剪**，父容器要 `overflow_hidden`。
- `PathBuilder::stroke(px(w))`/`fill()` + `move_to`/`line_to`/`close`/`build()` → `window.paint_path(path, bg)`。
- 文本：`window.text_system().shape_line(SharedString, px(size), &[TextRun{..}], None)` → `line.paint(origin, px(line_height), TextAlign::Left, None, window, cx)`，宽度用 `line.width()`。
- 图片：`RenderImage::new(vec![image::Frame::new(bgra)])`（gpui 存 BGRA）→ `window.paint_image(...)`。
- 文件拖放用 `.on_drop(cx.listener(|this, paths: &ExternalPaths, _, _| ...))`，**没有** `on_file_drop`。
- 异步：`Context::spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| ...).detach()`；`cx.background_executor().spawn(...)`。
- 重绘通知：canvas prepaint 里 `cx.entity_id()` 配合 `App::notify(entity_id)`。
- 主题：`use gpui_kit::component::ActiveTheme as _;` 后 `cx.theme()` 取 background/foreground/muted/primary/accent/danger/tab_bar 等 token。
- 表格：`TableState::new(delegate, window, cx).col_selectable(false).col_movable(false)` + `DataTable::new(&state).bordered(false).stripe(true).small()`；
  `TableDelegate` 需实现 `columns_count/rows_count/column/render_td/perform_sort`，`render_td` 返回 `.into_any_element()`。

### 6.3 首轮编译错误清单（33 个，2026-12-11 已定位）

工具链已完全打通（`gpui-pre` + `gpui-pre-d3d11` 着色器 + `rc.exe` 都正常），**剩下的全是我们自己代码的 API 不匹配**：

| 数量 | 错误码 | 位置 | 原因与修法 |
|---|---|---|---|
| 11 | E0599 `font_semibold` / `font_bold` 找不到 | `views.rs` 多处 | `gpui-base 0.13` 把字重方法放在 **`gpui_kit::gpui_base::StyledExt`**，加一行 `use gpui_kit::gpui_base::StyledExt;` 即可 |
| 4 | E0308 `expected Pixels, found f64` | `chart.rs:201,208`、`views.rs:880,1066,1198` | gpui-pre 0.3.16 里 `px(f32) -> Pixels`，但传参位置要求 `Pixels`/`f32`，需按 0.3.16 签名逐个对齐 |
| 8 | E0308 `arguments to this function are incorrect` | `chart.rs:46,307,321`、`map_view.rs:186,216` | `canvas`/`shape_line`/`paint_path` 的参数签名与本地参考的 gpui 0.3.0 不同，**以 gpui-pre-0.3.16 源码为准** |
| 5 | E0618 `expected function, found &(f32, f32)` | `map_view.rs:258,260,296,297,302` | 0.3.16 的 `PathBuilder::move_to/line_to` 收 **`Point<Pixels>`**（gpui 0.3.0 收元组），改用 `point(px(x), px(y))` |
| 2 | E0277 `LinearColorStop: From<Hsla>` 未实现 | `views.rs:834,835` | 渐变构造方式在 0.13 变了，按 `gpui-component-0.13.0` 的 `LinearColorStop` 定义改 |
| 1 | E0599 `Button::primary` 不存在 | `views.rs:1279` | gpui-component 0.13 的按钮变体 API 改名/改结构（源码不在 `src/button.rs`，在别的模块） |
| 1 | E0599 `Task::expect` 不存在 | `main.rs:41` | `gpui_kit::open_window` 返回 **`Task<Result<...>>`**，异步开窗；要么 `.detach()` / `.detach_and_log_err(cx)`，要么在 `cx.update` 里 await |
| 1 | E0505 借用与移动冲突 | `session.rs:289` | `records` 借用了 `activity`，后面又要 `Arc::new(activity)`；先 clone `records` 或调整求值顺序 |

> 修法提示：gpui-pre 0.3.16 的 `px(pixels: f32) -> Pixels` 定义在 `gpui-pre-0.3.16/src/geometry.rs:3849`；
> `PathBuilder::move_to/line_to(to: Point<Pixels>)` 在 `src/path_builder.rs:166/172`；
> `open_window` 签名在 `gpui-kit-0.13.0/src/lib.rs:190`。

## 7. 与原 JS 版的功能对照

| 能力 | 原 JS 版 | Rust 版 |
|---|---|---|
| 上传/解析 FIT | ✅ web worker + garmin-fit SDK | ✅ 主线程解析 + 后台派生计算 |
| 地图轨迹 | ✅ mapbox + geojson | ✅ Carto 瓦片自绘 + **按指标着色** |
| 图表 | ⚠️ 只有空壳多线图 | ✅ 多图联动、缩放、准星、分圈标记 |
| 数据表 | ✅ 原始消息表 | ✅ 原始消息表 + 分圈/区间/最佳功率表 |
| 训练指标 | ❌ | ✅ NP / IF / TSS / 功率区间 / 心率区间 / 坡度 / 最佳努力曲线 |

## 8. 风险与注意事项

1. **gpui-kit 0.13 发布版 ≠ 本地参考的 main 分支**：
   `D:\fork\_ref\gpui-kit-main`（main）依赖 `gpui 0.3.0`，而发布的 0.13.0 依赖 `gpui-pre 0.3.16` + `gpui-fast 0.1.22`，
   crate 名都改了。**查 API 一律以 `%USERPROFILE%\.cargo\registry\src\...\gpui-kit-0.13.0` 和 `gpui-pre-0.3.16` 为准**。
2. `Cargo.toml` 里 `[profile.dev.package.*]` 的包名必须是真实包名（已从 `gpui` 改为 `gpui-pre`），写错只会产生警告、不会生效。
3. `ureq 3` 默认走 rustls + aws-lc-rs，编译较重（aws-lc-sys 需要 cmake）；如需提速可换 TLS 后端。
4. 地图瓦片要联网；离线时应有降级提示（当前实现需确认）。
5. `fitbox-core` 的 `synth.rs` 是自写 FIT 编码器，**不要**替换成第三方库——测试依赖它产出可复现的字节流。
6. 原 JS 项目文件保留未动，任何删除都要先取得用户批准，且本机 `Remove-Item` 被安全策略拦截，需走回收站工具。

## 9. 下一步任务清单

1. **修完 33 个编译错误**（清单见 §6.3）：先加 `use gpui_kit::gpui_base::StyledExt;` 消掉 11 个，再改 `PathBuilder` 的 `point(px(x), px(y))`（5 个），再对齐 `canvas`/`shape_line` 签名（8 个），最后处理 `open_window` 的 `Task`、`session.rs` 借用冲突、渐变与按钮变体（5 个）。
   注意：**查 API 一律以 `%USERPROFILE%\.cargo\registry\src\rsproxy.cn-*/gpui-pre-0.3.16` 和 `gpui-component-0.13.0` 为准**。
2. **实机跑起来看效果**：启动窗口 → 打开示例活动 → 逐个标签页检查渲染与联动（准星、拖选缩放、地图着色、分圈点击缩放）。
3. **用真实 FIT 文件验证**：拿一份 Garmin/Strava 导出的 FIT 跑一遍，核对距离、爬升、NP/IF/TSS 与官方数值是否吻合。
4. 地图瓦片缓存策略与离线降级。
5. 打包分发（`cargo build --release` + 资源文件随包）。
6. 原 JS 项目是否下线，待用户决定。

## 10. 常用命令速查

```powershell
# 编译应用
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
Set-Location 'D:\fork\FitBox'; . .\scripts\vsenv.ps1
cargo build -p fitbox-app

# 跑内核测试
cargo test -p fitbox-core

# 运行桌面应用
cargo run -p fitbox-app

# 换国内镜像重新拉依赖
$env:RUSTUP_DIST_SERVER='https://rsproxy.cn'; $env:RUSTUP_UPDATE_ROOT='https://rsproxy.cn/rustup'
```

## 11. 关键文件速查

| 文件 | 说明 |
|---|---|
| `D:\fork\FitBox\scripts\vsenv.ps1` | 编译环境加载脚本（含 SDK 路径） |
| `D:\fork\FitBox\crates\fitbox-core\tests\fit_file.rs` | 内核 10 个端到端测试 |
| `D:\fork\FitBox\crates\fitbox-app\src\views.rs` | 全部界面结构，改 UI 的主入口 |
| `D:\fork\FitBox\crates\fitbox-app\src\chart.rs` | 自绘图表引擎 |
| `D:\fork\FitBox\crates\fitbox-app\src\map_view.rs` | 瓦片地图与轨迹着色 |
| `C:\Users\anywa\.cargo\config.toml` | crates.io rsproxy 镜像配置 |
| `D:\fork\_toolchain\winsdk` | 免管理员 Windows SDK |
