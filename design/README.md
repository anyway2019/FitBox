# FitBox · 产品与设计交付说明

> 版本：Product Design v1.0  
> 日期：2026-12-17  
> 阶段：设计冻结稿 / Engineering Handoff  
> 范围：FIT 领域模型、产品方案、设计规范、可点击原型、线框稿、最终视觉稿

---

## 1. 建议评审顺序

1. **先看 `exports/00-wireframes.png`**：理解 4 个核心工作区、三栏结构、5 条关键交互流。
2. **再看 `exports/01-overview.png` → `04-fit-explorer.png`**：审视最终视觉质量与数据密度。
3. **打开 `prototype/index.html` 实际操作**：验证区间下钻、通道显隐、地图指标、对比对齐等联动。
4. **查看 `exports/05-design-system.png`**：确认品牌、令牌、组件、通道和可访问性规则。
5. **进入产品与领域文档**：
   - `docs/product/FITBOX_FIT_EXPERT_NOTES.md`
   - `docs/product/FITBOX_PRODUCT_PLAN.md`
   - `docs/product/FITBOX_DESIGN_SPEC.md`

---

## 2. 一句话产品定位

**FitBox 把设备导出的 FIT 文件变成可探索、可解释、可比较的训练证据。**

FitBox 不以社交动态、训练计划或硬件健康中心为竞争方向，而是填补以下市场空位：

- 像专业分析工具一样理解 FIT 协议、消息与开发者字段；
- 像本地桌面工作台一样保留原始文件、离线可用、无需账号；
- 比普通 FIT 查看器更重视数据来源、覆盖率、估算与缺失边界；
- 用摘要优先、证据下钻、活动对比和自动区间形成分析闭环。

---

## 3. 方案主线

### 3.1 四个工作区

| 工作区 | 核心任务 | 关键证据 |
|---|---|---|
| **Overview 概览** | 5 秒内理解一次活动，并知道下一步看哪里 | 路线、六项主要指标、洞察卡、多通道时间轴、通道图层 |
| **Analyze 分析** | 理解输出结构与自动检测区间 | PDC、功率/心率区间横向分布、区间时间轴、区间明细 |
| **Compare 对比** | 对相同路线的多次活动做公平比较 | 路线叠加、指标差值、最大差异提示、对齐曲线、差异解释 |
| **FIT Data 数据** | 检查 FIT 文件是否可信、字段如何定义 | 数据健康、消息树、字段注册表、原始消息预览、Session 语义 |

### 3.2 设计心智模型

沿用经过验证的 AE 式专业工作台秩序，但重新建立 FitBox 自己的数据仪表语言：

- **Project Bin**：当前活动、已加载文件、搜索与拖拽导入；
- **Workspace Topbar**：工作区模式切换 + 当前范围 + 导出；
- **Workspace Canvas**：只服务当前任务，不做无限卡片堆叠；
- **Inspector**：参数、通道、证据、来源、质量与手动覆盖。

### 3.3 数据可信度必须可见

FitBox 设计中固定使用四类来源：

- **文件**：FIT 原生字段或原始消息值；
- **开发者**：通过 `developer_data_id` / `field_description` 自描述的扩展字段；
- **推导**：由原始字段计算，且计算口径可复核；
- **估算**：模型或用户配置推断，必须允许调整并明确标记。

所有缺失字段显示“无数据”而不是 `0`；原始 FIT 文件保持只读；修复、裁剪、合并、转换必须另存为新文件。

---

## 4. 竞品给出的机会点与本方案回应

| 同类产品常见能力 | FitBox 的差异化回应 |
|---|---|
| Strava 的活动分析与区间 | 保留摘要与区间，但增加 FIT 字段溯源和开发者扩展浏览器 |
| Garmin Connect 的负荷、恢复、训练状态 | 不虚构生理结论；把可计算的 TSS / IF / 功率曲线与证据分开展示 |
| GoldenCheetah / WKO 的专业深度 | 降低学习成本：AE 式三栏、摘要优先、按需展开 Inspector |
| Zwift 的扁平现代感 | 采用深色石墨、1px 分隔、品牌橙、克制卡片和清晰数据通道色 |
| 通用 FIT 查看器 | 明确区分原生 / 开发者 / HRV / 估算；提供数据健康与覆盖率 |

---

## 5. 设计系统摘要

### 5.1 视觉气质

**Dark Studio / Professional Instrument**：深色石墨工作台、橙色的任务与品牌焦点、低饱和面板分层、少量高亮状态色，强调仪器感而非娱乐感。

