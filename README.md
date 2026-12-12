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
- macOS：包含 `FitBox.app` 的 DMG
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

## 测试

```bash
cargo test --workspace
```

## 地图服务

默认使用高德公开免 key 瓦片，失效时回退到 OpenStreetMap。可以通过 `FITBOX_TILE_URL` 覆盖主地图源，支持 `{z}`、`{x}` 和 `{y}` 占位符。

Mapbox 默认未启用，因为它需要 access token。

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