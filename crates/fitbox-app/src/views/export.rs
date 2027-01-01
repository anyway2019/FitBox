//! Trim preview and local exports share one immutable source and time range.
mod output;
mod snapshot;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use fitbox_core::{format, repair, Activity, TrimPreview};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AppView, Tab};
use crate::i18n::{self, tr, Language};
use crate::theme;
use output::Output;

pub(super) struct ExportPanel {
    activity: Arc<Activity>,
    fields: Vec<fitbox_core::Formula>,
    bounds: (f64, f64),
    start: Entity<InputState>,
    end: Entity<InputState>,
    preview: Result<TrimPreview, RangeError>,
    status: Status,
}

enum Status {
    Ready,
    Saving,
    Saved(PathBuf),
    Failed(PathBuf, io::Error),
}

#[derive(Debug, PartialEq)]
enum RangeError {
    Syntax,
    Bounds,
    Order,
    Empty,
}

fn parse_time(value: &str) -> Option<f64> {
    let mut parts = value.trim().rsplit(':');
    let seconds = parts.next()?;
    if seconds.is_empty() || !seconds.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let seconds = seconds.parse::<f64>().ok().filter(|s| s.is_finite())?;
    let Some(minutes) = parts.next() else {
        return Some(seconds);
    };
    let number = |field: &str| {
        if !field.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        field.parse::<u32>().ok()
    };
    let minutes = number(minutes)?;
    let hours = parts.next();
    if seconds >= 60. || (hours.is_some() && minutes >= 60) || parts.next().is_some() {
        return None;
    }
    Some(f64::from(number(hours.unwrap_or("0"))?) * 3600. + f64::from(minutes) * 60. + seconds)
}

fn preview_range(
    activity: &Activity,
    bounds: (f64, f64),
    start: &str,
    end: &str,
) -> Result<TrimPreview, RangeError> {
    let a = parse_time(start).ok_or(RangeError::Syntax)?;
    let b = parse_time(end).ok_or(RangeError::Syntax)?;
    if a >= b {
        return Err(RangeError::Order);
    }
    if b > bounds.1 - bounds.0 {
        return Err(RangeError::Bounds);
    }
    let preview = repair::trim_preview(activity, a + bounds.0, b + bounds.0);
    preview.valid.then_some(preview).ok_or(RangeError::Empty)
}

