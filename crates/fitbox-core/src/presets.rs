//! Workspace layouts and portable local field and workout presets.
mod files;
pub use files::{
    load_default_fields, load_fields, load_workout, save_default_fields, save_fields, save_workout,
    PresetError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspacePreset {
    Overview,
    Analyze,
    Compare,
    Report,
}

impl WorkspacePreset {
    pub const ALL: [WorkspacePreset; 4] = [
        WorkspacePreset::Overview,
        WorkspacePreset::Analyze,
        WorkspacePreset::Compare,
        WorkspacePreset::Report,
    ];

    pub fn code(self) -> &'static str {
        match self {
            WorkspacePreset::Overview => "overview",
            WorkspacePreset::Analyze => "analyze",
            WorkspacePreset::Compare => "compare",
            WorkspacePreset::Report => "report",
        }
    }

    pub fn tab_index(self) -> usize {
        match self {
            WorkspacePreset::Overview => 0,
            WorkspacePreset::Analyze => 1,
            WorkspacePreset::Compare => 2,
            WorkspacePreset::Report => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutPreset {
    pub preset: WorkspacePreset,
    pub tab_index: usize,
    pub visible_panels: Vec<&'static str>,
}

pub fn layout_presets() -> Vec<LayoutPreset> {
    WorkspacePreset::ALL
        .into_iter()
        .map(|preset| LayoutPreset {
            tab_index: preset.tab_index(),
            visible_panels: match preset {
                WorkspacePreset::Overview => vec!["map", "summary", "timeline"],
                WorkspacePreset::Analyze => vec!["intervals", "power_curve", "zones"],
                WorkspacePreset::Compare => vec!["compare_curves", "deltas", "map"],
                WorkspacePreset::Report => vec!["summary", "insights", "export"],
            },
            preset,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cover_primary_workspaces() {
        let presets = layout_presets();

        assert_eq!(presets.len(), 4);
        assert_eq!(presets[0].preset, WorkspacePreset::Overview);
        assert_eq!(presets[3].preset, WorkspacePreset::Report);
        assert_eq!(presets[3].tab_index, 0);
    }

    #[test]
    fn report_preset_keeps_export_visible() {
        let presets = layout_presets();
        let report = presets
            .iter()
            .find(|preset| preset.preset == WorkspacePreset::Report)
            .expect("report preset");

        assert!(report.visible_panels.contains(&"export"));
    }
}
