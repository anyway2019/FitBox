//! Activity-local formula editor. The exact same parser is used by fitbox-cli.
use fitbox_core::{DerivedFieldRegistry, Formula, FormulaError};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AppView, Tab};
use crate::i18n::{tr, Language};
use crate::theme;

pub(super) struct FieldEditor {
    input: Entity<InputState>,
    pub(super) error: Option<FormulaError>,
}

pub(super) fn error_label(lang: Language, error: FormulaError) -> &'static str {
    match error {
        FormulaError::Name => tr(
            lang,
            "格式为名称[单位]=公式。名称以英文字母开头，最多 32 位。",
            "Use name[unit]=formula. Start with a letter and use up to 32 characters.",
        ),
        FormulaError::Syntax => tr(
            lang,
            "请检查通道名称、括号及运算符。",
            "Check the channel names, parentheses and operators.",
        ),
        FormulaError::Size => tr(
            lang,
            "公式超过 160 字节或嵌套过深。",
            "The formula exceeds 160 bytes or is nested too deeply.",
        ),
        FormulaError::Duplicate => tr(
            lang,
            "名称已存在，请换名或先移除原字段。",
            "Choose another name or remove the existing field first.",
        ),
        FormulaError::Limit => tr(
            lang,
            "每个活动最多添加 8 个字段。",
            "Each activity supports up to eight fields.",
        ),
    }
}

impl AppView {
    pub(super) fn open_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = Tab::Analysis;
        self.export = None;
        if self.field_editor.is_none() {
            let input = cx
                .new(|cx| InputState::new(window, cx).default_value("speed_kmh[km/h]=speed * 3.6"));
            cx.subscribe(&input, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(editor) = &mut this.field_editor {
                        if editor.error.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            })
            .detach();
            self.field_editor = Some(FieldEditor { input, error: None });
        }
        cx.notify();
    }

    fn add_field(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.field_editor.as_mut() else {
            return;
        };
        let Some(session) = self.selected.and_then(|i| self.sessions.get_mut(i)) else {
            return;
        };
        self.field_status = None;
        editor.error = editor
            .input
            .read(cx)
            .value()
            .parse::<Formula>()
            .and_then(|field| session.add_formula(field))
            .err();
        cx.notify();
    }

    pub(super) fn field_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let lang = self.language;
        let muted = cx.theme().muted_foreground;
        let open = self.field_editor.is_some();
        let count = session.formulas.len();
        let title = tr(lang, "派生字段", "Derived fields");
        let header = h_flex()
            .w_full()
            .items_center()
            .gap_3()
            .flex_wrap()
            .child(
                Button::new("field-toggle")
                    .small()
                    .outline()
                    .label(format!(
                        "{title}  {count}  {}",
                        if open { "−" } else { "+" }
                    ))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.field_editor.is_some() {
                            this.field_editor = None;
                            cx.notify();
                        } else {
                            this.open_fields(window, cx);
                        }
                    })),
            )
            .child(div().text_xs().text_color(muted).child(tr(
                lang,
                "可保存为预设 · 随 CSV、JSON 和报告导出",
                "Reusable presets · included in CSV, JSON and reports",
            )));
        let Some(editor) = &self.field_editor else {
            return header.into_any_element();
        };
        let registry = DerivedFieldRegistry::builtin();
        let mut quick = h_flex().gap_2().items_center().flex_wrap().child(
            div()
                .text_xs()
                .text_color(muted)
                .child(tr(lang, "填入示例", "Examples")),
        );
        for (i, (id, unit, label)) in [
            (
                "power_to_weight",
                "W/kg",
                tr(lang, "功率体重比", "Power to weight"),
            ),
            ("grade_smoothed", "%", tr(lang, "30 m 坡度", "30 m grade")),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(spec) = registry.get(id) else {
                continue;
            };
            let text = format!("{id}[{unit}]={}", spec.expression);
            quick = quick.child(
                Button::new(("field-example", i))
                    .outline()
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(editor) = this.field_editor.as_mut() {
                            editor
                                .input
                                .update(cx, |input, cx| input.set_value(text.clone(), window, cx));
                            editor.error = None;
                            cx.notify();
                        }
                    })),
            );
        }
        let input = Input::new(&editor.input)
            .id("field-formula")
            .aria_label(tr(lang, "字段公式", "Field formula"))
            .w_full();
        let add = Button::new("field-add")
            .small()
            .primary()
            .label(tr(lang, "添加字段", "Add field"))
            .on_click(cx.listener(|this, _, _, cx| this.add_field(cx)));
        let help = tr(
            lang,
            "名称[单位]=公式 · 支持四则运算和括号。缺失值或除零留空。",
            "name[unit]=formula · Use + - * / and parentheses. Missing inputs and division by zero stay blank.",
        );
        let inputs = "power · heart_rate · cadence · speed · distance · altitude · temperature · weight_kg · grade(30m) · dev(0,1)";
        let mut panel = v_flex()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .child(header)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(input))
                    .child(add),
            )
            .when_some(editor.error, |view, error| {
                view.child(
                    div()
                        .text_xs()
                        .text_color(theme::hex(theme::HEART_RATE))
                        .child(error_label(lang, error)),
                )
            })
            .child(quick)
            .child(self.field_presets(cx))
            .child(div().text_xs().text_color(muted).child(help))
            .child(div().text_xs().text_color(muted).child(inputs));
        for (i, field) in session.formulas.iter().enumerate() {
            let name = field.id().to_string();
            let id = field.channel_id();
            let (samples, total) = if let Some(segment) = self.current_segment() {
                let valid = session.series.iter().find(|s| s.id == id).map_or(0, |s| {
                    s.points[segment.record_start..segment.record_end]
                        .iter()
                        .filter(|p| p.1.is_finite())
                        .count()
                });
                (valid, segment.record_end - segment.record_start)
            } else {
                (
                    session.channels.channel(&id).map_or(0, |c| c.sample_count),
                    session.activity.records.len(),
                )
            };
            let coverage = if samples == 0 {
                tr(lang, "无可用数据", "No available data").to_string()
            } else {
                format!("{samples} / {total} {}", tr(lang, "条记录", "records"))
            };
            let unit = field.unit();
            let label = if unit.is_empty() {
                name.clone()
            } else {
                format!("{name} [{unit}]")
            };
            panel = panel.child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .pt_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .truncate()
                            .child(format!("{label} = {}", field.expression())),
                    )
                    .child(div().text_xs().text_color(muted).child(coverage))
                    .child(
                        Button::new(("field-remove", i))
                            .small()
                            .outline()
                            .label(tr(lang, "移除", "Remove"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(session) =
                                    this.selected.and_then(|i| this.sessions.get_mut(i))
                                {
                                    session.remove_formula(&name);
                                    this.field_status = None;
                                    if let Some(editor) = &mut this.field_editor {
                                        editor.error = None;
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
            );
        }
        panel.into_any_element()
    }
}