### 5.2 核心令牌

- Canvas `#0A0C0F`
- Panel `#111419`
- Surface `#171B22`
- Border `#242C37`
- Text `#F3F5F7`
- Brand Accent `#FC4C02`

完整颜色、间距、圆角、字体、组件与可访问性规则见 `docs/product/FITBOX_DESIGN_SPEC.md` 和 `exports/05-design-system.png`。

### 5.3 通道色

- 功率：`#FACC15`
- 心率：`#F87171`
- 海拔：`#8B5CF6`
- 速度：`#38BDF8`
- 踏频：`#34D399`
- 开发者字段：紫色家族 + `DEV` 标签

状态不仅依赖颜色，还同时提供文本、图标或线型。

---

## 6. 可点击原型中的验证路径

打开 `prototype/index.html`，可使用顶部四种模式或数字键 `1–4` 切换页面。

- **Overview**
  - 点击地图右上角分段：速度 / 功率 / 心率 / 海拔切换着色语义与图例；
  - 点击 Inspector 的通道眼睛图标：显隐通道并保留原始数据说明；
  - 点击洞察卡“查看区间”：切到 Analyze 并选中对应区间；
  - 双击时间轴：模拟光标复位反馈。
- **Analyze**
  - 点击区间块、列表项或明细表行：同步选中状态与 Inspector；
  - 切换 PDC 当前活动 / 近 90 天；
  - 切换功率 / 心率区间分布。
- **Compare**
  - 切换按耗时 / 按距离对齐：曲线重绘、Inspector 设置同步；
  - 点击“查看片段”：定位差异最大区间。
- **FIT Data**
  - 点击消息类型、字段注册表行：切换详情焦点；
  - 点击“加入时间轴图层”：把开发者字段加入通道语义。

原型在 1600×1000 Chrome 环境下验证：无页面级溢出、活动概览六项指标不裁切、四个 Canvas 图表均有有效尺寸、交互切换无运行时异常。

---

## 7. 工程实施优先级

### P0 · Insight Foundation

1. **通用通道系统**：原生字段 + 开发者字段 + 单位/覆盖率/缺失断点；
2. **多 Session / Event 语义**：会话边界、暂停、换项、Lap 与自动区间分离；
3. **自动区间检测**：阈值 + 最小时长 + 置信度 + 手动覆盖；
4. **区间分析页**：PDC、横向区间分布、区间时间轴、区间明细；
5. **多活动对比**：按距离或耗时对齐 + 指标差值；
6. **数据健康与洞察**：覆盖率、异常、来源标签、结论可下钻。

### P1 · Library & Trust

- 本地活动库与搜索；
- 拖拽导入、字段发现、重复文件检测；
- 导出 FIT / CSV / PNG；
- 多语言（中文默认、英文可切换）；
- 可解释的估算与用户配置。

### P2 · Moat

- 多运动项目的 Session 展示（铁三、越野、力量）；
- HRV 专用视图，不与逐秒 Record 错轴；
- 爬坡/分段分析；
- 插件或脚本化指标；
- 修复、裁剪、合并另存工作流。

---

## 8. 文件清单

| 路径 | 用途 |
|---|---|
| `docs/product/FITBOX_FIT_EXPERT_NOTES.md` | FIT 协议、消息模型、指标口径与专家验收清单 |
| `docs/product/FITBOX_PRODUCT_PLAN.md` | 定位、用户、护城河、信息架构、功能路线图 |
| `docs/product/FITBOX_DESIGN_SPEC.md` | 视觉令牌、布局、组件、图表、交互、可访问性规范 |
| `design/prototype/index.html` | 可点击高保真原型 |
| `design/prototype/wireframes.html` | 四工作区线框原型源文件 |
| `design/prototype/design-system.html` | 设计系统板源文件 |
| `design/exports/00-wireframes.png` | 线框原型板 1600×1000 |
| `design/exports/01-overview.png` | Overview 最终设计稿 1600×1000 |
| `design/exports/02-analysis.png` | Analyze 最终设计稿 1600×1000 |
| `design/exports/03-compare.png` | Compare 最终设计稿 1600×1000 |
| `design/exports/04-fit-explorer.png` | FIT Data 最终设计稿 1600×1000 |
| `design/exports/05-design-system.png` | 设计系统板 1600×1000 |

> 说明：本阶段是产品与设计交付，不包含 Rust 产品源码行为变更。全部设计文件为本地 HTML/CSS/Canvas，PNG 可直接导入 Figma、演示文稿或评审系统。
