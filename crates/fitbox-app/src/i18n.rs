use fitbox_core::channels::{ChannelDescriptor, ChannelSource};
use fitbox_core::compare::{Alignment, CompareChannel};
use fitbox_core::intervals::IntervalSource;
use fitbox_core::model::Sport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Chinese,
    English,
}

impl Default for Language {
    fn default() -> Self {
        Self::Chinese
    }
}

impl Language {
    pub fn toggle(self) -> Self {
        match self {
            Self::Chinese => Self::English,
            Self::English => Self::Chinese,
        }
    }

    pub fn switch_label(self) -> &'static str {
        match self {
            Self::Chinese => "EN",
            Self::English => "中文",
        }
    }
}

pub fn tr(language: Language, chinese: &'static str, english: &'static str) -> &'static str {
    match language {
        Language::Chinese => chinese,
        Language::English => english,
    }
}

pub fn tab_label(language: Language, index: usize) -> &'static str {
    match index {
        0 => tr(language, "概览", "Overview"),
        1 => tr(language, "分析", "Analysis"),
        2 => tr(language, "对比", "Compare"),
        3 => tr(language, "地图", "Map"),
        4 => tr(language, "分圈", "Laps"),
        5 => tr(language, "区间", "Zones"),
        6 => tr(language, "数据", "Data"),
        _ => "",
    }
}

pub fn sport_label(language: Language, sport: Sport) -> &'static str {
    match (language, sport) {
        (Language::Chinese, Sport::Running) => "跑步",
        (Language::Chinese, Sport::Cycling) => "骑行",
        (Language::Chinese, Sport::Swimming) => "游泳",
        (Language::Chinese, Sport::Walking) => "步行",
        (Language::Chinese, Sport::Hiking) => "徒步",
        (Language::Chinese, Sport::Rowing) => "划船",
        (Language::Chinese, Sport::Training) => "训练",
        (Language::Chinese, Sport::Other) => "其他",
        (Language::English, Sport::Running) => "Run",
        (Language::English, Sport::Cycling) => "Ride",
        (Language::English, Sport::Swimming) => "Swim",
        (Language::English, Sport::Walking) => "Walk",
        (Language::English, Sport::Hiking) => "Hike",
        (Language::English, Sport::Rowing) => "Row",
        (Language::English, Sport::Training) => "Training",
        (Language::English, Sport::Other) => "Other",
    }
}

pub fn series_label(language: Language, id: &str) -> String {
    match id {
        "altitude" => tr(language, "海拔", "Altitude").to_string(),
        "speed" => tr(language, "速度", "Speed").to_string(),
        "power" => tr(language, "功率", "Power").to_string(),
        "heart_rate" => tr(language, "心率", "Heart rate").to_string(),
        "cadence" => tr(language, "踏频", "Cadence").to_string(),
        "temperature" => tr(language, "温度", "Temperature").to_string(),
        "grade" => tr(language, "坡度", "Grade").to_string(),
        "hrv:rr" => tr(language, "HRV RR 间期", "HRV RR intervals").to_string(),
        _ if id.starts_with("derived:") => id["derived:".len()..].to_string(),
        _ if id.starts_with("dev:") => {
            let rest = id.strip_prefix("dev:").unwrap_or(id);
            let parts: Vec<&str> = rest.splitn(3, ':').collect();
            match parts.as_slice() {
                // Current id shape: dev:<developer_data_index>:<field_definition_number>:<name>
                [index, number, name]
                    if index.parse::<u8>().is_ok() && number.parse::<u8>().is_ok() =>
                {
                    (*name).to_string()
                }
                // Compatibility with pre-foundation ids: dev:<index>:<name>
                [_, name, ..] => (*name).to_string(),
                _ => rest.to_string(),
            }
        }
        _ => id.to_string(),
    }
}

pub fn map_metric_label(language: Language, index: usize) -> &'static str {
    match index {
        0 => tr(language, "速度", "Speed"),
        1 => tr(language, "功率", "Power"),
        2 => tr(language, "心率", "Heart rate"),
        3 => tr(language, "海拔", "Altitude"),
        _ => "",
    }
}

pub fn power_zone_name(language: Language, index: usize) -> &'static str {
    match index {
        1 => tr(language, "恢复", "Recovery"),
        2 => tr(language, "耐力", "Endurance"),
        3 => tr(language, "节奏", "Tempo"),
        4 => tr(language, "乳酸阈值", "Threshold"),
        5 => tr(language, "VO2max", "VO2max"),
        6 => tr(language, "无氧", "Anaerobic"),
        7 => tr(language, "神经肌肉", "Neuromuscular"),
        _ => "",
    }
}

