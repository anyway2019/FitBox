(function () {
  const activities = [
    { id: 'a1', sport: 'bike', name: '莫干山耐力骑', short: '莫干山耐力骑', date: '12月12日 · 08:42', distance: '78.6 km', duration: '2:48:20', status: 'ready', selected: true },
    { id: 'a2', sport: 'run', name: '晨间恢复跑', short: '晨间恢复跑', date: '12月14日 · 06:18', distance: '8.2 km', duration: '46:12', status: 'ready' },
    { id: 'a3', sport: 'bike', name: '莫干山耐力骑 · 11月29日', short: '莫干山 11·29', date: '11月29日 · 08:10', distance: '79.1 km', duration: '2:51:00', status: 'ready' },
    { id: 'a4', sport: 'bike', name: 'Zwift FTP 测试', short: 'Zwift FTP 测试', date: '11月21日 · 20:04', distance: '25.4 km', duration: '40:02', status: 'ready' },
    { id: 'a5', sport: 'bike', name: '千岛湖环湖', short: '千岛湖环湖', date: '11月08日 · 09:02', distance: '104.3 km', duration: '3:44:18', status: 'ready' },
    { id: 'a6', sport: 'tri', name: '铁三训练 · 多 Session', short: '铁三训练', date: '10月27日 · 07:30', distance: '41.8 km', duration: '1:52:44', status: 'warn' },
    { id: 'a7', sport: 'run', name: '越野 · 九溪十八涧', short: '九溪越野', date: '10月19日 · 07:12', distance: '16.4 km', duration: '1:38:05', status: 'ready' }
  ];

  const channels = [
    { id: 'power', name: '功率', unit: 'W', color: '#FACC15', coverage: 100, group: 'core', visible: true, value: '204' },
    { id: 'hr', name: '心率', unit: 'bpm', color: '#F87171', coverage: 100, group: 'core', visible: true, value: '151' },
    { id: 'alt', name: '海拔', unit: 'm', color: '#8B5CF6', coverage: 100, group: 'core', visible: true, value: '412' },
    { id: 'speed', name: '速度', unit: 'km/h', color: '#38BDF8', coverage: 100, group: 'core', visible: true, value: '28.6' },
    { id: 'cadence', name: '踏频', unit: 'rpm', color: '#34D399', coverage: 99, group: 'sensor', visible: true, value: '86' },
    { id: 'temp', name: '温度', unit: '°C', color: '#FB923C', coverage: 97, group: 'sensor', visible: false, value: '24' },
    { id: 'respiration', name: '呼吸率', unit: 'brpm', color: '#A78BFA', coverage: 91, group: 'sensor', visible: false, value: '32', developer: true },
    { id: 'lr_balance', name: '左右平衡', unit: '% L', color: '#C084FC', coverage: 84, group: 'dev', visible: false, value: '49.6', developer: true },
    { id: 'torque', name: '扭矩效率', unit: '%', color: '#F472B6', coverage: 84, group: 'dev', visible: false, value: '73.4', developer: true }
  ];

  const intervals = [
    { id: 'I1', label: '热身进入', range: '00:08–00:18', start: 0.05, end: 0.11, dur: '10:00', dist: '4.7 km', power: 162, np: 166, hr: 132, cadence: 84, ifv: '0.69', conf: 86, type: 'power', color: '#60A5FA' },
    { id: 'I2', label: '耐力巡航', range: '00:22–00:41', start: 0.14, end: 0.24, dur: '19:24', dist: '8.9 km', power: 206, np: 210, hr: 145, cadence: 87, ifv: '0.88', conf: 92, type: 'power', color: '#34D399' },
    { id: 'I3', label: '阈值发力', range: '01:08–01:42', start: 0.40, end: 0.58, dur: '20:00', dist: '9.4 km', power: 302, np: 300, hr: 169, cadence: 91, ifv: '1.29', conf: 94, type: 'power', color: '#FACC15', featured: true },
    { id: 'I4', label: '恢复', range: '01:42–01:46', start: 0.58, end: 0.63, dur: '4:02', dist: '1.3 km', power: 112, np: 121, hr: 142, cadence: 77, ifv: '0.48', conf: 81, type: 'power', color: '#64748B' },
    { id: 'I5', label: '第二阈值段', range: '02:03–02:18', start: 0.72, end: 0.81, dur: '15:00', dist: '6.9 km', power: 287, np: 286, hr: 171, cadence: 89, ifv: '1.23', conf: 91, type: 'power', color: '#FACC15' },
    { id: 'I6', label: '终点冲刺', range: '02:38–02:40', start: 0.94, end: 0.97, dur: '1:48', dist: '0.9 km', power: 511, np: 486, hr: 176, cadence: 98, ifv: '2.18', conf: 89, type: 'power', color: '#F87171' }
  ];

  const fields = [
    { name: 'timestamp', source: 'native', type: 'date_time', unit: 'UTC', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'position_lat', source: 'native', type: 'sint32', unit: 'semicircles', coverage: 98.1, samples: 8871, interval: '1.03s', render: '地图' },
    { name: 'position_long', source: 'native', type: 'sint32', unit: 'semicircles', coverage: 98.1, samples: 8871, interval: '1.03s', render: '地图' },
    { name: 'distance', source: 'native', type: 'uint32', unit: 'm', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'enhanced_speed', source: 'native', type: 'uint32', unit: 'm/s', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'enhanced_altitude', source: 'native', type: 'uint32', unit: 'm', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'heart_rate', source: 'native', type: 'uint8', unit: 'bpm', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'power', source: 'native', type: 'uint16', unit: 'W', coverage: 100, samples: 9042, interval: '1.01s', render: '时间轴' },
    { name: 'cadence', source: 'native', type: 'uint8', unit: 'rpm', coverage: 99.3, samples: 8979, interval: '1.02s', render: '时间轴' },
    { name: 'temperature', source: 'native', type: 'sint8', unit: '°C', coverage: 97.2, samples: 8789, interval: '1.04s', render: '时间轴' },
    { name: 'respiration_rate', source: 'developer', type: 'uint16', unit: 'br/min', coverage: 91.4, samples: 8265, interval: '1.10s', render: '时间轴', developer: 'Garmin Varia / CIQ' },
    { name: 'left_right_balance', source: 'developer', type: 'uint8', unit: '% left', coverage: 84.0, samples: 7594, interval: '1.20s', render: '时间轴', developer: 'Connect IQ Power Field', selected: true },
    { name: 'left_torque_effectiveness', source: 'developer', type: 'uint8', unit: '%', coverage: 84.0, samples: 7594, interval: '1.20s', render: '时间轴', developer: 'Connect IQ Power Field' },
    { name: 'right_torque_effectiveness', source: 'developer', type: 'uint8', unit: '%', coverage: 84.0, samples: 7594, interval: '1.20s', render: '时间轴', developer: 'Connect IQ Power Field' },
    { name: 'rr_interval', source: 'hrv', type: 'uint16', unit: 'ms', coverage: 78.5, samples: 6120, interval: 'irregular', render: 'HRV 专用' }
  ];

  const messages = [
    { name: 'file_id', count: 1, icon: 'file' },
    { name: 'activity', count: 1, icon: 'spark' },
    { name: 'session', count: 2, icon: 'layers' },
    { name: 'lap', count: 6, icon: 'rows' },
    { name: 'record', count: 9042, icon: 'activity', active: true },
    { name: 'event', count: 48, icon: 'flag' },
    { name: 'device_info', count: 4, icon: 'cpu' },
    { name: 'hrv', count: 847, icon: 'wave' },
    { name: 'climb_pro', count: 3, icon: 'mountain' },
    { name: 'developer field', count: 7, icon: 'code', badge: 'DEV' }
  ];

  const compareSummary = [
    { label: '距离', a: '78.6 km', b: '79.1 km', delta: '−0.5 km', pct: '−0.6%', tone: 'neutral' },
    { label: '移动时间', a: '2:48:20', b: '2:51:00', delta: '−2:40', pct: '−1.6%', tone: 'good' },
    { label: '累计爬升', a: '1,184 m', b: '1,192 m', delta: '−8 m', pct: '−0.7%', tone: 'neutral' },
    { label: '标准化功率', a: '192 W', b: '187 W', delta: '+5 W', pct: '+2.7%', tone: 'good' },
    { label: 'TSS', a: '188', b: '184', delta: '+4', pct: '+2.2%', tone: 'neutral' },
    { label: '平均心率', a: '148 bpm', b: '146 bpm', delta: '+2 bpm', pct: '+1.4%', tone: 'warn' }
  ];

  const qualityChecks = [
    { label: 'GPS 覆盖', value: '98.1%', status: 'good' },
    { label: '采样连续性', value: '99.4%', status: 'good' },
    { label: '功率尖峰', value: '1 处', status: 'warn' },
    { label: '字段覆盖', value: '92.6%', status: 'good' }
  ];

  window.FITBOX_DATA = {
    activities, channels, intervals, fields, messages, compareSummary, qualityChecks,
    selected: {
      name: '莫干山耐力骑', sport: '公路骑行', date: '2026-12-12 08:42', device: 'Garmin Edge 1050',
      metrics: [
        { label: '距离', value: '78.6', unit: 'km', source: 'file' },
        { label: '移动时间', value: '2:48:20', unit: '', source: 'derived' },
        { label: '累计爬升', value: '1,184', unit: 'm', source: 'file' },
        { label: '标准化功率', value: '192', unit: 'W', source: 'estimate' },
        { label: '平均心率', value: '148', unit: 'bpm', source: 'file' },
        { label: '热量', value: '1,940', unit: 'kcal', source: 'file' }
      ],
      subMetrics: [ { label: 'IF', value: '0.82' }, { label: 'TSS', value: '188' }, { label: '均温', value: '24°C' }, { label: '踏频', value: '86 rpm' } ]
    }
  };
})();
