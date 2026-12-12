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
        2 => tr(language, "地图", "Map"),
        3 => tr(language, "分圈", "Laps"),
        4 => tr(language, "区间", "Zones"),
        5 => tr(language, "数据", "Data"),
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

pub fn series_label(language: Language, id: &str) -> &'static str {
    match id {
        "altitude" => tr(language, "海拔", "Altitude"),
        "speed" => tr(language, "速度", "Speed"),
        "power" => tr(language, "功率", "Power"),
        "heart_rate" => tr(language, "心率", "Heart rate"),
        "cadence" => tr(language, "踏频", "Cadence"),
        "temperature" => tr(language, "温度", "Temperature"),
        "grade" => tr(language, "坡度", "Grade"),
        _ => "",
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