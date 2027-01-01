[中文](README.md) | [English](README.en.md)

# FitBox

FitBox 是一个用于查看和分析 Garmin `.fit` 运动文件的原生桌面应用。

项目正在使用 Rust + GPUI Kit 重构；原 React/Vite 版本保留在 `src/` 中作为参考。

## 功能

- 深色、原生、可拖拽分栏的桌面分析界面
- FIT 解析：记录、原始消息、分圈、Session、GPS 轨迹和设备信息
- 联动图表：十字准星、拖动缩放、双击还原
- 速度/配速、心率、功率、踏频、温度、海拔和坡度图表
- 训练指标：NP、IF、TSS、FTP 估算、功率区间、心率区间、最佳努力
- AE 风格项目面板：当前活动、可滚动文件列表、加号选择和拖拽导入
- 高德公开地图作为主源，OpenStreetMap 作为备用源，无需 API key
- 横向区间分布柱状图
- 内置中英文界面切换

## 下载

请前往 [GitHub Releases](https://github.com/anyway2019/FitBox/releases) 下载最新版本。

发布包包括：

- Windows：NSIS 安装程序和便携 ZIP
- macOS 构建成功时附带包含 `FitBox.app` 的 DMG
- Linux：DEB 安装包和便携 tar.gz

## 从源码构建

### Windows

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
. .\scripts\vsenv.ps1
cargo build --release -p fitbox-app
```

生成文件位于 `target\release\fitbox.exe`。

### macOS / Linux

```bash
cargo build --release -p fitbox-app
```

生成文件位于 `target/release/fitbox`。

## 运行

```bash
cargo run -p fitbox-app
```

也可以直接把 `.fit` 文件拖入应用窗口。

## 裁剪与导出

1. 在概览或分析页拖选时间轴，点击右上角 **导出**。多运动文件可以先选一段运动，起止时间从该段开头算起。
2. 用秒数、`分:秒` 或 `时:分:秒` 调整范围。预览包含两端的实际采样，列出保留和移除的记录、时长、距离和运动段。**在分析页查看** 可以回到同一段时间轴。
3. 检查提示后点击 **另存为新 FIT**。副本保留原始采样时间、基础通道和选中的运动段，累计距离从选区起点重新计算。设备元数据、原生分圈、事件、HRV 和开发者字段不会写入副本。原文件保持只读，已有文件不会被覆盖。

同一选区支持导出 JSON 摘要、CSV 采样（含数值型开发者字段）、GPX 轨迹和 PNG 通道图。**报告包** 会在所选目录下新建文件夹，附带 Markdown 报告及上述文件。没有定位数据时跳过 GPX。文件仅保存在本机，分享前请检查位置、时间和传感器数据。

## 从平台或本地导出包导入

在空白工作台或 **概览 → 项目 → 状态与功能** 中点击 **从平台或导出包导入**。先选平台，预览运动类型、时间、记录数和 GPS 标记，再逐项确认。活动保存在活动库旁的 `imports` 目录，同一平台的相同内容可重复打开。导入不会修改源文件或上传活动。导入后查看地图时，应用会按当前范围请求地图瓦片。

- **离线导入** 支持原始 FIT、FIT.GZ 和含上述文件的 ZIP，例如 [Garmin 原始导出](https://support.garmin.com/en-US/?faq=W1TvTPW8JZ6LfJSfK512Q8) 或 [Strava 导出](https://support.strava.com/en-us/articles/15401919-how-do-i-export-my-strava-data)。单项上限 32 MiB，压缩包和累计解压量各 128 MiB。GPX、TCX、无采样数据或校验失败的 FIT 不会入库。
- **在线读取** 默认关闭。仅点击 **读取预览** 时向选定平台发送只读请求。使用已有的访问凭据，应用不保存、刷新令牌或后台同步。请勿输入账号密码。
  - [Strava](https://developers.strava.com/docs/reference/) 使用数字活动 ID 和具备活动读取权限的 [OAuth 访问令牌](https://developers.strava.com/docs/authentication/)。活动数据流保存为 `.strava.json`，可在桌面和 CLI 重新打开。平台平滑速度标为 Strava，明确为估算的功率标为 Estimated。导出支持 JSON、CSV、PNG、报告和有轨迹时的 GPX。原始 FIT 请走离线导入。
  - [Intervals.icu](https://forum.intervals.icu/t/intervals-icu-api-integration-cookbook/80090) 使用活动 ID（如 `i123`）和个人 API Key 获取原始文件。
  - [Garmin Connect](https://developer.garmin.com/gc-developer-program/enterprise/activity-api/) 需获准使用 Activity API，输入 `activityFile` 文件 ID 和访问令牌。个人账号可直接使用原始导出包。

在线接口已用模拟响应验证，真实账号授权和返回格式仍需联调。

## 派生字段与训练回顾

在 **分析 → 派生字段** 输入 `speed_kmh[km/h]=speed * 3.6`，点击 **添加字段** 即可查看曲线和有效采样数。每个活动最多 8 个字段。

使用 **另存预设** 保存一组公式，或 **导入预设** 合并[示例 JSON](docs/examples/fields.json)。同名不同公式会中止整组导入。**设为默认** 将当前字段保存到活动库文件名后追加的 `.fields.json`，以后打开活动时自动应用。已打开的其他活动可选择 **应用默认**。**停用默认** 保留当前活动的字段。CLI 仅使用命令行指定的公式。

- 写法为 `名称[单位]=表达式`，单位可省略。名称以英文字母开头，最多 32 个英文字母、数字或下划线。表达式支持数字、括号和 `+ - * /`，长度上限 160 字节。
- 可用通道有 `speed`（m/s）、`distance` 和 `altitude`（m）、`power`（W）、`heart_rate`（bpm）、`cadence`、`temperature`（°C）、`weight_kg` 与 `grade(30m)`（%）。`dev(0,1)` 读取开发者索引 0 的字段 1。缺测、身份不唯一或除零时结果留空。
- 导出时按选区重新计算，距离从选区起点算起，坡度窗口不会跨运动分段。CSV 的 `derived:` 列保存逐条结果，JSON 摘要记录来源、公式、单位、有效数量和极值。自定义字段不会写入 FIT、GPX 或 PNG。

在 **区间 → 训练结构回顾** 选择阈值、VO₂max 或节奏模板。默认回顾检测出的区间，在图表拖选后只回顾所选时段。多运动文件先选一个分段。区间按顺序匹配，时长须在目标的 70%–135% 内，按时间加权的平均功率占 FTP 的比例或平均心率占最大心率的比例须落在目标范围内。查看上方阈值来源，点击结果中的时间返回分析页。回顾不会创建分圈。

**导入计划** 可以加载[训练计划示例](docs/examples/workout.json)。也可以用 **另存模板** 导出内置模板，编辑 JSON 后重新导入。每次保留一个自定义计划。各步骤按顺序轮流执行，达到各自的 `repeat` 次数后跳过。每步填写时长（秒）及至少一对功率或心率目标上下限，比例 `1.0` 分别表示 FTP 或最大心率的 100%。踏频仅供参考。预设文件上限 64 KiB，每个计划最多 64 步。

## 命令行批处理

在源码目录运行以下示例。Windows 请先按上面的说明加载构建环境。

```powershell
cargo run -p fitbox-cli -- --format report --out reports --field 'kmh[km/h]=speed*3.6' --field 'wkg[W/kg]=power/weight_kg' ride.fit run.fit
cargo run -p fitbox-cli -- --format csv --out tables --fields docs/examples/fields.json --field 'kw[kW]=power/1000' ride.fit
```

`--format` 支持 `summary`（默认）、`json`、`csv`、`gpx` 和 `report`。摘要输出到标准输出。JSON、CSV 和报告可重复指定 `--field`。报告要求提供 `--out`，每个文件新建一个 `<文件名>-report` 目录，内含 Markdown、JSON、CSV 及有定位时的 GPX。PNG 图由桌面端生成。同名文件或目录不会被覆盖。单个输入失败后继续处理其余文件，全部成功返回 0，处理失败返回 1，参数错误返回 2。

## 测试

```bash
cargo test --workspace
```

## 地图服务

默认使用高德公开免 key 瓦片，失效时回退到 OpenStreetMap。可以通过 `FITBOX_TILE_URL` 覆盖主地图源，支持 `{z}`、`{x}` 和 `{y}` 占位符。

Mapbox 默认未启用，因为它需要 access token。

## 自动发布

推送到 `release` 分支会自动打包并发布 GitHub Release。只推送 `main` 或标签不会触发打包。

1. 发布新版本前，更新根目录 `Cargo.toml` 的工作区版本、`Cargo.lock` 和 `CHANGELOG.md` 中的对应条目，测试并提交。
2. 在准备发布的提交上执行 `git push origin HEAD:refs/heads/release`。工作流从 Cargo 读取版本，发布到该提交的 `vX.Y.Z` 标签。可以预先创建指向同一提交的标签。
3. 如果同版本标签已指向其他提交，工作流会发布 `vX.Y.Z-build.<提交短哈希>` 预发布版，保留原有正式版。Windows 和 Linux 是必需构建，macOS 构建成功后会一同上传。

## Windows 代码签名

Windows SmartScreen 会检查 Authenticode 签名和发布者信誉。自签名证书无法解决公开发布时的安全提示，应使用受信任的 OV 或 EV 代码签名证书。

发布工作流在配置以下 GitHub Secrets 后会同时签名 `fitbox.exe` 和 NSIS 安装程序：

- `WINDOWS_CERTIFICATE`：PFX 文件经过 Base64 编码后的字符串
- `WINDOWS_CERTIFICATE_PASSWORD`：PFX 导出密码

本地生成 Base64：

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("fitbox-code-signing.pfx")) | Set-Clipboard
```

不要提交 PFX 或密码。签名脚本使用 SHA-256 摘要和 DigiCert 时间戳服务。

新 OV 证书仍可能短时间触发 SmartScreen 提示，需要积累下载信誉；EV 证书通常能提供更强的即时信任效果。

## 许可证

Apache-2.0
