//! Explain template matches against detected intervals or a zoomed time range.
use fitbox_core::{
    builtin_templates, format,
    intervals::{selected_interval, Interval},
    review_workout,
};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::*;

use super::{preset::Action, AppView, Tab};
use crate::i18n::{tr, Language};
use crate::session::Session;
use crate::theme;

fn name(lang: Language, step: &str) -> &str {
    match step {
        "Threshold" => tr(lang, "阈值", "Threshold"),
        "Recovery" => tr(lang, "恢复", "Recovery"),
        "VO2max" => "VO₂max",
        "Tempo" => tr(lang, "节奏", "Tempo"),
        _ => step,
    }
}

fn percent(value: Option<f64>) -> String {
    value
        .map(|v| format!("{:.1}%", 100. * v))
        .unwrap_or_else(|| "--".into())
}

fn target(low: Option<f64>, high: Option<f64>) -> String {
    match (low, high) {
        (Some(a), Some(b)) => format!("{:.0}–{:.0}%", a * 100., b * 100.),
        _ => "--".into(),
    }
}

impl AppView {
    pub(super) fn workout_review(
        &self,
        session: &Session,
        detected: &[Interval],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lang = self.language;
        let muted = cx.theme().muted_foreground;
        let mut templates = builtin_templates();
        let builtins = templates.len();
        templates.extend(self.imported_workout.clone());
        let template = &templates[self.workout_template];
        let mut header = h_flex().w_full().items_center().flex_wrap().gap_2().child(
            div().text_sm().font_semibold().mr_2().child(tr(
                lang,
                "训练结构回顾",
                "Workout review",
            )),
        );
        for (index, t) in templates.iter().enumerate() {
            let button = Button::new(("workout-template", index))
                .small()
                .label(if index == builtins {
                    t.name.clone()
                } else {
                    name(lang, &t.steps[0].name).to_string()
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.workout_template = index;
                    this.workout_status = None;
                    cx.notify();
                }));
            header = header.child(if index == self.workout_template {
                button.primary()
            } else {
                button.outline()
            });
        }
        let selected = template.clone();
        header = header
            .child(
                Button::new("load-workout")
                    .outline()
                    .small()
                    .label(tr(lang, "导入计划", "Load plan"))
                    .on_click(
                        cx.listener(|this, _, _, cx| this.pick_preset(Action::OpenWorkout, cx)),
                    ),
            )
            .child(
                Button::new("save-workout")
                    .outline()
                    .small()
                    .label(tr(lang, "另存模板", "Save template"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pick_preset(Action::SaveWorkout(selected.clone()), cx)
                    })),
            );
        let mut panel = v_flex()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .gap_2()
            .child(header);
        if let Some(status) = &self.workout_status {
            panel = panel.child(div().text_xs().text_color(muted).child(status.label(lang)));
        }
        if self.workout_template == builtins && !template.description.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(template.description.clone()),
            );
        }
        let max_hr = tr(lang, "最大心率", "max HR");
        for step in &template.steps {
            panel = panel.child(div().text_xs().child(format!(
                "{}  {} × {}     ·     {} FTP     /     {} {max_hr}{}",
                name(lang, &step.name),
                step.repeat,
                format::duration(step.duration_s),
                target(step.target_power_low, step.target_power_high),
                target(step.target_hr_low, step.target_hr_high),
                step.cadence.map_or_else(String::new, |c| format!("    ·    {c} rpm")),
            )));
        }
        if self.scope.is_none() && session.segments.len() > 1 {
            return panel
                .child(div().text_xs().text_color(muted).child(tr(
                    lang,
                    "请先选择一个运动分段，以免混合不同运动的训练区间。",
                    "Select one session to review intervals for a single sport.",
                )))
                .into_any_element();
        }
        let zoomed = self.chart_zoomed();
        let manual;
        let intervals = if zoomed {
            let records = self
                .current_segment()
                .map_or(session.activity.records.as_slice(), |s| {
                    &session.activity.records[s.record_start..s.record_end]
                });
            manual = selected_interval(records, self.range);
            manual.as_slice()
        } else {
            detected
        };
        if intervals.is_empty() {
            let hint = if zoomed {
                tr(
                    lang,
                    "选区内至少需要两个不同时间的采样点。",
                    "Include at least two distinct sample times.",
                )
            } else {
                tr(
                    lang,
                    "没有可回顾的自动区间。在分析页拖选一段时间，回到这里核对目标。",
                    "No automatic intervals to review. Select a range in Analysis and return here.",
                )
            };
            return panel
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(div().flex_1().text_xs().text_color(muted).child(hint))
                        .child(
                            Button::new("workout-select")
                                .small()
                                .outline()
                                .label(tr(lang, "选择时间段", "Select range"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = Tab::Analysis;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element();
        }
        let review = review_workout(template, intervals, &session.athlete);
        let planned: usize = template.steps.iter().map(|step| step.repeat).sum();
        let source = if zoomed {
            tr(lang, "图表选区", "Chart selection")
        } else {
            tr(lang, "检测区间", "Detected intervals")
        };
        let count = review.matched_intervals;
        let elapsed = format::duration(review.matched_duration_s);
        let summary = if lang == Language::Chinese {
            format!("{source} · 匹配 {count} / {planned} 个计划步骤 · 合计 {elapsed}")
        } else {
            format!("{source} · Matched {count} / {planned} planned steps · {elapsed} total")
        };
        let guidance = tr(
            lang,
            "按顺序匹配，时长为目标的 70%–135%，平均功率或心率达到目标即可。点击时间回到分析页。",
            "Match in order at 70–135% of target duration with mean power or HR in range. Click a time to inspect.",
        );
        panel = panel
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_semibold()
                    .child(summary),
            )
            .child(div().text_xs().text_color(muted).child(guidance));
        for (i, (interval, evidence)) in intervals.iter().zip(review.evidence).enumerate() {
            let start = interval.start_t;
            let end = interval.end_t;
            let time = |t: f64| format::duration((t - self.scope_origin()).max(0.));
            let matched = if let Some(index) = evidence.step_index {
                let via = match (evidence.power_matched, evidence.hr_matched) {
                    (true, true) => tr(lang, "功率和心率", "Power and HR"),
                    (true, false) => tr(lang, "功率", "Power"),
                    _ => tr(lang, "心率", "HR"),
                };
                format!("{} · {via}", name(lang, &template.steps[index].name))
            } else if evidence.outside_plan {
                tr(
                    lang,
                    "超出计划次数或顺序",
                    "Outside planned repeats or order",
                )
                .into()
            } else if evidence.power_ratio.is_none() && evidence.hr_ratio.is_none() {
                tr(lang, "缺少通道或阈值", "Missing channel or threshold").into()
            } else {
                tr(lang, "未匹配", "Unmatched").into()
            };
            let color = if evidence.step_index.is_some() {
                theme::hex(theme::CADENCE)
            } else {
                muted
            };
            panel = panel.child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .flex_wrap()
                    .text_xs()
                    .child(
                        Button::new(("review-range", i))
                            .outline()
                            .small()
                            .label(format!("{} – {}", time(start), time(end)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.range = (start, end.max(start + 1.));
                                this.cursor = Some(start);
                                this.tab = Tab::Analysis;
                                cx.notify();
                            })),
                    )
                    .child(format::duration(interval.duration))
                    .child(format!("{} FTP", percent(evidence.power_ratio)))
                    .child(format!("{} {max_hr}", percent(evidence.hr_ratio)))
                    .child(div().text_color(color).child(matched)),
            );
        }
        panel.into_any_element()
    }
}
