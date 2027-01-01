//! Local preset commands shared by Analysis and Workout review.
use super::*;
use crate::i18n::tr;
use fitbox_core::{
    presets::{self, PresetError},
    Formula, IntervalTemplate,
};

pub(super) enum Notice {
    Applied,
    Saved,
    DefaultOn,
    DefaultOff,
    DefaultError,
    Failed(PresetError),
}

impl Notice {
    pub(super) fn label(&self, lang: Language) -> &'static str {
        match self {
            Self::Applied => tr(lang, "已应用预设", "Preset applied"),
            Self::Saved => tr(lang, "已另存 JSON 预设", "JSON preset saved"),
            Self::DefaultOn => tr(
                lang,
                "新打开的活动将自动应用这组字段。",
                "Newly opened activities will use these fields.",
            ),
            Self::DefaultOff => tr(
                lang,
                "已停用自动应用。当前活动保留原有字段。",
                "Defaults off. Open activities keep their fields.",
            ),
            Self::DefaultError => tr(
                lang,
                "无法读取或保存默认字段，请检查活动库旁的 .fields.json 文件。",
                "Check the .fields.json file beside the library. Cannot read or save defaults.",
            ),
            Self::Failed(PresetError::Invalid) => tr(
                lang,
                "格式或版本无效，或预设超过 64 KiB。",
                "Invalid preset format or version, or larger than 64 KiB.",
            ),
            Self::Failed(PresetError::Io(_)) => tr(
                lang,
                "文件读写失败。另存时请使用新文件名。",
                "Cannot read or save. Use a new filename when saving.",
            ),
            Self::Failed(PresetError::Workout) => tr(
                lang,
                "检查步骤名称、时长、重复次数与目标范围。",
                "Check step names, duration, repeats and target ranges.",
            ),
            Self::Failed(PresetError::Formula(e)) => super::fields::error_label(lang, *e),
        }
    }
}

pub(super) enum Action {
    OpenFields,
    SaveFields(Vec<Formula>),
    OpenWorkout,
    SaveWorkout(IntervalTemplate),
}

enum Outcome {
    Saved,
    Fields(Vec<Formula>),
    Workout(IntervalTemplate),
}

impl Action {
    fn pick(self, lang: Language) -> Option<Result<Outcome, PresetError>> {
        let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        let path = match self {
            Self::OpenFields | Self::OpenWorkout => dialog
                .set_title(tr(lang, "打开预设", "Open preset"))
                .pick_file()?,
            _ => {
                let name = if matches!(self, Self::SaveFields(_)) {
                    "fields.json"
                } else {
                    "workout.json"
                };
                let mut path = dialog
                    .set_title(tr(lang, "另存预设", "Save preset as"))
                    .set_file_name(name)
                    .save_file()?;
                if !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                {
                    path.as_mut_os_string().push(".json");
                }
                path
            }
        };
        Some(match self {
            Self::OpenFields => presets::load_fields(&path).map(Outcome::Fields),
            Self::SaveFields(fields) => {
                presets::save_fields(&path, &fields).map(|_| Outcome::Saved)
            }
            Self::OpenWorkout => presets::load_workout(&path).map(Outcome::Workout),
            Self::SaveWorkout(t) => presets::save_workout(&path, &t).map(|_| Outcome::Saved),
        })
    }
}

impl AppView {
    pub(super) fn pick_preset(&mut self, action: Action, cx: &mut Context<Self>) {
        let lang = self.language;
        let selected = self.selected;
        let workout = matches!(action, Action::OpenWorkout | Action::SaveWorkout(_));
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { action.pick(lang) })
                .await;
            let Some(result) = outcome else { return };
            this.update(cx, |this, cx| {
                if !workout && selected != this.selected {
                    return;
                }
                let status = match result {
                    Ok(Outcome::Fields(fields)) => this.apply_preset(&fields),
                    Ok(Outcome::Workout(t)) => {
                        this.workout_template = fitbox_core::builtin_templates().len();
                        this.imported_workout = Some(t);
                        Notice::Applied
                    }
                    Ok(Outcome::Saved) => Notice::Saved,
                    Err(e) => Notice::Failed(e),
                };
                if workout {
                    this.workout_status = Some(status);
                } else {
                    this.field_status = Some(status);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply_preset(&mut self, fields: &[Formula]) -> Notice {
        let Some(session) = self.selected.and_then(|i| self.sessions.get_mut(i)) else {
            return Notice::DefaultError;
        };
        if let Some(editor) = self.field_editor.as_mut() {
            editor.error = None;
        }
        match session.apply_fields(fields) {
            Ok(()) => Notice::Applied,
            Err(e) => Notice::Failed(PresetError::Formula(e)),
        }
    }

    fn change_defaults(&mut self, enable: bool, cx: &mut Context<Self>) {
        let Some(session) = self.current() else {
            return;
        };
        let fields = if enable {
            session.formulas.clone()
        } else {
            Vec::new()
        };
        self.field_status = Some(
            if self
                .library_path
                .as_deref()
                .is_some_and(|p| presets::save_default_fields(p, &fields).is_ok())
            {
                self.default_fields = fields;
                if enable {
                    Notice::DefaultOn
                } else {
                    Notice::DefaultOff
                }
            } else {
                Notice::DefaultError
            },
        );
        cx.notify();
    }

    pub(super) fn field_presets(&self, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let mut row = h_flex().gap_2().items_center().flex_wrap().child(
            Button::new("load-fields")
                .small()
                .outline()
                .label(tr(lang, "导入预设", "Load preset"))
                .on_click(cx.listener(|this, _, _, cx| this.pick_preset(Action::OpenFields, cx))),
        );
        if self.current().is_some_and(|s| !s.formulas.is_empty()) {
            row = row
                .child(
                    Button::new("save-fields")
                        .small()
                        .outline()
                        .label(tr(lang, "另存预设", "Save preset"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.current() {
                                this.pick_preset(Action::SaveFields(s.formulas.clone()), cx);
                            }
                        })),
                )
                .child(
                    Button::new("default-fields")
                        .small()
                        .outline()
                        .label(tr(lang, "设为默认", "Set as default"))
                        .on_click(cx.listener(|this, _, _, cx| this.change_defaults(true, cx))),
                );
        }
        if !self.default_fields.is_empty() {
            row = row
                .child(
                    Button::new("apply-defaults")
                        .small()
                        .outline()
                        .label(tr(lang, "应用默认", "Apply defaults"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.field_status =
                                Some(this.apply_preset(&this.default_fields.clone()));
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("disable-defaults")
                        .small()
                        .outline()
                        .label(tr(lang, "停用默认", "Disable defaults"))
                        .on_click(cx.listener(|this, _, _, cx| this.change_defaults(false, cx))),
                );
        }
        if let Some(status) = &self.field_status {
            row = row.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(status.label(lang)),
            );
        }
        row.into_any_element()
    }
}