impl AppView {
    pub(super) fn open_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.current() else {
            return;
        };
        let activity = Arc::clone(&session.activity);
        let fields = session.formulas.clone();
        let (origin, end) = self
            .current_segment()
            .map(|s| (s.start_t, s.end_t))
            .unwrap_or((0., activity.elapsed_time()));
        let bounds = (origin, end.max(origin + 1.));
        // FIT timestamps use whole seconds. Round inward so a chart selection
        // never gains a sample from just outside the visible range.
        let a = format::duration((self.range.0 - origin).ceil());
        let b = format::duration((self.range.1.min(bounds.1) - origin).floor());
        let preview = preview_range(&activity, bounds, &a, &b);
        let mut input = |value: String| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            cx.subscribe(&input, |this, _, event, cx| {
                let Some(panel) = this.export.as_mut() else {
                    return;
                };
                if matches!(event, InputEvent::Change) {
                    panel.refresh(cx);
                }
            })
            .detach();
            input
        };
        self.export = Some(ExportPanel {
            activity,
            fields,
            bounds,
            start: input(a),
            end: input(b),
            preview,
            status: Status::Ready,
        });
        cx.notify();
    }

    fn save_output(&mut self, kind: Output, cx: &mut Context<Self>) {
        let Some(panel) = self.export.as_mut() else {
            return;
        };
        let Ok(preview) = &panel.preview else { return };
        if matches!(panel.status, Status::Saving) {
            return;
        }
        let preview = preview.clone();
        let activity = Arc::clone(&panel.activity);
        let fields = panel.fields.clone();
        let language = self.language;
        let request = panel.start.entity_id();
        panel.status = Status::Saving;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) =
                        kind.pick(&activity.file_name, preview.removed_records > 0, language)
                    else {
                        return Status::Ready;
                    };
                    match kind.write(&path, &activity, &preview, &fields) {
                        Ok(()) => Status::Saved(path),
                        Err(err) => Status::Failed(path, err),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(panel) = this
                    .export
                    .as_mut()
                    .filter(|p| p.start.entity_id() == request)
                {
                    panel.status = status;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

fn loss_label(language: Language, key: &str) -> String {
    match key {
        repair::DROPPED_SESSIONS => tr(language, "选区外的运动段", "excluded sessions"),
        repair::DROPPED_DEVELOPER_FIELDS => tr(language, "开发者字段", "developer fields"),
        repair::DROPPED_EVENTS => tr(language, "事件", "events"),
        repair::DROPPED_LAPS => tr(language, "原生分圈", "native laps"),
        repair::DROPPED_HRV => "HRV",
        repair::CHANNEL_GPS => "GPS",
        repair::CHANNEL_DISTANCE => tr(language, "距离", "distance"),
        _ => return i18n::series_label(language, key),
    }
    .to_string()
}

impl ExportPanel {
    fn refresh(&mut self, cx: &mut Context<AppView>) {
        self.preview = preview_range(
            &self.activity,
            self.bounds,
            &self.start.read(cx).value(),
            &self.end.read(cx).value(),
        );
        if !matches!(self.status, Status::Saving) {
            self.status = Status::Ready;
        }
        cx.notify();
    }

    fn preview_element(&self, lang: Language, cx: &mut Context<AppView>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let warning = theme::hex(theme::TEMPERATURE);
        let Ok(preview) = &self.preview else {
            let error = match self.preview.as_ref().unwrap_err() {
                RangeError::Syntax => tr(
                    lang,
                    "请使用秒数、分:秒或时:分:秒。",
                    "Enter seconds, m:ss or h:mm:ss.",
                ),
                RangeError::Order => tr(
                    lang,
                    "结束时间必须晚于开始时间。",
                    "End must be later than start.",
                ),
                RangeError::Bounds => tr(
                    lang,
                    "时间超出了当前范围。",
                    "Time is outside the current scope.",
                ),
                RangeError::Empty => tr(
                    lang,
                    "这段时间内没有记录。",
                    "No records in this time range.",
                ),
            };
            return div()
                .text_sm()
                .text_color(warning)
                .child(error)
                .into_any_element();
        };
        let (a, b) = preview.sample_range.expect("valid sample range");
        let actual = format!(
            "{} – {}",
            format::duration(a - self.bounds.0),
            format::duration(b - self.bounds.0)
        );
        let distance = |d: Option<f64>| d.map(format::distance).unwrap_or_else(|| "--".into());
        let row = |label: &'static str, kept: String, removed: String| {
            h_flex()
                .w_full()
                .py_1()
                .text_sm()
                .child(div().flex_1().text_color(muted).child(label))
                .child(div().flex_1().font_semibold().text_right().child(kept))
                .child(div().flex_1().text_right().text_color(muted).child(removed))
        };
        let notice = |label: &'static str, keys: &[String]| {
            let names = keys
                .iter()
                .map(|k| loss_label(lang, k))
                .collect::<Vec<_>>()
                .join(" · ");
            div()
                .text_xs()
                .text_color(warning)
                .child(format!("{label}  {names}"))
        };
        let duration = self.activity.elapsed_time().max(1.);
        let selected = ((b - a) / duration) as f32;
        v_flex().w_full().gap_2()
            .child(h_flex().w_full().justify_between().text_xs().text_color(muted)
                .child(tr(lang, "实际保留的采样区间", "Retained samples"))
                .child(div().text_color(cx.theme().foreground).child(actual)))
            .child(h_flex().w_full().h(px(8.)).rounded_full().overflow_hidden().bg(cx.theme().muted)
                .child(div().h_full().w(relative((a/duration) as f32)))
                .child(div().h_full().min_w(px(2.)).w(relative(selected)).bg(theme::hex(theme::ACCENT))))
            .child(v_flex().w_full().my_1()
                .child(row(tr(lang, "与原文件对比", "Source comparison"), tr(lang, "保留", "Kept").into(), tr(lang, "移除", "Removed").into()))
                .child(row(tr(lang, "记录数", "Records"), preview.kept_records.to_string(), preview.removed_records.to_string()))
                .child(row(tr(lang, "时长", "Elapsed"), format::duration(preview.kept_duration_s), format::duration(preview.removed_duration_s)))
                .child(row(tr(lang, "距离", "Distance"), distance(preview.kept_distance_m), distance(preview.removed_distance_m)))
                .when(!self.activity.sessions.is_empty(), |rows| rows.child(row(tr(lang,"运动段", "Sessions"),
                    preview.kept_sessions.to_string(), (self.activity.sessions.len() - preview.kept_sessions).to_string()))))
            .when(!preview.emptied_channels.is_empty(), |el| el.child(notice(tr(lang, "选区内无数据", "Absent in range"), &preview.emptied_channels)))
            .when(self.activity.strava.is_none() && !preview.dropped_content.is_empty(), |el| el.child(notice(tr(lang, "新 FIT 不保留", "Excluded from new FIT"), &preview.dropped_content)))
            .when(self.activity.parse_warning.is_some(), |el| el.child(div().text_xs().text_color(warning).child(
                tr(lang, "源文件校验未通过，只能导出已读取的数据。", "Source checksum failed. Only decoded data can be exported."))))
            .when(self.activity.distance_derived_from_gps || self.activity.speed_derived_from_distance, |el| el.child(
                div().text_xs().text_color(muted).child(tr(lang, "派生距离或速度在打开副本时重新计算。", "Derived distance or speed is recalculated on reload."))))
            .when(self.activity.strava.is_none(), |el| el.child(div().text_xs().text_color(muted).child(tr(lang,
                "新 FIT 保留基础采样通道，按选区重算累计距离和运动段。设备信息及其他原始消息不写入副本。",
                "The new FIT keeps basic record channels and rebases distance and sessions. Device metadata and other raw messages are omitted."))))
            .into_any_element()
    }
    pub(super) fn render(&self, lang: Language, cx: &mut Context<AppView>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let line = cx.theme().border;
        let busy = matches!(self.status, Status::Saving);
        let preview = self.preview.as_ref().ok();
        let no_gps = !self.activity.has_gps()
            || preview.is_some_and(|p| p.emptied_channels.iter().any(|k| k == repair::CHANNEL_GPS));
        let (origin, end) = self.bounds;
        let limit = format::duration(end - origin);
        let range_hint = if lang == Language::Chinese {
            format!("当前范围  0:00 – {limit}    ·    支持秒数或时:分:秒，包含两端")
        } else {
            format!("Scope  0:00 – {limit}    ·    Seconds or h:mm:ss, inclusive")
        };
        let background = cx.theme().tab_bar;
        let card = || {
            v_flex()
                .flex_1()
                .min_w_0()
                .p_5()
                .gap_3()
                .rounded_lg()
                .border_1()
                .border_color(line)
                .bg(background)
        };
        let input = |id: &'static str, label: &'static str, state: &Entity<InputState>| {
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().text_xs().text_color(muted).child(label))
                .child(
                    Input::new(state)
                        .id(id)
                        .aria_label(label)
                        .w_full()
                        .disabled(busy),
                )
        };
        let left = card()
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_semibold()
                            .child(tr(lang, "裁剪预览", "Trim preview")),
                    )
                    .child(
                        Button::new("trim-reset")
                            .small()
                            .outline()
                            .label(tr(lang, "恢复当前范围", "Reset to scope"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(panel) = &mut this.export {
                                    let limit = format::duration(panel.bounds.1 - panel.bounds.0);
                                    panel.start.update(cx, |input, cx| {
                                        input.set_value("0:00", window, cx)
                                    });
                                    panel
                                        .end
                                        .update(cx, |input, cx| input.set_value(limit, window, cx));
                                    // set_value does not emit the user's InputEvent::Change.
                                    panel.refresh(cx);
                                }
                            })),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(input("trim-from", tr(lang, "开始", "Start"), &self.start))
                    .child(input("trim-to", tr(lang, "结束", "End"), &self.end)),
            )
            .child(div().text_xs().text_color(muted).child(range_hint))
            .child(div().w_full().h(px(1.)).bg(line))
            .child(self.preview_element(lang, cx));
        let save = |kind: Output, cx: &mut Context<AppView>| {
            let button = Button::new(("export-action", kind as usize))
                .label(kind.label(lang))
                .disabled(busy || preview.is_none() || (kind == Output::Gpx && no_gps))
                .on_click(cx.listener(move |this, _, _, cx| this.save_output(kind, cx)));
            if kind == Output::Fit {
                button.primary()
            } else {
                button.outline().small()
            }
        };
        let formats = [
            (
                Output::Json,
                tr(
                    lang,
                    "活动摘要、来源和数据质量",
                    "Summary, sources and data quality",
                ),
            ),
            (
                Output::Csv,
                tr(lang, "逐条采样及开发者字段", "Records and developer fields"),
            ),
            (
                Output::Gpx,
                if no_gps {
                    tr(lang, "选区没有 GPS 轨迹", "No GPS track in range")
                } else {
                    tr(lang, "带时间和海拔的轨迹", "Track with time and elevation")
                },
            ),
            (
                Output::Png,
                tr(lang, "选区通道图快照", "Channel timeline snapshot"),
            ),
            (
                Output::Report,
                tr(
                    lang,
                    "本地报告、图表与数据文件",
                    "Local report, chart and data files",
                ),
            ),
        ];
        let right = card()
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_semibold()
                            .child(tr(lang, "保存选区", "Save range")),
                    )
                    .when(self.activity.strava.is_none(), |v| {
                        v.child(save(Output::Fit, cx))
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(if self.activity.strava.is_some() {
                        tr(
                            lang,
                            "Strava 数据流没有原始 FIT，支持下列格式。",
                            "Strava streams have no source FIT. Use the formats below.",
                        )
                    } else {
                        tr(
                lang,
                "原始 FIT 只读。请选择新的名称，已有文件不会被覆盖。",
                "The source FIT is read-only. Choose a new name. Existing files are protected.",
            )
                    }),
            )
            .child(div().w_full().h(px(1.)).bg(line))
            .child(div().text_sm().font_semibold().child(tr(
                lang,
                "按相同范围导出",
                "Export the same range",
            )))
            .children(formats.into_iter().map(|(kind, detail)| {
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().text_sm().child(detail))
                    .child(save(kind, cx))
            }))
            .when(!self.fields.is_empty(), |view| {
                view.child(div().text_xs().text_color(muted).child(tr(
                lang,
                "派生字段按所选范围重新计算，仅随 CSV、JSON 与报告包导出。",
                "Custom fields are recalculated over this range for CSV, JSON and reports only.",
            )))
            })
            .child(div().text_xs().text_color(muted).child(tr(
                lang,
                "仅保存在本机。分享前请检查定位、时间及传感器数据。",
                "Saved locally. Review location, timestamps and sensor data before sharing.",
            )));
        let (message, color) = match &self.status {
            Status::Ready => (
                tr(
                    lang,
                    "可在分析页拖选时间轴，再打开导出。",
                    "Drag across the Analysis timeline to preselect a range.",
                )
                .to_string(),
                muted,
            ),
            Status::Saving => (
                tr(
                    lang,
                    "正在选择位置或保存…",
                    "Choosing destination or saving…",
                )
                .into(),
                muted,
            ),
            Status::Saved(path) => (
                format!("{}  {}", tr(lang, "已保存", "Saved"), path.display()),
                theme::hex(theme::CADENCE),
            ),
            Status::Failed(path, error) => {
                let detail = if error.kind() == io::ErrorKind::AlreadyExists {
                    tr(
                        lang,
                        "目标已存在，请换用新名称或位置。",
                        "Destination exists. Choose a different name or folder.",
                    )
                    .to_string()
                } else {
                    format!("{}  {error}", tr(lang, "保存失败", "Save failed"))
                };
                (
                    format!("{detail}  {}", path.display()),
                    theme::hex(theme::HEART_RATE),
                )
            }
        };
        div()
            .id("export-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex().w_full().items_center().px_5().py_5().child(
                    v_flex()
                        .w_full()
                        .max_w(px(1040.))
                        .gap_4()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_3()
                                .child(div().text_lg().font_semibold().child(tr(
                                    lang,
                                    "裁剪与导出",
                                    "Trim and export",
                                )))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(self.activity.file_name.clone()),
                                )
                                .child(
                                    Button::new("trim-analyze")
                                        .small()
                                        .outline()
                                        .disabled(preview.is_none() || busy)
                                        .label(tr(lang, "在分析页查看", "View in Analysis"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let Some(Ok(p)) =
                                                this.export.as_ref().map(|panel| &panel.preview)
                                            else {
                                                return;
                                            };
                                            this.range = (p.start_t, p.end_t);
                                            this.cursor = None;
                                            this.selection = None;
                                            this.tab = Tab::Analysis;
                                            this.export = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_stretch()
                                .gap_4()
                                .child(left)
                                .child(right),
                        )
                        .child(div().w_full().text_sm().text_color(color).child(message)),
                ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_time, preview_range, Output, RangeError};
    use fitbox_core::Activity;
    use std::fs;
    use std::io;
    use std::path::Path;

    #[test]
    fn relative_time_inputs_reject_invalid_or_out_of_scope_values() {
        assert_eq!(parse_time(" 1:02:03 "), Some(3723.));
        assert_eq!(parse_time("62:03.5"), Some(3723.5));
        assert_eq!(parse_time("123"), Some(123.));
        for bad in ["", "1:60", "1:60:02", "1::9", "-1", "NaN", "0:10:20:30"] {
            assert_eq!(parse_time(bad), None);
        }
        let activity = Activity::default();
        let check = |a, b| preview_range(&activity, (150., 259.), a, b);
        assert_eq!(check("10", "10"), Err(RangeError::Order));
        assert_eq!(check("10", "2:00"), Err(RangeError::Bounds));
        assert_eq!(check("10", "1:00"), Err(RangeError::Empty));
        assert_eq!(check("", "1:00"), Err(RangeError::Syntax));
    }

    #[test]
    fn all_desktop_outputs_use_the_same_selection_and_refuse_overwrites() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("input.fit");
        let bytes = fitbox_core::synth::sample_file(Default::default());
        fs::write(&source, &bytes).unwrap();
        let mut activity = fitbox_core::load_activity(&source).unwrap();
        activity.records[170].heart_rate = None;
        let preview = preview_range(&activity, (150., 259.), "0:15", "1:49").unwrap();
        assert_eq!(preview.kept_records, 95);
        assert_eq!(preview.start_t, 165.);
        let fields = ["pulse=heart_rate".parse().unwrap()];
        let write = |kind: Output, path: &Path| kind.write(path, &activity, &preview, &fields);
        assert_eq!(
            write(Output::Fit, &source).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let fit = temp.path().join("trim.fit");
        write(Output::Fit, &fit).unwrap();
        let result = fitbox_core::load_activity(&fit).unwrap();
        assert!(result.parse_warning.is_none());
        assert_eq!(result.records.len(), 95);
        assert_eq!(result.records[0].timestamp, activity.records[165].timestamp);
        assert_eq!(result.records[5].heart_rate, None);
        assert_eq!(result.records[94].distance, preview.kept_distance_m);
        let report = temp.path().join("report");
        write(Output::Report, &report).unwrap();
        for (kind, file) in [
            (Output::Csv, "records.csv"),
            (Output::Json, "summary.json"),
            (Output::Gpx, "track.gpx"),
            (Output::Png, "snapshot.png"),
        ] {
            let path = temp.path().join(file);
            write(kind, &path).unwrap();
            assert_eq!(
                fs::read(&path).unwrap(),
                fs::read(report.join(file)).unwrap()
            );
            assert_eq!(
                write(kind, &path).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
        }
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(report.join("summary.json")).unwrap()).unwrap();
        assert_eq!(json["record_count"], 95);
        assert_eq!(json["derived_fields"][0]["sample_count"], 94);
        let csv = fs::read_to_string(report.join("records.csv")).unwrap();
        assert!(csv.lines().next().unwrap().ends_with("derived:pulse"));
        assert!(csv.lines().nth(6).unwrap().ends_with(','));
        assert_eq!(
            json["summary"]["distance_m"].as_f64(),
            preview.kept_distance_m
        );
        assert_eq!(
            fs::read_to_string(report.join("records.csv"))
                .unwrap()
                .lines()
                .count(),
            96
        );
        assert_eq!(
            fs::read_to_string(report.join("track.gpx"))
                .unwrap()
                .matches("<trkpt ")
                .count(),
            95
        );
        assert_eq!(
            image::image_dimensions(report.join("snapshot.png")).unwrap(),
            (1280, 800)
        );
        assert_eq!(fs::read(source).unwrap(), bytes);
    }
}
