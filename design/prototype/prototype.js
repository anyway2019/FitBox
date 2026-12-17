(function () {
  'use strict';
  const D = window.FITBOX_DATA;
  const STATE = { screen: 'overview', selectedActivity: 'a1', selectedInterval: 'I3', channelOff: new Set(['temp', 'respiration', 'lr_balance', 'torque']), mapMetric: 'speed', compareAlign: 'distance', zoneMode: 'power', pdcMode: 'activity', search: '' };
  const ICONS = {
    plus: '<path d="M12 5v14M5 12h14"/>',
    minus: '<path d="M5 12h14"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>',
    filter: '<path d="M4 6h16M7 12h10M10 18h4"/>',
    upload: '<path d="M12 16V4m0 0L7.5 8.5M12 4l4.5 4.5"/><path d="M4 15v4h16v-4"/>',
    download: '<path d="M12 4v12m0 0 4.5-4.5M12 16l-4.5-4.5"/><path d="M4 20h16"/>',
    eye: '<path d="M2.8 12s3.4-6 9.2-6 9.2 6 9.2 6-3.4 6-9.2 6-9.2-6-9.2-6Z"/><circle cx="12" cy="12" r="2.4"/>',
    eyeOff: '<path d="m3 3 18 18M10.6 6.2A9.4 9.4 0 0 1 12 6c5.8 0 9.2 6 9.2 6a15 15 0 0 1-2.8 3.5M6.2 6.7A15.3 15.3 0 0 0 2.8 12s3.4 6 9.2 6a9 9 0 0 0 3.2-.6"/>',
    layers: '<path d="m12 3 9 5-9 5-9-5 9-5Z"/><path d="m3 12 9 5 9-5M3 16l9 5 9-5"/>',
    activity: '<path d="M3 12h4l2-7 4 14 2-7h6"/>',
    compare: '<path d="M8 4v16M16 4v16M4 8h8M12 16h8"/>',
    database: '<ellipse cx="12" cy="5.5" rx="8" ry="3"/><path d="M4 5.5v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"/><path d="M4 11.5v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 10v6M12 7.2v.2"/>',
    arrowUpRight: '<path d="M7 17 17 7M8 7h9v9"/>',
    lock: '<rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 2.5 4.5 5.7 4.5 9s-1.5 6.5-4.5 9c-3-2.5-4.5-5.7-4.5-9s1.5-6.5 4.5-9Z"/>',
    fit: '<path d="M8 3H3v5M16 3h5v5M8 21H3v-5M16 21h5v-5"/>',
    tools: '<path d="M14.7 6.3a4 4 0 0 0-5 5L4 17v3h3l5.7-5.7a4 4 0 0 0 5-5l-2.3 2.3-3-3 2.3-2.3Z"/>',
    mountain: '<path d="m3 20 7.2-13 4.2 7 2.1-4L21 20H3Z"/><path d="m9 9 1.5 2.7L12.2 9"/>',
    heart: '<path d="M20.4 5.6a5.1 5.1 0 0 0-7.2 0L12 6.8l-1.2-1.2a5.1 5.1 0 1 0-7.2 7.2L12 21l8.4-8.2a5.1 5.1 0 0 0 0-7.2Z"/>',
    bolt: '<path d="m13 2-8 12h6l-1 8 9-13h-6l0-7Z"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.2 2"/>',
    sliders: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
    flag: '<path d="M5 21V4m0 0h11l-2 4 2 4H5"/>',
    file: '<path d="M6 3h8l4 4v14H6V3Z"/><path d="M14 3v4h4"/>',
    spark: '<path d="m12 3 1.2 4.2L17 9l-3.8 1.8L12 15l-1.2-4.2L7 9l3.8-1.8L12 3Zm6 10 .7 2.3L21 17l-2.3.7L18 20l-.7-2.3L15 17l2.3-.7L18 13Z"/>',
    rows: '<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="7" cy="6" r="1"/><circle cx="7" cy="12" r="1"/><circle cx="7" cy="18" r="1"/>',
    cpu: '<rect x="7" y="7" width="10" height="10" rx="2"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/>',
    wave: '<path d="M2 13h3l2-7 4 13 3-10 2 4h6"/>',
    code: '<path d="m8 7-5 5 5 5M16 7l5 5-5 5M14 4l-4 16"/>',
    chevron: '<path d="m9 6 6 6-6 6"/>',
    check: '<path d="m5 12 4 4L19 6"/>',
    warning: '<path d="M12 3 2.8 19h18.4L12 3Z"/><path d="M12 9v5M12 17v.2"/>',
    play: '<path d="m8 5 11 7-11 7V5Z"/>',
    calendar: '<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M8 3v4M16 3v4M3 10h18"/>',
    link: '<path d="M10 13a5 5 0 0 0 7.1 0l2-2a5 5 0 0 0-7.1-7.1l-1 1"/><path d="M14 11a5 5 0 0 0-7.1 0l-2 2A5 5 0 0 0 12 20.1l1-1"/>'
  };
  function icon(name, cls) {
    const path = ICONS[name] || ICONS.info;
    return `<svg class="icon ${cls || ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
  }
  function seed(i) { const x = Math.sin(i * 12.9898 + 78.233) * 43758.5453; return x - Math.floor(x); }
  function series(n, base, amp, phase, drift, seedOffset) {
    const arr = [];
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1);
      const wave = Math.sin(t * Math.PI * (4.2 + phase * .11) + phase) * amp * .56 + Math.sin(t * Math.PI * 11.8 + phase * .7) * amp * .22 + Math.sin(t * Math.PI * 23 + phase) * amp * .13;
      const noise = (seed(i + seedOffset) - .5) * amp * .35;
      arr.push(base + wave + noise + t * drift);
    }
    return arr;
  }
  const TIMELINE = {
    power: series(260, 198, 128, .8, -18, 3).map(v => Math.max(56, v)),
    hr: series(260, 148, 31, 1.4, 7, 17).map(v => Math.max(92, v)),
    alt: series(260, 438, 168, .2, 64, 41).map(v => Math.max(90, v)),
    speed: series(260, 27.5, 9.5, 1.9, -1.2, 29).map(v => Math.max(9, v))
  };
  const SESSION_MARKERS = [
    { start: .05, end: .11 }, { start: .14, end: .24 }, { start: .40, end: .58, active: true }, { start: .58, end: .63 }, { start: .72, end: .81 }, { start: .94, end: .97 }
  ];
  const ZONES = [
    { name: 'Z1 恢复', pct: 11, time: '18m', w: '#64748B' },
    { name: 'Z2 耐力', pct: 21, time: '35m', w: '#38BDF8' },
    { name: 'Z3 节奏', pct: 17, time: '29m', w: '#34D399' },
    { name: 'Z4 阈值', pct: 9, time: '15m', w: '#A3E635' },
    { name: 'Z5 VO₂', pct: 13, time: '22m', w: '#FACC15' },
    { name: 'Z6 无氧', pct: 19, time: '32m', w: '#FB923C' },
    { name: 'Z7 神经', pct: 10, time: '17m', w: '#F87171' }
  ];

  function sportIcon(sport) {
    if (sport === 'run') return icon('activity', 'sm');
    if (sport === 'tri') return icon('layers', 'sm');
    return icon('bolt', 'sm');
  }
  function mapSvg(id, compare) {
    const route = 'M115 316 C147 286 160 246 186 228 C225 201 239 168 282 157 C320 147 349 106 409 108 C459 110 483 82 528 88 C593 97 624 137 654 184 C676 220 658 258 624 276 C588 294 551 280 517 292 C470 310 427 314 386 292 C346 271 315 277 278 297 C242 317 205 340 167 331 C142 325 123 323 115 316 Z';
    const roads = [
      ['M0 80 C115 61 185 96 270 72 C365 44 443 85 532 61 C617 39 690 62 760 47', 2.2],
      ['M0 164 C105 152 178 186 285 161 C382 138 476 158 568 139 C647 122 706 137 760 122', 1.2],
      ['M0 250 C91 228 198 253 289 230 C371 210 430 231 511 216 C609 198 691 222 760 202', 1.7],
      ['M0 337 C130 313 230 348 333 319 C436 291 523 316 631 291 C694 276 732 288 760 280', 1.1],
      ['M78 0 C96 81 83 138 117 208 C152 280 138 336 125 400', 1.7],
      ['M229 0 C204 84 257 134 243 209 C225 287 278 340 263 400', 1.1],
      ['M344 0 C329 80 385 144 366 223 C351 286 387 346 381 400', 1.6],
      ['M502 0 C485 86 521 158 493 236 C472 297 515 345 504 400', 1.2],
      ['M635 0 C617 72 665 143 647 221 C630 287 674 341 660 400', 1.4]
    ].map(([d, w]) => `<path d="${d}" stroke="#27313D" stroke-width="${w}" fill="none" opacity="${w > 1.5 ? .8 : .52}"/>`).join('');
    const labels = `<g fill="#758192" font-family="Segoe UI, sans-serif" font-size="10" opacity=".78"><text x="58" y="52">莫干山</text><text x="538" y="56">筏头乡</text><text x="610" y="336">304 省道</text><text x="206" y="350">对河口</text><text x="301" y="118">南路</text><text x="455" y="250">后坞</text></g>`;
    const water = `<path d="M706 0 C667 79 716 135 677 211 C642 279 696 339 670 400" fill="none" stroke="#0D3447" stroke-width="28" opacity=".85"/><path d="M707 0 C668 79 717 135 678 211 C643 279 697 339 671 400" fill="none" stroke="#16506A" stroke-width="2" opacity=".7"/>`;
    const routeLayers = compare
      ? `<path d="${route}" transform="translate(7 -5)" fill="none" stroke="#0A0C0F" stroke-width="10" opacity=".85"/><path d="${route}" transform="translate(7 -5)" fill="none" stroke="#60A5FA" stroke-width="4.2" stroke-dasharray="10 7" stroke-linecap="round"/><path d="${route}" fill="none" stroke="#0A0C0F" stroke-width="10" opacity=".85"/><path d="${route}" fill="none" stroke="#FC4C02" stroke-width="4.4" stroke-linecap="round"/><circle cx="115" cy="316" r="7" fill="#FC4C02" stroke="#0A0C0F" stroke-width="3"/><rect x="647" y="174" width="14" height="14" rx="2" fill="#60A5FA" stroke="#0A0C0F" stroke-width="3"/>`
      : `<path d="${route}" fill="none" stroke="#080A0D" stroke-width="12" opacity=".72" stroke-linecap="round"/><path d="${route}" fill="none" stroke="#3A414B" stroke-width="7" opacity=".72" stroke-linecap="round"/><path id="${id}-route" d="${route}" fill="none" stroke="url(#${id}-routeGradient)" stroke-width="4.8" stroke-linecap="round"/><circle cx="115" cy="316" r="7" fill="#34D399" stroke="#0A0C0F" stroke-width="3"/><rect x="647" y="173" width="14" height="14" rx="2" fill="#F3F5F7" stroke="#0A0C0F" stroke-width="3"/><circle cx="493" cy="270" r="9" fill="#0A0C0F" stroke="#FC4C02" stroke-width="2.5"/><circle cx="493" cy="270" r="4" fill="#FC4C02"/>`;
    return `<svg viewBox="0 0 760 400" preserveAspectRatio="xMidYMid slice" aria-label="活动路线地图">
      <defs>
        <pattern id="${id}-grid" width="40" height="40" patternUnits="userSpaceOnUse"><path d="M40 0H0v40" fill="none" stroke="#1A2029" stroke-width="1"/></pattern>
        <linearGradient id="${id}-routeGradient" x1="0%" y1="0%" x2="100%" y2="0%"><stop offset="0%" stop-color="#38BDF8"/><stop offset="36%" stop-color="#34D399"/><stop offset="68%" stop-color="#FACC15"/><stop offset="100%" stop-color="#FB923C"/></linearGradient>
        <radialGradient id="${id}-glow" cx="52%" cy="44%" r="58%"><stop offset="0%" stop-color="#1A2631" stop-opacity=".36"/><stop offset="100%" stop-color="#0C1015" stop-opacity="0"/></radialGradient>
      </defs>
      <rect width="760" height="400" fill="#0C1015"/>
      <rect width="760" height="400" fill="url(#${id}-grid)" opacity=".5"/>
      <rect width="760" height="400" fill="url(#${id}-glow)"/>
      <path d="M18 208 C92 170 151 186 211 152 C276 116 349 130 405 91 C476 44 566 50 601 108 C636 167 582 201 637 247 C682 285 697 337 733 400 L0 400 L0 235 Z" fill="#10201C" opacity=".52"/>
      <path d="M420 0 C448 53 427 100 467 145 C510 193 482 244 520 285 C547 314 542 358 554 400 L760 400 L760 0 Z" fill="#12191F" opacity=".6"/>
      ${water}<g>${roads}</g>${labels}
      ${routeLayers}
    </svg>`;
  }
  function sparkSvg(kind) {
    const paths = {
      stable: 'M2 19 C10 16 14 13 21 13 C28 13 32 8 39 9 C46 10 50 7 58 8',
      drift: 'M2 8 C10 6 15 10 22 9 C30 8 34 14 41 13 C49 12 53 17 58 18',
      peak: 'M2 22 C9 22 15 18 20 10 C25 2 29 19 35 20 C43 21 49 5 58 3'
    };
    return `<svg class="mini-spark" viewBox="0 0 60 26" fill="none"><path d="${paths[kind]}" stroke="${kind === 'peak' ? '#FC4C02' : kind === 'drift' ? '#FACC15' : '#34D399'}" stroke-width="1.8" stroke-linecap="round"/></svg>`;
  }
  function sourceLabel(source) {
    if (source === 'file') return '<span class="source-tag">文件</span>';
    if (source === 'estimate') return '<span class="source-tag est">估算</span>';
    return '<span class="source-tag est">推导</span>';
  }

  function projectBin() {
    const items = D.activities.map(a => `
      <button class="activity-item ${a.id === STATE.selectedActivity ? 'active' : ''}" data-activity="${a.id}">
        <span class="sport-box ${a.sport === 'run' ? 'sport-run' : a.sport === 'tri' ? 'sport-tri' : ''}">${sportIcon(a.sport)}</span>
        <span class="activity-text"><span class="activity-name">${a.name}</span><span class="activity-sub"><span class="tabular">${a.distance}</span><span>·</span><span class="tabular">${a.duration}</span></span></span>
        <span class="activity-status ${a.status === 'warn' ? 'warn' : ''}"></span>
      </button>`).join('');
    return `<aside class="project-bin">
      <div class="bin-top"><div class="brand"><span class="brand-mark">F</span><span>FitBox</span></div><div class="bin-top-actions"><button class="icon-btn" title="筛选">${icon('filter','sm')}</button><button class="icon-btn primary" title="导入 FIT" data-action="import">${icon('plus','sm')}</button></div></div>
      <div class="bin-tabs"><button class="bin-tab active">活动</button><button class="bin-tab">文件</button></div>
      <div class="bin-search"><div class="search-wrap">${icon('search','sm')}<input id="binSearch" placeholder="搜索活动、日期或设备" value=""></div></div>
      <div class="current-card"><div class="eyebrow">当前活动</div><div class="current-title-row"><span class="current-title">${D.selected.name}</span><span class="badge accent">骑行</span></div><div class="current-meta"><span class="tabular">${D.selected.date}</span><span>·</span><span>${D.selected.device}</span></div></div>
      <div class="bin-section-head"><span>已加载活动</span><span>12 个文件</span></div>
      <div class="activity-list" id="activityList">${items}</div>
      <button class="import-zone" data-action="import"><span class="import-plus">${icon('plus','sm')}</span><span class="import-copy"><strong>拖入 FIT 文件</strong><span>或点击 + 选择文件 · 本地处理</span></span></button>
      <div class="bin-footer"><span>共 12 个文件</span><span class="local-tag">${icon('lock','sm')} 未上传</span></div>
    </aside>`;
  }
  function topbar() {
    const tabs = [
      ['overview','概览','activity','1'], ['analysis','分析','layers','2'], ['compare','对比','compare','3'], ['data','FIT 数据','database','4']
    ];
    return `<header class="topbar">
      <nav class="mode-tabs">${tabs.map(([id,label,ic,key]) => `<button class="mode-tab ${STATE.screen === id ? 'active' : ''}" data-screen="${id}">${icon(ic,'sm')}<span>${label}</span><span class="shortcut">${key}</span></button>`).join('')}</nav>
      <div class="topbar-actions"><span class="scope-chip">${icon('calendar','sm')}<strong>12 月 12 日</strong><span>· 全部活动</span></span><button class="lang-chip" data-action="lang">${icon('globe','sm')} EN</button><button class="export-btn" data-action="export">${icon('download','sm')} 导出</button></div>
    </header>`;
  }

  function metricTiles() {
    return D.selected.metrics.map(m => `<div class="metric-tile"><div class="metric-label">${m.label}</div><div class="metric-value"><span>${m.value}</span><span class="metric-unit">${m.unit}</span></div><div class="metric-footer"><span>${m.label === '标准化功率' ? '含恢复与暂停' : m.label === '移动时间' ? '派生口径' : '活动汇总'}</span>${sourceLabel(m.source)}</div></div>`).join('');
  }
  function overviewHTML() {
    const metrics = [
      ['速度', 'speed'], ['功率', 'power'], ['心率', 'hr'], ['海拔', 'alt']
    ];
    return `<section class="screen overview-view ${STATE.screen === 'overview' ? 'active' : ''}" data-view="overview">
      <div class="overview-grid">
        <section class="panel map-panel">
          <div class="panel-head"><div class="panel-title">${icon('mountain','sm')}<span>路线</span><span class="sub">78.6 km · 1,184 m 爬升</span></div><div class="panel-actions"><div class="seg" id="mapMetricSeg">${metrics.map(([l,v]) => `<button data-map-metric="${v}" class="${STATE.mapMetric === v ? 'active' : ''}">${l}</button>`).join('')}</div></div></div>
          <div class="map-wrap">
            <div class="map-canvas">${mapSvg('mapOverview', false)}</div>
            <span class="map-point-label start">起点 08:42</span><span class="map-point-label finish">终点 11:30</span><span class="map-point-label cursor">01:37:20</span>
            <div class="map-controls"><button class="map-control-btn" data-action="zoom-in" title="放大">${icon('plus','sm')}</button><button class="map-control-btn" data-action="zoom-out" title="缩小">${icon('minus','sm')}</button><button class="map-control-btn" data-action="fit-map" title="适应路线">${icon('fit','sm')}</button></div>
            <div class="map-legend"><span class="legend-label" id="mapLegendLabel">速度</span><span class="legend-gradient" id="mapLegendGradient"></span><span class="legend-range" id="mapLegendRange">9.8–42.4 km/h</span></div>
            <span class="map-attribution">地图数据 · 高德 / OpenStreetMap</span>
          </div>
        </section>
        <section class="panel summary-panel">
          <div class="panel-head"><div class="panel-title">${icon('spark','sm')}<span>活动概览</span></div><div class="panel-actions"><span class="badge good">${icon('check','sm')} 质量 96</span></div></div>
          <div class="summary-body">
            <div class="activity-hero"><div><div class="eyebrow">公路骑行 · 周六耐力</div><h2>莫干山耐力骑</h2><div class="meta"><span class="tabular">2026-12-12 · 08:42</span><span>·</span><span>Garmin Edge 1050</span></div></div><div class="hero-score"><div class="score">188</div><div class="label">TSS 估算</div></div></div>
            <div class="overview-metrics">${metricTiles()}</div>
            <div class="sub-metric-row">${D.selected.subMetrics.map(s => `<div class="sub-metric"><span>${s.label}</span><strong>${s.value}</strong></div>`).join('')}</div>
            <div class="summary-foot"><span class="device">${icon('cpu','sm')} 9,042 records · 2 sessions</span><span>FIT 2.0 · 开发者字段 7</span></div>
          </div>
        </section>
      </div>
      <div class="insight-strip">
        <article class="insight-card"><div class="insight-icon">${icon('activity','lg')}</div><div class="insight-content"><div class="insight-top"><strong>后半程输出稳定</strong><span class="badge good">正向</span></div><div class="insight-detail">前 / 后半程 194W → 190W（−2.1%）</div><button class="insight-link" data-open-interval="I2">查看区间 ${icon('arrowUpRight','sm')}</button></div>${sparkSvg('stable')}</article>
        <article class="insight-card"><div class="insight-icon">${icon('heart','lg')}</div><div class="insight-content"><div class="insight-top"><strong>有氧解耦 4.8%</strong><span class="badge good">较低</span></div><div class="insight-detail">稳态段 01:08–01:42 · 低于 5% 阈值</div><button class="insight-link" data-open-interval="I3">查看区间 ${icon('arrowUpRight','sm')}</button></div>${sparkSvg('drift')}</article>
        <article class="insight-card"><div class="insight-icon">${icon('bolt','lg')}</div><div class="insight-content"><div class="insight-top"><strong>高光区间 I3</strong><span class="badge accent">20 分钟</span></div><div class="insight-detail">302W · 1.29× FTP · 平均心率 169 bpm</div><button class="insight-link" data-open-interval="I3">查看区间 ${icon('arrowUpRight','sm')}</button></div>${sparkSvg('peak')}</article>
      </div>
      <section class="panel timeline-panel">
        <div class="panel-head"><div class="panel-title">${icon('wave','sm')}<span>时间轴</span><span class="sub">同步光标 · 拖动缩放 · 双击复位</span></div><div class="timeline-head-readout"><span class="readout-pair"><i class="readout-dot" style="background:#FACC15"></i>204 W</span><span class="readout-pair"><i class="readout-dot" style="background:#F87171"></i>151 bpm</span><span class="readout-pair"><i class="readout-dot" style="background:#8B5CF6"></i>412 m</span><span class="chart-hint">01:37:20</span></div></div>
        <div class="timeline-wrap"><canvas id="timelineCanvas"></canvas></div>
      </section>
    </section>`;
  }

  function analysisHTML() {
    const visibleIntervals = D.intervals.slice(0, 5);
    return `<section class="screen analyze-view ${STATE.screen === 'analysis' ? 'active' : ''}" data-view="analysis">
      <div class="analysis-header"><div class="analysis-title"><h1>区间分析</h1><p>自动检测 6 个功率区间 · 高强度 47m 32s · 所有结果可追溯与手动覆盖</p></div><div class="analysis-header-actions"><div class="seg"><button class="active">全部</button><button>功率</button><button>心率</button><button>爬坡</button></div><button class="ghost-btn">${icon('sliders','sm')} 手动区间</button><button class="primary-btn" data-action="detect">${icon('spark','sm')} 自动检测</button></div></div>
      <div class="analysis-top">
        <section class="panel pdc-panel">
          <div class="panel-head"><div class="panel-title">${icon('activity','sm')}<span>功率–时长曲线</span><span class="sub">1s → 最长活动</span></div><div class="panel-actions"><span class="badge accent">eFTP 234 W · 估算</span><div class="seg"><button class="active">当前活动</button><button>近 90 天</button></div></div></div>
          <div class="canvas-wrap"><canvas id="pdcCanvas"></canvas></div>
        </section>
        <section class="panel zones-panel">
          <div class="panel-head"><div class="panel-title">${icon('rows','sm')}<span>区间分布</span><span class="sub">基于 FTP 234W</span></div><div class="panel-actions"><div class="seg">
            <button data-zone-mode="power" class="${STATE.zoneMode === 'power' ? 'active' : ''}">功率</button><button data-zone-mode="hr" class="${STATE.zoneMode === 'hr' ? 'active' : ''}">心率</button></div></div></div>
          <div class="zones-body" id="zonesBody">
            <div><div class="zone-group-title"><span>功率区间</span><span>总计 2h 48m</span></div><div class="zone-rows">${ZONES.map(z => `<div class="zone-row"><span class="zone-name">${z.name}</span><span class="zone-bar"><i style="width:${z.pct}%;background:${z.w}"></i></span><span class="zone-value">${z.time}</span></div>`).join('')}</div></div>
            <div><div class="zone-group-title"><span>心率区间</span><span>Z4 阈值 = 15%</span></div><div class="zone-bar" style="height:9px;display:flex;gap:2px;background:transparent"><i style="width:18%;background:#64748B"></i><i style="width:24%;background:#38BDF8"></i><i style="width:25%;background:#34D399"></i><i style="width:15%;background:#FACC15"></i><i style="width:18%;background:#F87171"></i></div></div>
          </div>
        </section>
      </div>
      <div class="analysis-mid">
        <section class="panel interval-timeline-panel">
          <div class="panel-head"><div class="panel-title">${icon('layers','sm')}<span>检测到的区间</span><span class="sub">点击区间即可定位时间轴与地图</span></div><div class="panel-actions"><span class="badge good">6 个自动区间</span><span class="badge">置信度 ≥ 81%</span></div></div>
          <div class="interval-track">${D.intervals.map(i => `<button class="interval-block ${i.id === STATE.selectedInterval ? 'selected' : ''}" data-interval="${i.id}" style="left:${i.start * 100}%;width:${(i.end - i.start) * 100}%;background:${i.color}">${i.id}</button>`).join('')}</div>
          <div class="interval-detail-wrap"><canvas id="intervalCanvas"></canvas></div>
        </section>
        <section class="panel interval-list-panel">
          <div class="panel-head"><div class="panel-title">${icon('rows','sm')}<span>区间列表</span></div><div class="panel-actions"><span class="sub" style="color:var(--faint);font-size:10px">按强度排序</span></div></div>
          <div class="interval-list" id="intervalList">${visibleIntervals.map(i => `<button class="interval-item ${i.id === STATE.selectedInterval ? 'active' : ''}" data-interval="${i.id}"><span class="interval-num">${i.id}</span><span><span class="interval-name">${i.label}</span><span class="interval-sub"><span class="tabular">${i.dur}</span><span>·</span><span class="tabular">${i.range}</span></span></span><span class="interval-main">${i.power} W<span class="interval-pct">${i.ifv}× FTP</span></span></button>`).join('')}</div>
        </section>
      </div>
      <section class="panel analysis-bottom">
        <div class="panel-head"><div class="panel-title">${icon('rows','sm')}<span>区间明细</span><span class="sub">自动口径 · 可编辑</span></div><div class="panel-actions"><span class="badge">6 个区间</span><button class="ghost-btn">${icon('download','sm')} CSV</button></div></div>
        <div class="table-scroll"><table class="data-table"><colgroup><col style="width:52px"><col style="width:19%"><col style="width:15%"><col style="width:12%"><col style="width:11%"><col style="width:11%"><col style="width:12%"><col style="width:10%"></colgroup><thead><tr><th>ID</th><th>区间 / 状态</th><th>时长 · 距离</th><th class="right">平均功率</th><th class="right">NP</th><th class="right">平均心率</th><th class="right">IF / 置信度</th><th class="right">操作</th></tr></thead><tbody>${D.intervals.map(i => `<tr class="${i.id === STATE.selectedInterval ? 'active' : ''}" data-interval-row="${i.id}"><td class="num"><span class="type-dot" style="background:${i.color}"></span>${i.id}</td><td>${i.label}</td><td class="num">${i.dur} · ${i.dist}</td><td class="num right">${i.power} W</td><td class="num right">${i.np} W</td><td class="num right">${i.hr} bpm</td><td class="num right">${i.ifv} · ${i.conf}%</td><td class="right">${i.id === 'I3' ? '<span class="badge accent">高潮</span>' : '<span class="muted">定位</span>'}</td></tr>`).join('')}</tbody></table></div>
      </section>
    </section>`;
  }

  function compareHTML() {
    return `<section class="screen compare-view ${STATE.screen === 'compare' ? 'active' : ''}" data-view="compare">
      <div class="compare-header"><div class="compare-title"><h1>活动对比</h1><p>按距离对齐 · 路线相似度 94% · 差异优先</p></div><div class="compare-pair"><span class="compare-chip a"><i class="dot" style="background:#FC4C02"></i>A · 12 月 12 日</span><span class="compare-vs">VS</span><span class="compare-chip b"><i class="dot" style="background:#60A5FA"></i>B · 11 月 29 日</span><div class="seg"><button data-compare-align="time" class="${STATE.compareAlign === 'time' ? 'active' : ''}">按耗时</button><button data-compare-align="distance" class="${STATE.compareAlign === 'distance' ? 'active' : ''}">按距离</button></div></div></div>
      <div class="compare-grid">
        <section class="panel compare-map-panel">
          <div class="panel-head"><div class="panel-title">${icon('mountain','sm')}<span>路线叠加</span><span class="sub">同一路线 · 2 次记录</span></div><div class="panel-actions"><div class="compare-legend"><span class="legend-line"><i class="legend-stroke" style="border-color:#FC4C02"></i>A · 本次</span><span class="legend-line"><i class="legend-stroke dashed" style="border-color:#60A5FA"></i>B · 历史</span></div><span class="badge good">相似度 94%</span></div></div>
          <div class="map-wrap"><div class="map-canvas">${mapSvg('mapCompare', true)}</div><span class="map-point-label start">A 起点</span><span class="map-point-label finish">B 同路线</span><div class="map-controls"><button class="map-control-btn">${icon('plus','sm')}</button><button class="map-control-btn">${icon('minus','sm')}</button><button class="map-control-btn">${icon('fit','sm')}</button></div><span class="map-attribution">路线匹配 · 距离容差 35 m</span></div>
        </section>
        <section class="panel compare-summary">
          <div class="panel-head"><div class="panel-title">${icon('spark','sm')}<span>对比摘要</span><span class="sub">A 相对 B</span></div><div class="panel-actions"><span class="badge blue">A 更高效</span></div></div>
          <div class="compare-summary-body">
            <div class="compare-activity-block"><div class="compare-activity-mini a"><strong>莫干山耐力骑</strong><span>12 月 12 日 · 78.6 km</span></div><div class="compare-activity-mini b"><strong>莫干山耐力骑</strong><span>11 月 29 日 · 79.1 km</span></div></div>
            <div class="compare-metrics">${D.compareSummary.map(m => `<div class="compare-metric"><div class="label">${m.label}</div><div class="values"><span class="a">${m.a}</span><span class="b">${m.b}</span></div><span class="delta ${m.tone}">${m.delta} <span class="muted">${m.pct}</span></span></div>`).join('')}</div>
            <div class="big-diff-callout"><div><strong>最大差异：爬坡段 I3</strong><span>本次快 18 秒 · 平均功率 +14W · 平均心率 +6 bpm</span></div><button data-action="compare-focus">查看片段 ${icon('arrowUpRight','sm')}</button></div>
          </div>
        </section>
      </div>
      <section class="panel compare-bottom">
        <div class="panel-head"><div class="panel-title">${icon('activity','sm')}<span>对齐曲线</span><span class="sub">功率 30s 平滑 · 共享距离轴</span></div><div class="panel-actions"><span class="badge accent">差异峰值 +52W</span><span class="badge good">A 更快 2:40</span></div></div>
        <div class="compare-chart-wrap"><canvas id="compareCanvas"></canvas></div>
        <div class="compare-channel-footer"><div class="compare-legend"><span class="legend-line"><i class="legend-stroke" style="border-color:#FC4C02"></i>A 本次</span><span class="legend-line"><i class="legend-stroke dashed" style="border-color:#60A5FA"></i>B 历史</span><span class="legend-line"><i class="legend-stroke" style="border-color:#34D399"></i>差值区域</span></div><span>移动平均 · 30 秒</span></div>
        <div class="compare-stats-row"><div class="compare-stat"><span>共同区间</span><strong>4 个</strong></div><div class="compare-stat"><span>差异最大</span><strong>爬坡 I3 · +18s</strong></div><div class="compare-stat"><span>心率代价</span><strong>+6 bpm</strong></div><div class="compare-stat"><span>路线重合</span><strong>94.2%</strong></div></div>
      </section>
    </section>`;
  }

  function dataHTML() {
    const messages = D.messages.map(m => `<button class="message-item ${m.active ? 'active' : ''}" data-message="${m.name}">${icon(m.icon,'sm')}<span class="name">${m.name}</span><span class="count">${m.count}${m.badge ? ' ' + m.badge : ''}</span></button>`).join('');
    const fieldRows = D.fields.map(f => `<tr class="${f.selected ? 'selected' : ''}" data-field="${f.name}"><td class="field-name">${f.name}</td><td><span class="badge ${f.source === 'developer' ? 'dev' : f.source === 'hrv' ? 'blue' : ''}">${f.source === 'developer' ? '发展者' : f.source === 'hrv' ? 'HRV' : '原生'}</span></td><td class="tabular">${f.type}</td><td>${f.unit}</td><td><div class="coverage-cell"><span class="coverage-bar"><i style="width:${f.coverage}%;background:${f.coverage < 90 ? '#FACC15' : '#34D399'}"></i></span><span>${f.coverage}%</span></div></td><td class="tabular">${f.interval}</td><td><button class="add-layer-btn" data-add-layer="${f.name}">${f.render === '地图' ? '地图' : f.render === 'HRV 专用' ? 'HRV' : '加入图层'}</button></td></tr>`).join('');
    const raw = [
      ['timestamp', '2026-12-12T09:41:19Z'], ['position_lat', '336128863'], ['position_long', '-1196662733'], ['distance', '52714.2 m'], ['enhanced_speed', '8.24 m/s'], ['enhanced_altitude', '412.6 m'], ['heart_rate', '151 bpm'], ['power', '204 W'], ['cadence', '86 rpm'], ['temperature', '24 °C'], ['left_right_balance', '49.6 % left'], ['developer_data_index', '2']
    ];
    return `<section class="screen data-view ${STATE.screen === 'data' ? 'active' : ''}" data-view="data">
      <div class="health-strip">
        <div class="health-card"><div class="label">读取耗时</div><div class="value">18 <small>ms</small></div><div class="sub">9,042 records · 2 sessions</div></div>
        <div class="health-card"><div class="label">数据质量</div><div class="value">96 <small>/ 100</small></div><div class="sub">优秀 · 4 项检查</div></div>
        <div class="health-card"><div class="label">字段发现</div><div class="value">38 <small>fields</small></div><div class="sub">30 native · 8 developer</div></div>
        <div class="health-card warn"><div class="label">异常提示</div><div class="value">3 <small>项</small></div><div class="sub">1 功率尖峰 · 2 GPS 跳跃</div></div>
        <div class="health-card"><div class="label">消息类型</div><div class="value">14 <small>types</small></div><div class="sub">6 required · 8 optional</div></div>
      </div>
      <div class="data-content">
        <section class="panel message-rail"><div class="panel-head"><div class="panel-title">${icon('database','sm')}<span>消息类型</span></div><div class="panel-actions"><span class="badge">14</span></div></div><div class="message-list">${messages}</div></section>
        <div class="registry-stack">
          <section class="panel registry-panel"><div class="panel-head"><div class="panel-title">${icon('rows','sm')}<span>字段注册表</span><span class="sub">record · 38 fields</span></div><div class="panel-actions"><div class="seg"><button class="active">全部</button><button>原生</button><button>开发者</button></div></div></div><div class="field-table-scroll"><table class="registry-table"><colgroup><col style="width:25%"><col style="width:11%"><col style="width:11%"><col style="width:11%"><col style="width:16%"><col style="width:10%"><col style="width:16%"></colgroup><thead><tr><th>字段</th><th>来源</th><th>类型</th><th>单位</th><th>覆盖率</th><th>采样</th><th>可视化</th></tr></thead><tbody>${fieldRows}</tbody></table></div></section>
          <section class="panel raw-panel"><div class="panel-head"><div class="panel-title">${icon('code','sm')}<span>原始消息预览</span><span class="sub">record #4872 · 01:37:20</span></div><div class="panel-actions"><span class="badge">原始值</span></div></div><div class="raw-body">${raw.map(([k,v]) => `<div class="raw-cell"><span>${k}</span><strong>${v}</strong></div>`).join('')}</div></section>
        </div>
      </div>
    </section>`;
  }

  function layerRows(ids) {
    return ids.map(id => {
      const c = D.channels.find(x => x.id === id);
      const off = STATE.channelOff.has(id);
      return `<div class="layer-row ${off ? 'off' : ''}" data-channel="${id}"><span class="layer-color" style="background:${c.color}"></span><span class="layer-main"><span class="layer-name">${c.name}${c.developer ? '<span class="dev-pill">DEV</span>' : ''}</span></span><span class="layer-value">${c.coverage}% · ${c.value}</span><button class="eye-btn" data-toggle-channel="${id}" title="${off ? '显示' : '隐藏'}">${icon(off ? 'eyeOff' : 'eye', 'sm')}</button></div>`;
    }).join('');
  }
  function inspectorHTML() {
    const active = D.intervals.find(i => i.id === STATE.selectedInterval) || D.intervals[2];
    const channelsCore = layerRows(['power','hr','alt','speed']);
    const channelsSensor = layerRows(['cadence','temp','respiration']);
    const channelsDev = layerRows(['lr_balance','torque']);
    const overview = `<div class="inspector-screen ${STATE.screen === 'overview' ? '' : 'hidden'}" data-inspector="overview"><div class="inspector-body">
      <section class="inspector-section"><div class="section-head"><span>核心通道</span><span class="count">4 / 4 可见</span></div><div class="channels-group">${channelsCore}</div></section>
      <section class="inspector-section"><div class="section-head"><span>传感器</span><span class="count">3 / 3</span></div><div class="channels-group">${channelsSensor}</div></section>
      <section class="inspector-section"><div class="section-head"><span>开发者字段</span><span class="count">2 / 2</span></div><div class="channels-group">${channelsDev}</div></section>
      <section class="inspector-section"><div class="section-head"><span>数据质量</span><span class="count">自动检查</span></div><div class="quality-card"><div class="quality-top"><div class="quality-score">96 <small>/ 100</small></div><span class="quality-state">优秀</span></div><div class="quality-bar"><div class="quality-fill" style="width:96%"></div></div><div class="quality-list">${D.qualityChecks.map(q => `<div class="quality-item"><span>${q.label}</span><strong style="color:${q.status === 'warn' ? '#FBBF24' : '#F3F5F7'}">${q.value}</strong></div>`).join('')}</div><button class="quality-link" data-screen="data">查看数据健康 ${icon('arrowUpRight','sm')}</button></div></section>
      <section class="inspector-section"><div class="section-head"><span>当前光标</span><span class="count">联动</span></div><div class="cursor-readout"><div class="cursor-time"><span>01:37:20 · 第 5,842 条记录</span><strong>58%</strong></div><div class="cursor-values"><div class="cursor-val"><span>功率</span><strong>204 W</strong></div><div class="cursor-val"><span>心率</span><strong>151</strong></div><div class="cursor-val"><span>海拔</span><strong>412 m</strong></div></div></div></section>
      <div class="local-note">${icon('lock','sm')} 本地处理 · 原始文件保持不变</div>
    </div></div>`;
    const analysis = `<div class="inspector-screen ${STATE.screen === 'analysis' ? '' : 'hidden'}" data-inspector="analysis"><div class="inspector-body">
      <section class="inspector-section"><div class="section-head"><span>选中区间</span><span class="count">自动检测</span></div><div class="selected-interval-card"><div class="selected-interval-head"><span class="interval-id-badge"><i class="type-dot" style="background:${active.color};margin:0"></i>${active.id} · ${active.label}</span><span class="badge good">置信度 ${active.conf}%</span></div><div class="interval-hero-value">${active.np}<small>NP · W</small></div><div class="interval-kv"><div class="kv"><span>平均功率</span><strong>${active.power} W</strong></div><div class="kv"><span>时长 · 距离</span><strong>${active.dur} · ${active.dist}</strong></div><div class="kv"><span>平均 / 最大心率</span><strong>${active.hr} / 174 bpm</strong></div><div class="kv"><span>平均踏频</span><strong>${active.cadence} rpm</strong></div><div class="kv"><span>强度系数</span><strong>${active.ifv} × FTP</strong></div><div class="kv"><span>范围</span><strong>${active.range}</strong></div></div><div class="confidence-line"><span>匹配度</span><div class="bar"><i style="width:${active.conf}%"></i></div><span class="tabular">${active.conf}%</span></div></div></section>
      <section class="inspector-section"><div class="section-head"><span>检测依据</span><span class="count">可解释</span></div><div class="quality-card"><div class="insight-detail">持续 20 分钟高于 1.20× FTP，前有 4 分钟恢复段</div><div class="quality-list"><div class="quality-item"><span>功率阈值</span><strong>≥ 282 W</strong></div><div class="quality-item"><span>最小持续</span><strong>3 min</strong></div><button class="quality-link">编辑检测规则 ${icon('arrowUpRight','sm')}</button></div></div></section>
      <section class="inspector-section"><div class="section-head"><span>操作</span><span class="count">同步选区</span></div><div class="selected-interval-card"><div class="action-row"><button class="soft-btn" data-action="locate">${icon('fit','sm')} 定位</button><button class="soft-btn" data-action="compare-add">${icon('compare','sm')} 加入对比</button></div><div class="action-row"><button class="ghost-btn">重命名</button><button class="ghost-btn">拆分区间</button></div></div></section>
      <div class="local-note">${icon('info','sm')} 自动区间可手动覆盖，原始 Lap 不会被修改</div>
    </div></div>`;
    const compare = `<div class="inspector-screen ${STATE.screen === 'compare' ? '' : 'hidden'}" data-inspector="compare"><div class="inspector-body">
      <section class="inspector-section"><div class="section-head"><span>对比设置</span><span class="count">A vs B</span></div><div class="quality-card"><div class="layer-row" style="padding-left:0"><span class="layer-color" style="background:#FC4C02"></span><span>本次 · 12 月 12 日</span><span class="check">${icon('check','sm')}</span></div><div class="layer-row" style="padding-left:0"><span class="layer-color" style="background:#60A5FA"></span><span>历史 · 11 月 29 日</span><span class="check">${icon('check','sm')}</span></div><div class="quality-list"><div class="quality-item"><span>对齐方式</span><strong>${STATE.compareAlign === 'distance' ? '距离' : '耗时'}</strong></div><div class="quality-item"><span>平滑窗口</span><strong>30 s</strong></div><div class="quality-item"><span>路线容差</span><strong>35 m</strong></div><div class="quality-item"><span>坐标匹配</span><strong>94.2%</strong></div></div></div></section>
      <section class="inspector-section"><div class="section-head"><span>显示通道</span><span class="count">3 个</span></div><div class="channels-group">${layerRows(['power','hr','alt'])}</div></section>
      <section class="inspector-section"><div class="section-head"><span>差异解释</span><span class="count">证据</span></div><div class="field-detail-card"><div class="field-detail-name" style="color:#FFB99E">爬坡 I3 +18 秒</div><div class="field-desc">相同路线、平均坡度 −0.1%；本次平均功率高 14 W，心率高 6 bpm，体重未记录。</div><div class="inspector-note"><strong>提示：</strong>这更像配速策略与输出差异，而不是路线差异。</div><button class="primary-btn" data-action="compare-focus">定位差异片段</button></div></section>
    </div></div>`;
    const data = `<div class="inspector-screen ${STATE.screen === 'data' ? '' : 'hidden'}" data-inspector="data"><div class="inspector-body">
      <section class="inspector-section"><div class="section-head"><span>字段详情</span><span class="badge dev">开发者字段</span></div><div class="field-detail-card"><div class="field-detail-name">left_right_balance</div><div class="field-desc">连接 IQ 功率字段写入的左右功率平衡。带原生字段覆盖提示，可参与派生统计。</div><div class="field-detail-grid"><div class="field-detail"><span>来源应用</span><strong>Connect IQ Power</strong></div><div class="field-detail"><span>基础类型</span><strong>uint8</strong></div><div class="field-detail"><span>单位</span><strong>% left</strong></div><div class="field-detail"><span>原生覆盖</span><strong>power / 平衡</strong></div><div class="field-detail"><span>覆盖率</span><strong>84.0%</strong></div><div class="field-detail"><span>平均采样</span><strong>1.20 s</strong></div></div><div class="inspector-note"><strong>缺失不是 0：</strong>该字段只在 01:40–02:20 传感器连接期间出现，图表会保留断点。</div><button class="primary-btn" data-add-layer="left_right_balance">${icon('layers','sm')} 加入时间轴图层</button></div></section>
      <section class="inspector-section"><div class="section-head"><span>数据健康</span><span class="count">3 项提示</span></div><div class="quality-card"><div class="quality-list"><div class="quality-item"><span>GPS 覆盖</span><strong>98.1%</strong></div><div class="quality-item"><span>采样连续性</span><strong>99.4%</strong></div><div class="quality-item"><span>异常点</span><strong style="color:#FBBF24">3 处</strong></div><div class="quality-item"><span>原始文件</span><strong>只读</strong></div></div><button class="quality-link">查看 CRC 与截断检查 ${icon('arrowUpRight','sm')}</button></div></section>
      <section class="inspector-section"><div class="section-head"><span>会话</span><span class="count">2 个</span></div><div class="field-detail-card"><div class="layer-row" style="padding-left:0"><span class="layer-color" style="background:#FC4C02"></span><span>计时器 · 主活动</span><span class="tabular">2:48:20</span></div><div class="layer-row" style="padding-left:0"><span class="layer-color" style="background:#60A5FA"></span><span>换项 · 未计入</span><span class="tabular">02:14</span></div></div></section>
    </div></div>`;
    return `<div class="inspector-head"><div class="inspector-title">${icon('sliders','sm')}<span>Inspector</span></div><button class="icon-btn" title="收起 Inspector">${icon('chevron','sm')}</button></div>${overview}${analysis}${compare}${data}`;
  }

  // ── Canvas rendering ───────────────────────────────────────────────
  function setupCanvas(canvas) {
    if (!canvas) return null;
    const host = canvas.parentElement;
    const w = Math.max(1, Math.floor(host.clientWidth));
    const h = Math.max(1, Math.floor(host.clientHeight));
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const ctx = canvas.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    return { ctx, w, h };
  }
  function norm(values) {
    const min = Math.min(...values), max = Math.max(...values), span = max - min || 1;
    return values.map(v => (v - min) / span);
  }
  function strokeSeries(ctx, values, x0, y0, pw, ph, color, width, alpha) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(x0, y0 - 1, pw, ph + 2);
    ctx.clip();
    ctx.globalAlpha = alpha == null ? 1 : alpha;
    ctx.strokeStyle = color;
    ctx.lineWidth = width || 1.5;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    const n = norm(values);
    ctx.beginPath();
    for (let i = 0; i < values.length; i++) {
      const x = x0 + (i / (values.length - 1)) * pw;
      const y = y0 + ph - n[i] * ph;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.stroke();
    ctx.restore();
  }
  function txt(ctx, text, x, y, color, size, align, weight, family) {
    ctx.fillStyle = color || '#667085';
    ctx.font = `${weight || 500} ${size || 10}px ${family || '"Bahnschrift", "Segoe UI", sans-serif'}`;
    ctx.textAlign = align || 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, x, y);
  }
  function roundRect(ctx, x, y, w, h, r) {
    const rr = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + rr, y);
    ctx.arcTo(x + w, y, x + w, y + h, rr);
    ctx.arcTo(x + w, y + h, x, y + h, rr);
    ctx.arcTo(x, y + h, x, y, rr);
    ctx.arcTo(x, y, x + w, y, rr);
    ctx.closePath();
  }

  function drawTimeline() {
    const canvas = document.getElementById('timelineCanvas');
    const c = setupCanvas(canvas); if (!c) return;
    const { ctx, w, h } = c;
    const x0 = 46, y0 = 12, x1 = w - 18, y1 = h - 26;
    const pw = x1 - x0, ph = y1 - y0;
    ctx.fillStyle = '#0E1116'; ctx.fillRect(0, 0, w, h);

    // Selected interval and session markers
    SESSION_MARKERS.forEach((m, i) => {
      const x = x0 + m.start * pw, ww = (m.end - m.start) * pw;
      ctx.fillStyle = m.active ? 'rgba(252,76,2,.13)' : i % 2 ? 'rgba(255,255,255,.025)' : 'rgba(255,255,255,.014)';
      ctx.fillRect(x, y0, ww, ph);
      if (m.active) {
        ctx.strokeStyle = 'rgba(252,76,2,.6)'; ctx.lineWidth = 1;
        ctx.strokeRect(x + .5, y0 + .5, ww - 1, ph - 1);
        txt(ctx, 'I3 · 302 W', x + 6, y0 + 11, '#FFB99E', 9, 'left', 600);
      }
    });

    // Grid and axes
    for (let g = 0; g <= 4; g++) {
      const y = y0 + ph * g / 4;
      ctx.beginPath(); ctx.moveTo(x0, y + .5); ctx.lineTo(x1, y + .5);
      ctx.strokeStyle = g === 4 ? '#2A323E' : '#1C232D'; ctx.lineWidth = 1; ctx.stroke();
    }
    ['高', '', '中', '', '低'].forEach((label, i) => { if (label) txt(ctx, label, x0 - 8, y0 + ph * i / 4, '#546071', 9, 'right'); });
    for (let i = 0; i <= 6; i++) {
      const x = x0 + pw * i / 6;
      ctx.beginPath(); ctx.moveTo(x + .5, y0); ctx.lineTo(x + .5, y1); ctx.strokeStyle = '#19202A'; ctx.stroke();
      txt(ctx, ['00:00','00:28','00:56','01:24','01:52','02:20','02:48'][i], x, h - 10, '#667085', 9, i === 0 ? 'left' : i === 6 ? 'right' : 'center');
    }

    // Terrain area + signals
    const alt = norm(TIMELINE.alt);
    ctx.beginPath(); ctx.moveTo(x0, y1);
    alt.forEach((v, i) => ctx.lineTo(x0 + i / (alt.length - 1) * pw, y0 + ph - v * ph));
    ctx.lineTo(x1, y1); ctx.closePath();
    ctx.fillStyle = 'rgba(139,92,246,.085)'; ctx.fill();
    if (!STATE.channelOff.has('alt')) strokeSeries(ctx, TIMELINE.alt, x0, y0, pw, ph, '#8B5CF6', 1.25, .6);
    if (!STATE.channelOff.has('hr')) strokeSeries(ctx, TIMELINE.hr, x0, y0, pw, ph, '#F87171', 1.35, .76);
    if (!STATE.channelOff.has('power')) strokeSeries(ctx, TIMELINE.power, x0, y0, pw, ph, '#FACC15', 1.7, .98);

    // Cursor
    const cx = x0 + pw * .578;
    ctx.beginPath(); ctx.moveTo(cx + .5, y0 - 3); ctx.lineTo(cx + .5, y1 + 4); ctx.strokeStyle = '#FC4C02'; ctx.lineWidth = 1.25; ctx.stroke();
    ctx.beginPath(); ctx.arc(cx, y0 + ph * .32, 3.2, 0, Math.PI * 2); ctx.fillStyle = '#FC4C02'; ctx.fill();
    roundRect(ctx, Math.min(cx + 7, x1 - 58), y0 + 5, 52, 18, 4); ctx.fillStyle = 'rgba(17,20,25,.94)'; ctx.fill();
    ctx.strokeStyle = 'rgba(252,76,2,.55)'; ctx.stroke();
    txt(ctx, '01:37:20', Math.min(cx + 33, x1 - 32), y0 + 14, '#FFD2BF', 9, 'center', 600);
  }

  function drawPdc() {
    const canvas = document.getElementById('pdcCanvas');
    const c = setupCanvas(canvas); if (!c) return;
    const { ctx, w, h } = c;
    const x0 = 48, y0 = 15, x1 = w - 18, y1 = h - 29;
    const pw = x1 - x0, ph = y1 - y0;
    ctx.fillStyle = '#0E1116'; ctx.fillRect(0, 0, w, h);
    const durs = [1, 5, 15, 60, 300, 1200, 3600];
    const labels = ['1s', '5s', '15s', '1m', '5m', '20m', '60m'];
    const pAt = sec => 78 + 612 * Math.pow(sec, -0.205);
    const pAtRef = sec => 72 + 582 * Math.pow(sec, -0.205);
    const yFor = p => y1 - (p - 80) / (700 - 80) * ph;
    for (let p = 100; p <= 700; p += 100) {
      const y = yFor(p);
      ctx.beginPath(); ctx.moveTo(x0, y + .5); ctx.lineTo(x1, y + .5); ctx.strokeStyle = '#1B222C'; ctx.lineWidth = 1; ctx.stroke();
      txt(ctx, String(p), x0 - 9, y, '#5F6B7B', 9, 'right');
    }
    for (let g = 0; g <= 6; g++) {
      const x = x0 + pw * g / 6;
      ctx.beginPath(); ctx.moveTo(x + .5, y0); ctx.lineTo(x + .5, y1); ctx.strokeStyle = '#171D26'; ctx.stroke();
      txt(ctx, labels[g], x, h - 10, '#667085', 9, g === 0 ? 'left' : g === 6 ? 'right' : 'center');
    }
    // 90-day reference
    ctx.save(); ctx.setLineDash([4, 4]); ctx.strokeStyle = 'rgba(96,165,250,.55)'; ctx.lineWidth = 1.3; ctx.beginPath();
    for (let i = 0; i <= 80; i++) {
      const u = i / 80, sec = Math.pow(3600, u), x = x0 + u * pw, y = yFor(pAtRef(sec));
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.stroke(); ctx.restore();
    // Current PDC fill and line
    const pts = [];
    for (let i = 0; i <= 100; i++) {
      const u = i / 100, sec = Math.pow(3600, u), x = x0 + u * pw, p = pAt(sec), y = yFor(Math.min(680, p));
      pts.push({ x, y, p, sec });
    }
    const grad = ctx.createLinearGradient(0, y0, 0, y1);
    grad.addColorStop(0, 'rgba(250,204,21,.22)'); grad.addColorStop(1, 'rgba(250,204,21,0)');
    ctx.beginPath(); ctx.moveTo(pts[0].x, y1); pts.forEach(p => ctx.lineTo(p.x, p.y)); ctx.lineTo(pts[pts.length - 1].x, y1); ctx.closePath(); ctx.fillStyle = grad; ctx.fill();
    ctx.beginPath(); pts.forEach((p, i) => i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)); ctx.strokeStyle = '#FACC15'; ctx.lineWidth = 2; ctx.lineJoin = 'round'; ctx.stroke();
    // Key points
    [5, 60, 300, 1200, 3600].forEach(sec => {
      const idx = Math.round(Math.log(sec) / Math.log(3600) * 100), q = pts[Math.max(0, Math.min(100, idx))], y = yFor(Math.min(680, pAt(sec)));
      ctx.beginPath(); ctx.arc(q.x, y, sec === 1200 ? 4.2 : 2.8, 0, Math.PI * 2); ctx.fillStyle = sec === 1200 ? '#FC4C02' : '#FACC15'; ctx.fill();
      ctx.strokeStyle = '#0E1116'; ctx.lineWidth = 2; ctx.stroke();
      if (sec === 1200) {
        roundRect(ctx, q.x + 8, y - 22, 83, 22, 5); ctx.fillStyle = 'rgba(17,20,25,.96)'; ctx.fill(); ctx.strokeStyle = 'rgba(252,76,2,.5)'; ctx.stroke();
        txt(ctx, '20m · 302 W', q.x + 14, y - 11, '#FFD0BD', 10, 'left', 650);
      }
    });
    // Small legend
    ctx.fillStyle = '#FACC15'; ctx.fillRect(x1 - 124, y0 + 2, 14, 2);
    txt(ctx, '当前活动', x1 - 104, y0 + 3, '#98A2B3', 9);
    ctx.strokeStyle = 'rgba(96,165,250,.65)'; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(x1 - 52, y0 + 3); ctx.lineTo(x1 - 39, y0 + 3); ctx.stroke(); ctx.setLineDash([]);
    txt(ctx, '90天', x1 - 35, y0 + 3, '#98A2B3', 9);
  }

  function drawIntervalCanvas() {
    const canvas = document.getElementById('intervalCanvas');
    const c = setupCanvas(canvas); if (!c) return;
    const { ctx, w, h } = c;
    const active = D.intervals.find(i => i.id === STATE.selectedInterval) || D.intervals[2];
    const x0 = 40, y0 = 18, x1 = w - 14, y1 = h - 21;
    const pw = x1 - x0, ph = y1 - y0;
    ctx.fillStyle = '#0E1116'; ctx.fillRect(0, 0, w, h);
    const minW = 70, maxW = 560;
    const yFor = p => y1 - (p - minW) / (maxW - minW) * ph;
    [150, 300, 450].forEach(p => {
      const y = yFor(p); ctx.beginPath(); ctx.moveTo(x0, y + .5); ctx.lineTo(x1, y + .5); ctx.strokeStyle = '#1B222C'; ctx.stroke();
      txt(ctx, p + 'W', x0 - 7, y, '#5E697A', 8.5, 'right');
    });
    const n = 150, vals = [];
    const base = active.power || 280;
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1);
      let v = base + Math.sin(t * Math.PI * 9) * 18 + Math.sin(t * Math.PI * 23) * 9 + (seed(i + 91) - .5) * 16;
      if (active.id === 'I3' && (t < .07 || t > .93)) v *= .68;
      vals.push(Math.max(90, Math.min(540, v)));
    }
    const grad = ctx.createLinearGradient(0, y0, 0, y1);
    grad.addColorStop(0, active.id === 'I3' ? 'rgba(252,76,2,.2)' : 'rgba(250,204,21,.16)'); grad.addColorStop(1, 'rgba(252,76,2,0)');
    ctx.beginPath(); ctx.moveTo(x0, y1); vals.forEach((v, i) => ctx.lineTo(x0 + i / (n - 1) * pw, yFor(v))); ctx.lineTo(x1, y1); ctx.closePath(); ctx.fillStyle = grad; ctx.fill();
    ctx.beginPath(); vals.forEach((v, i) => { const x = x0 + i / (n - 1) * pw, y = yFor(v); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }); ctx.strokeStyle = active.id === 'I3' ? '#FC4C02' : '#FACC15'; ctx.lineWidth = 1.8; ctx.lineJoin = 'round'; ctx.stroke();
    // Threshold and selection bracket
    const ty = yFor(282); ctx.save(); ctx.setLineDash([4, 3]); ctx.strokeStyle = 'rgba(250,204,21,.55)'; ctx.beginPath(); ctx.moveTo(x0, ty); ctx.lineTo(x1, ty); ctx.stroke(); ctx.restore();
    txt(ctx, '阈值 282 W', x1 - 4, ty - 7, '#D6B73C', 8.5, 'right');
    if (active.id === 'I3') {
      const sx0 = x0 + pw * .07, sx1 = x0 + pw * .93;
      ctx.fillStyle = 'rgba(252,76,2,.07)'; ctx.fillRect(sx0, y0, sx1 - sx0, ph);
      ctx.strokeStyle = 'rgba(252,76,2,.55)'; ctx.beginPath(); ctx.moveTo(sx0, y1 + 3); ctx.lineTo(sx0, y0); ctx.lineTo(sx1, y0); ctx.lineTo(sx1, y1 + 3); ctx.stroke();
      txt(ctx, active.id + ' · 高强度持续段', x0 + 5, y0 + 7, '#FFB99E', 9, 'left', 600);
    }
    txt(ctx, active.range.split('–')[0], x0, h - 9, '#667085', 8.5, 'left');
    txt(ctx, active.range.split('–')[1], x1, h - 9, '#667085', 8.5, 'right');
    txt(ctx, active.dur, (x0 + x1) / 2, h - 9, '#98A2B3', 9, 'center', 600);
  }

  function drawCompare() {
    const canvas = document.getElementById('compareCanvas');
    const c = setupCanvas(canvas); if (!c) return;
    const { ctx, w, h } = c;
    const x0 = 46, y0 = 14, x1 = w - 18, y1 = h - 25;
    const pw = x1 - x0, ph = y1 - y0;
    ctx.fillStyle = '#0E1116'; ctx.fillRect(0, 0, w, h);
    const minP = 60, maxP = 520;
    const yFor = p => y1 - (p - minP) / (maxP - minP) * ph;
    for (let i = 0; i <= 4; i++) {
      const p = 100 + i * 100, y = yFor(p);
      ctx.beginPath(); ctx.moveTo(x0, y + .5); ctx.lineTo(x1, y + .5); ctx.strokeStyle = '#1B222C'; ctx.stroke();
      txt(ctx, p + 'W', x0 - 8, y, '#5F6B7B', 9, 'right');
    }
    const distLabels = ['0', '10', '20', '30', '40', '50', '60', '70', '78.6 km'];
    for (let i = 0; i < distLabels.length; i++) {
      const x = x0 + pw * i / (distLabels.length - 1);
      ctx.beginPath(); ctx.moveTo(x + .5, y0); ctx.lineTo(x + .5, y1); ctx.strokeStyle = '#171D26'; ctx.stroke();
      txt(ctx, distLabels[i], x, h - 9, '#667085', 9, i === 0 ? 'left' : i === distLabels.length - 1 ? 'right' : 'center');
    }
    const n = 180, shift = STATE.compareAlign === 'time' ? .025 : 0;
    const a = [], b = [];
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1);
      const terrain = 178 + 48 * Math.sin(t * Math.PI * 13 + .5) + 30 * Math.sin(t * Math.PI * 27) + 26 * Math.max(0, Math.sin((t - .40) * Math.PI * 7));
      a.push(Math.max(92, Math.min(480, terrain + 22 + (seed(i + 9) - .5) * 22 + t * 8)));
      const tt = Math.max(0, Math.min(1, t - shift));
      const terrainB = 177 + 47 * Math.sin(tt * Math.PI * 13 + .58) + 29 * Math.sin(tt * Math.PI * 27) + 22 * Math.max(0, Math.sin((tt - .405) * Math.PI * 7));
      b.push(Math.max(88, Math.min(470, terrainB + (seed(i + 31) - .5) * 24 + tt * 3)));
    }
    // Difference fill
    ctx.beginPath();
    a.forEach((p, i) => { const x = x0 + i / (n - 1) * pw, y = yFor(p); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); });
    for (let i = n - 1; i >= 0; i--) ctx.lineTo(x0 + i / (n - 1) * pw, yFor(b[i]));
    ctx.closePath(); ctx.fillStyle = 'rgba(52,211,153,.09)'; ctx.fill();
    // Difference peak band
    const peakX0 = x0 + pw * .37, peakX1 = x0 + pw * .52;
    ctx.fillStyle = 'rgba(252,76,2,.075)'; ctx.fillRect(peakX0, y0, peakX1 - peakX0, ph);
    ctx.strokeStyle = 'rgba(252,76,2,.35)'; ctx.setLineDash([3, 3]); ctx.strokeRect(peakX0 + .5, y0 + .5, peakX1 - peakX0 - 1, ph - 1); ctx.setLineDash([]);
    // B curve dashed, A solid
    ctx.save(); ctx.setLineDash([6, 4]); ctx.strokeStyle = '#60A5FA'; ctx.lineWidth = 1.45; ctx.globalAlpha = .8; ctx.beginPath();
    b.forEach((p, i) => { const x = x0 + i / (n - 1) * pw, y = yFor(p); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }); ctx.stroke(); ctx.restore();
    ctx.beginPath(); a.forEach((p, i) => { const x = x0 + i / (n - 1) * pw, y = yFor(p); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }); ctx.strokeStyle = '#FC4C02'; ctx.lineWidth = 2.1; ctx.lineJoin = 'round'; ctx.stroke();
    // Peak annotation
    let peak = 0, peakDelta = 0;
    for (let i = 0; i < n; i++) { const d = a[i] - b[i]; if (d > peakDelta) { peakDelta = d; peak = i; } }
    const px = x0 + peak / (n - 1) * pw, py = yFor(a[peak]);
    ctx.beginPath(); ctx.arc(px, py, 3.6, 0, Math.PI * 2); ctx.fillStyle = '#FC4C02'; ctx.fill();
    roundRect(ctx, Math.min(px + 8, x1 - 104), Math.max(y0 + 4, py - 26), 98, 21, 5); ctx.fillStyle = 'rgba(17,20,25,.95)'; ctx.fill(); ctx.strokeStyle = 'rgba(252,76,2,.5)'; ctx.stroke();
    txt(ctx, '差异峰值 +52 W', Math.min(px + 15, x1 - 97), Math.max(y0 + 14.5, py - 15.5), '#FFD0BD', 9, 'left', 600);
  }

  let toastTimer = 0;
  let resizeObserver = null;
  const MAP_METRICS = {
    speed: { label: '速度', range: '9.8–42.4 km/h', colors: ['#38BDF8', '#34D399', '#FACC15', '#FB923C'], offsets: ['0%', '36%', '68%', '100%'] },
    power: { label: '功率', range: '75–382 W', colors: ['#60A5FA', '#34D399', '#FACC15', '#F87171'], offsets: ['0%', '36%', '68%', '100%'] },
    hr: { label: '心率', range: '112–176 bpm', colors: ['#64748B', '#38BDF8', '#34D399', '#FACC15', '#F87171'], offsets: ['0%', '25%', '50%', '75%', '100%'] },
    alt: { label: '海拔', range: '128–604 m', colors: ['#34D399', '#A3E635', '#FACC15', '#FB923C', '#F87171'], offsets: ['0%', '25%', '50%', '75%', '100%'] }
  };
  function updateMapLegend() {
    const m = MAP_METRICS[STATE.mapMetric] || MAP_METRICS.speed;
    const label = document.getElementById('mapLegendLabel');
    const range = document.getElementById('mapLegendRange');
    const grad = document.getElementById('mapLegendGradient');
    if (label) label.textContent = m.label;
    if (range) range.textContent = m.range;
    if (grad) grad.style.background = `linear-gradient(90deg, ${m.colors.join(', ')})`;
    const stops = document.querySelectorAll('#mapOverview-routeGradient stop');
    stops.forEach((stop, i) => {
      if (m.colors[i]) { stop.setAttribute('stop-color', m.colors[i]); stop.setAttribute('offset', m.offsets[i]); }
    });
  }
  function drawAll() {
    if (STATE.screen === 'overview') drawTimeline();
    if (STATE.screen === 'analysis') { drawPdc(); drawIntervalCanvas(); }
    if (STATE.screen === 'compare') drawCompare();
  }
  function render() {
    const app = document.getElementById('app');
    if (!app) return;
    app.innerHTML = `<div class="app-shell">
      ${projectBin()}
      <main class="workspace">
        ${topbar()}
        <div class="workspace-view">
          ${overviewHTML()}
          ${analysisHTML()}
          ${compareHTML()}
          ${dataHTML()}
        </div>
      </main>
      <aside class="inspector">${inspectorHTML()}</aside>
    </div><div class="toast" id="toast" role="status" aria-live="polite"></div>`;
    updateMapLegend();
    if (resizeObserver) resizeObserver.disconnect();
    if (window.ResizeObserver) {
      resizeObserver = new ResizeObserver(() => requestAnimationFrame(drawAll));
      const host = app.querySelector('.workspace-view');
      if (host) resizeObserver.observe(host);
    }
    requestAnimationFrame(drawAll);
  }
  function setScreen(screen) {
    if (!['overview', 'analysis', 'compare', 'data'].includes(screen)) return;
    STATE.screen = screen;
    render();
  }
  function showToast(text) {
    const t = document.getElementById('toast');
    if (!t) return;
    t.textContent = text;
    t.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.remove('show'), 1800);
  }
  function handleClick(e) {
    const target = e.target.closest('[data-screen],[data-open-interval],[data-activity],[data-interval],[data-interval-row],[data-toggle-channel],[data-map-metric],[data-zone-mode],[data-compare-align],[data-add-layer],[data-action],[data-message],[data-field],.bin-tab,.pdc-panel .seg button');
    if (!target) return;
    if (target.dataset.screen) { setScreen(target.dataset.screen); return; }
    if (target.dataset.openInterval) {
      STATE.selectedInterval = target.dataset.openInterval;
      setScreen('analysis');
      showToast(`已定位 ${target.dataset.openInterval} · 时间轴与地图已同步`);
      return;
    }
    if (target.dataset.activity) {
      const a = D.activities.find(x => x.id === target.dataset.activity);
      if (a) {
        STATE.selectedActivity = a.id;
        D.selected.name = a.name;
        D.selected.date = a.date;
        render(); showToast(`已切换到「${a.short}」`);
      }
      return;
    }
    if (target.dataset.interval || target.dataset.intervalRow) {
      const id = target.dataset.interval || target.dataset.intervalRow;
      STATE.selectedInterval = id;
      render(); showToast(`已选择区间 ${id}`);
      return;
    }
    if (target.dataset.toggleChannel) {
      const id = target.dataset.toggleChannel;
      if (STATE.channelOff.has(id)) { STATE.channelOff.delete(id); showToast('通道已显示在图层与时间轴'); }
      else { STATE.channelOff.add(id); showToast('通道已隐藏 · 原始数据仍保留'); }
      render(); return;
    }
    if (target.dataset.mapMetric) {
      STATE.mapMetric = target.dataset.mapMetric;
      render(); showToast(`地图着色已切换为${MAP_METRICS[STATE.mapMetric].label}`);
      return;
    }
    if (target.dataset.zoneMode) {
      STATE.zoneMode = target.dataset.zoneMode;
      render(); showToast(STATE.zoneMode === 'power' ? '显示功率区间分布' : '显示心率区间分布');
      return;
    }
    if (target.dataset.compareAlign) {
      STATE.compareAlign = target.dataset.compareAlign;
      render(); showToast(STATE.compareAlign === 'distance' ? '已按共享距离对齐' : '已按移动耗时对齐');
      return;
    }
    if (target.dataset.addLayer) {
      const id = target.dataset.addLayer;
      STATE.channelOff.delete(id);
      render(); showToast(`${id} 已加入时间轴图层`);
      return;
    }
    if (target.classList.contains('bin-tab')) {
      document.querySelectorAll('.bin-tab').forEach(b => b.classList.toggle('active', b === target));
      return;
    }
    if (target.closest('.pdc-panel .seg') && target.tagName === 'BUTTON') {
      document.querySelectorAll('.pdc-panel .seg button').forEach(b => b.classList.toggle('active', b === target));
      STATE.pdcMode = target === target.parentElement.children[0] ? 'activity' : '90days';
      drawPdc(); showToast(STATE.pdcMode === 'activity' ? 'PDC：当前活动' : 'PDC：近 90 天参照');
      return;
    }
    if (target.dataset.message) {
      document.querySelectorAll('.message-item').forEach(x => x.classList.toggle('active', x === target));
      showToast(`消息定义：${target.dataset.message}`);
      return;
    }
    if (target.dataset.field) {
      document.querySelectorAll('.registry-table tbody tr').forEach(x => x.classList.toggle('selected', x === target));
      showToast(`字段：${target.dataset.field}`);
      return;
    }
    const action = target.dataset.action;
    if (!action) return;
    if (action === 'import') showToast('已打开本地 FIT 文件选择 · 原文件只读');
    else if (action === 'export') showToast('导出面板：FIT / CSV / PNG · 派生文件另存');
    else if (action === 'lang') showToast('English UI preview · bilingual language pack ready');
    else if (action === 'detect') showToast('已按当前规则重新检测 6 个区间 · 置信度 ≥ 81%');
    else if (action === 'zoom-in' || action === 'zoom-out' || action === 'fit-map') showToast('地图视图已更新 · 双击时间轴可复位光标');
    else if (action === 'compare-focus') {
      if (STATE.screen !== 'compare') setScreen('compare');
      showToast('已定位差异片段 I3 · 本次快 18 秒');
    } else if (action === 'locate') showToast('已定位到 01:37:20 · 第 5,842 条记录');
  }

  document.addEventListener('click', handleClick);
  document.addEventListener('input', e => {
    if (e.target.id !== 'binSearch') return;
    const q = e.target.value.trim().toLowerCase();
    STATE.search = q;
    document.querySelectorAll('#activityList .activity-item').forEach(item => {
      item.style.display = item.textContent.toLowerCase().includes(q) ? '' : 'none';
    });
  });
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape') {
      const t = document.getElementById('toast'); if (t) t.classList.remove('show');
      return;
    }
    if (e.target && /INPUT|TEXTAREA|SELECT/.test(e.target.tagName)) return;
    const map = { '1': 'overview', '2': 'analysis', '3': 'compare', '4': 'data' };
    if (map[e.key] && !e.ctrlKey && !e.metaKey && !e.altKey) setScreen(map[e.key]);
  });
  document.addEventListener('dblclick', e => {
    if (e.target.closest('.timeline-wrap')) showToast('时间轴与地图光标已复位至 01:37:20');
  });
  document.addEventListener('dragover', e => {
    const zone = e.target.closest('.import-zone');
    if (!zone) return;
    e.preventDefault(); zone.classList.add('drop-active');
  });
  document.addEventListener('dragleave', e => {
    const zone = e.target.closest('.import-zone'); if (zone) zone.classList.remove('drop-active');
  });
  document.addEventListener('drop', e => {
    const zone = e.target.closest('.import-zone');
    if (!zone) return;
    e.preventDefault(); zone.classList.remove('drop-active');
    const file = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
    showToast(file ? `已读取 ${file.name} · 本地处理，原文件只读` : '已读取拖入的 FIT 文件 · 本地处理，原文件只读');
  });
  window.addEventListener('resize', () => requestAnimationFrame(drawAll));

  const initial = new URLSearchParams(location.search).get('screen');
  if (['overview', 'analysis', 'compare', 'data'].includes(initial)) STATE.screen = initial;
  render();
  requestAnimationFrame(() => {
    drawAll();
    window.__FITBOX_READY__ = true;
  });
})();