pub fn heart_rate_zone_name(language: Language, index: usize) -> &'static str {
    match index {
        1 => tr(language, "热身", "Warm up"),
        2 => tr(language, "燃脂", "Fat burn"),
        3 => tr(language, "有氧", "Aerobic"),
        4 => tr(language, "阈值", "Threshold"),
        5 => tr(language, "最大摄氧", "Maximum"),
        _ => "",
    }
}
pub fn channel_source_label(language: Language, source: ChannelSource) -> &'static str {
    match source {
        ChannelSource::Native => tr(language, "原生", "Native"),
        ChannelSource::Strava => "Strava",
        ChannelSource::Developer => tr(language, "开发者", "Developer"),
        ChannelSource::Hrv => "HRV",
        ChannelSource::Derived => tr(language, "推导", "Derived"),
        ChannelSource::Estimated => tr(language, "估算", "Estimated"),
    }
}

pub fn channel_name(language: Language, channel: &ChannelDescriptor) -> String {
    match channel.id.as_str() {
        "distance" => tr(language, "距离", "Distance").to_string(),
        "speed" => tr(language, "速度", "Speed").to_string(),
        "altitude" => tr(language, "海拔", "Altitude").to_string(),
        "heart_rate" => tr(language, "心率", "Heart rate").to_string(),
        "power" => tr(language, "功率", "Power").to_string(),
        "cadence" => tr(language, "踏频", "Cadence").to_string(),
        "temperature" => tr(language, "温度", "Temperature").to_string(),
        "grade" => tr(language, "坡度", "Grade").to_string(),
        "hrv:rr" => tr(language, "HRV RR 间期", "HRV RR intervals").to_string(),
        _ => channel.name.clone(),
    }
}

pub fn interval_source_label(language: Language, source: IntervalSource) -> &'static str {
    match source {
        IntervalSource::Power => tr(language, "功率阈值", "Power threshold"),
        IntervalSource::HeartRate => tr(language, "心率回退", "Heart-rate fallback"),
        IntervalSource::Manual => tr(language, "手动校正", "Manual override"),
    }
}

pub fn health_issue_label(language: Language, code: &str) -> &'static str {
    match code {
        "no_records" => tr(language, "没有 record 样本", "No record samples"),
        "low_coverage" => tr(language, "通道覆盖率偏低", "Low channel coverage"),
        "sampling_gaps" => tr(language, "采样间隔不连续", "Irregular sampling gaps"),
        "power_spikes" => tr(language, "功率异常尖峰", "Power spikes"),
        "gps_jumps" => tr(language, "GPS 轨迹跳点", "GPS jumps"),
        _ => "",
    }
}

pub fn evidence_label(language: Language, code: &str) -> &'static str {
    match code {
        "sustained_duration" => tr(language, "持续时长达到阈值", "Sustained duration"),
        "high_power_coverage" => tr(language, "功率覆盖率高", "High power coverage"),
        "above_ftp" => tr(language, "平均功率高于 FTP", "Average above FTP"),
        "normalized_power_available" => {
            tr(language, "标准化功率可用", "Normalized power available")
        }
        "high_hr_coverage" => tr(language, "心率覆盖率高", "High HR coverage"),
        "heart_rate_fallback" => tr(language, "无功率时的回退证据", "No-power fallback"),
        "manual_override" => tr(language, "用户手动校正", "Manual override"),
        _ => "",
    }
}

pub fn compare_alignment_label(language: Language, alignment: Alignment) -> &'static str {
    match alignment {
        Alignment::ElapsedTime => tr(language, "按耗时", "By time"),
        Alignment::Distance => tr(language, "按距离", "By distance"),
    }
}

pub fn compare_channel_label(language: Language, channel: CompareChannel) -> &'static str {
    match channel {
        CompareChannel::Speed => tr(language, "速度", "Speed"),
        CompareChannel::Power => tr(language, "功率", "Power"),
        CompareChannel::HeartRate => tr(language, "心率", "Heart rate"),
        CompareChannel::Altitude => tr(language, "海拔", "Altitude"),
    }
}

pub fn compare_channel_unit(language: Language, channel: CompareChannel) -> &'static str {
    match channel {
        CompareChannel::Speed => "km/h",
        CompareChannel::Power => "W",
        CompareChannel::HeartRate => "bpm",
        CompareChannel::Altitude => tr(language, "m", "m"),
    }
}

pub fn compare_metric_label(language: Language, key: &str) -> &'static str {
    match key {
        "distance" => tr(language, "距离", "Distance"),
        "moving_time" => tr(language, "移动时间", "Moving time"),
        "avg_speed" => tr(language, "平均速度", "Avg speed"),
        "avg_power" => tr(language, "平均功率", "Avg power"),
        "normalized_power" => tr(language, "标准化功率", "Normalized power"),
        "avg_heart_rate" => tr(language, "平均心率", "Avg heart rate"),
        "ascent" => tr(language, "累计爬升", "Ascent"),
        "intensity_factor" => tr(language, "强度系数", "Intensity factor"),
        "tss" => tr(language, "训练负荷", "Training load"),
        _ => "",
    }
}
