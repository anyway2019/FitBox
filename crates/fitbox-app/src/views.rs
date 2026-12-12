//! The application window: activity list, tabs, and every analysis panel.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fitbox_core::format;
use fitbox_core::metrics::ValueSource;
use fitbox_core::model::Activity;
use gpui_kit::component::button::Button;
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::chart::{self, ChartSpec};
use crate::i18n::{self, Language};
use crate::map_view::{self, MapColors, MapSpec, MapState};
use crate::session::{MapMetric, Series, Session, ZoneData};
use crate::tables::RawDelegate;
use crate::theme::{self, ChartColors};

/// The six views an activity can be explored from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Analysis,
    Map,
    Laps,
    Zones,
    Data,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Overview,
        Tab::Analysis,
        Tab::Map,
        Tab::Laps,
        Tab::Zones,
        Tab::Data,
    ];

    fn label(self, language: Language) -> &'static str {
        match self {
            Tab::Overview => i18n::tab_label(language, 0),
            Tab::Analysis => i18n::tab_label(language, 1),
            Tab::Map => i18n::tab_label(language, 2),
            Tab::Laps => i18n::tab_label(language, 3),
            Tab::Zones => i18n::tab_label(language, 4),
            Tab::Data => i18n::tab_label(language, 5),
        }
    }
}

/// Root view of the application.
pub struct AppView {
    sessions: Vec<Session>,
    selected: Option<usize>,
    tab: Tab,
    /// Time under the pointer, shared by every chart and the map.
    cursor: Option<f64>,
    /// Visible time range of the charts.
    range: (f64, f64),
    selection: Option<(f64, f64)>,
    dragging: bool,
    drag_anchor: f64,
    map: MapState,
    map_metric: MapMetric,
    error: Option<String>,
    plot_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    map_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    raw_table: Option<(usize, Language, Entity<TableState<RawDelegate>>)>, 
    tz_offset: i32,
    overview_top_height: f32,
    split_dragging: bool,
    split_drag_start_y: f32,
    split_start_height: f32,
    language: Language,
}

impl AppView {
    pub fn new(files: Vec<PathBuf>, cx: &mut Context<Self>) -> AppView {
        let mut view = AppView {
            sessions: Vec::new(),
            selected: None,
            tab: Tab::Overview,
            cursor: None,
            range: (0.0, 1.0),
            selection: None,
            dragging: false,
            drag_anchor: 0.0,
            map: MapState::new(),
            map_metric: MapMetric::Speed,
            error: None,
            plot_bounds: Arc::new(Mutex::new(None)),
            map_bounds: Arc::new(Mutex::new(None)),
            raw_table: None,
            tz_offset: chrono::Local::now().offset().local_minus_utc() / 3600,
            overview_top_height: 372.0,
            split_dragging: false,
            split_drag_start_y: 0.0,
            split_start_height: 372.0,
            language: Language::Chinese,
        };
        for path in files {
            view.load_file(&path, cx);
        }
        view
    }

    // ----- data -----------------------------------------------------------

    fn load_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        match fitbox_core::load_activity(path) {
            Ok(activity) => self.push_activity(activity, cx),
            Err(error) => {
                self.error = Some(format!("{}: {error}", path.display()));
                cx.notify();
            }
        }
    }

    fn push_activity(&mut self, activity: Activity, cx: &mut Context<Self>) {
        let session = Session::new(activity);
        let duration = session.duration;
        self.sessions.push(session);
        self.selected = Some(self.sessions.len() - 1);
        self.cursor = None;
        self.range = (0.0, duration.max(1.0));
        self.selection = None;
        self.dragging = false;
        self.map.fitted = None;
        self.error = None;
        cx.notify();
    }

    fn open_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            let is_fit = path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("fit"))
                .unwrap_or(false);
            if is_fit && path.is_file() {
                self.load_file(path, cx);
            }
        }
    }

    fn open_dialog(&mut self, cx: &mut Context<Self>) {
        let title = i18n::tr(self.language, "打开 FIT 文件", "Open FIT file");
        let filter = i18n::tr(self.language, "FIT 文件", "FIT files");
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title(title)
                        .add_filter(filter, &["fit"])
                        .pick_files()
                })
                .await;
            if let Some(paths) = picked {
                this.update(cx, |this, cx| this.open_paths(&paths, cx)).ok();
            }
        })
        .detach();
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.get(index) else {
            return;
        };
        let duration = session.duration;
        self.selected = Some(index);
        self.cursor = None;
        self.range = (0.0, duration.max(1.0));
        self.selection = None;
        self.dragging = false;
        self.map.fitted = None;
        self.error = None;
        cx.notify();
    }

    fn current(&self) -> Option<&Session> {
        self.selected.and_then(|index| self.sessions.get(index))
    }

    fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.current() {
            self.range = (0.0, session.duration.max(1.0));
            self.selection = None;
            cx.notify();
        }
    }

    fn on_overview_split_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.split_dragging = true;
        self.split_drag_start_y = f32::from(event.position.y);
        self.split_start_height = self.overview_top_height;
        cx.notify();
    }

    fn on_overview_split_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.split_dragging {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.split_dragging = false;
            cx.notify();
            return;
        }
        let delta = f32::from(event.position.y) - self.split_drag_start_y;
        let viewport_height = f32::from(window.viewport_size().height);
        let max_height = (viewport_height - 260.0).max(320.0);
        self.overview_top_height = (self.split_start_height + delta).clamp(300.0, max_height);
        cx.notify();
    }

    fn on_overview_split_up(&mut self, _event: &MouseUpEvent, cx: &mut Context<Self>) {
        if self.split_dragging {
            self.split_dragging = false;
            cx.notify();
        }
    }
    // ----- map ------------------------------------------------------------

    fn map_viewport(&self) -> (f32, f32) {
        if self.tab == Tab::Map {
            return (1390.0, 590.0);
        }
        let bounds = self
            .map_bounds
            .lock()
            .ok()
            .and_then(|slot| slot.clone());
        match bounds {
            Some(bounds) => (
                f32::from(bounds.size.width).max(50.0),
                f32::from(bounds.size.height).max(50.0),
            ),
            None => (900.0, 420.0),
        }
    }

    fn request_map_tiles(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let (width, height) = self.map_viewport();
        let Some(session) = self.sessions.get(index) else {
            return;
        };
        let size_changed = self
            .map
            .fitted_size
            .map(|(old_width, old_height)| {
                (old_width - width).abs() > 2.0 || (old_height - height).abs() > 2.0
            })
            .unwrap_or(true);
        if self.map.fitted != Some(index) || size_changed {
            self.map.fit(index, session.track_bounds, width, height);
        }
        for key in self.map.visible_tiles(width, height) {
            if self.map.tiles.contains_key(&key)
                || self.map.pending.contains(&key)
                || self.map.failed.contains(&key)
            {
                continue;
            }
            self.map.pending.insert(key);
            self.spawn_tile_fetch(key, cx);
        }
    }

    fn spawn_tile_fetch(&mut self, key: fitbox_core::tiles::TileKey, cx: &mut Context<Self>) {
        let source = self.map.source.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move { source.load(key) })
                .await;
            let image = loaded.ok().and_then(|bytes| map_view::decode_tile(&bytes));
            this.update(cx, |this, cx| {
                this.map.pending.remove(&key);
                match image {
                    Some(image) => {
                        this.map.tiles.insert(key, image);
                    }
                    None => {
                        this.map.failed.insert(key);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Position in the track list of a record index, when that record has GPS.
    fn track_position(&self, session: &Session, record: usize) -> Option<usize> {
        let position = session.track.partition_point(|point| point.index < record);
        (position < session.track.len() && session.track[position].index == record)
            .then_some(position)
    }

    fn map_spec(&self) -> Option<MapSpec> {
        let session = self.current()?;
        let (width, height) = self.map_viewport();
        let values: Arc<Vec<f32>> = Arc::new(
            session
                .track
                .iter()
                .map(|point| session.metric_norm(self.map_metric, point.index) as f32)
                .collect(),
        );
        let lap_starts: Arc<Vec<usize>> = Arc::new(
            session
                .activity
                .laps
                .iter()
                .filter_map(|lap| self.track_position(session, lap.record_start))
                .collect(),
        );
        let cursor_index = self
            .cursor
            .and_then(|t| session.record_index_at(t))
            .and_then(|record| self.track_position(session, record));
        Some(MapSpec {
            zoom: self.map.zoom,
            origin: self.map.origin(width, height),
            tiles: Arc::new(self.map.tiles.clone()),
            track: session.track.clone(),
            values,
            lap_starts,
            cursor_index,
            colors: MapColors::dark(),
        })
    }

    fn on_map_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.map.drag = Some((event.position, self.map.center));
        self.map.moved = false;
        cx.notify();
    }

    fn on_map_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some((start, center)) = self.map.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.map.drag = None;
            cx.notify();
            return;
        }
        let dx = f32::from(event.position.x - start.x);
        let dy = f32::from(event.position.y - start.y);
        if self.map.moved || dx.abs() + dy.abs() > 3.0 {
            self.map.moved = true;
            let (width, height) = self.map_viewport();
            self.map.center = center;
            self.map.pan(dx, dy, width, height);
            cx.notify();
        }
    }

    fn on_map_up(&mut self, _event: &MouseUpEvent, cx: &mut Context<Self>) {
        let was_click = self.map.drag.is_some() && !self.map.moved;
        self.map.drag = None;
        if was_click {
            self.pick_track_point(cx);
        }
        cx.notify();
    }

    fn on_map_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(bounds) = self.map_bounds.lock().ok().and_then(|slot| slot.clone()) else {
            return;
        };
        let delta = match event.delta {
            ScrollDelta::Pixels(point) => f32::from(point.y),
            ScrollDelta::Lines(point) => point.y * 20.0,
        };
        if delta.abs() < 0.5 {
            return;
        }
        let anchor = (
            f32::from(event.position.x - bounds.origin.x),
            f32::from(event.position.y - bounds.origin.y),
        );
        let (width, height) = self.map_viewport();
        self.map.zoom_by(if delta < 0.0 { 1 } else { -1 }, anchor, width, height);
        cx.notify();
    }

    /// Move the cursor to the track point nearest to the pointer.
    fn pick_track_point(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current() else {
            return;
        };
        let Some(bounds) = self.map_bounds.lock().ok().and_then(|slot| slot.clone()) else {
            return;
        };
        let Some(spec) = self.map_spec() else {
            return;
        };
        let pointer = (
            f32::from(self.map.drag.map(|d| d.0.x).unwrap_or(bounds.origin.x) - bounds.origin.x),
            f32::from(self.map.drag.map(|d| d.0.y).unwrap_or(bounds.origin.y) - bounds.origin.y),
        );
        let mut best: Option<(f32, usize)> = None;
        for (index, point) in session.track.iter().enumerate() {
            let (x, y) = spec.project_point(point.lat, point.lon);
            let distance = (x - pointer.0).powi(2) + (y - pointer.1).powi(2);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, index));
            }
        }
        if let Some((distance, index)) = best {
            if distance <= 30.0 * 30.0 {
                self.cursor = Some(session.track[index].t);
                cx.notify();
            }
        }
    }

    // ----- charts ---------------------------------------------------------

    fn time_at(&self, position: Point<Pixels>) -> Option<f64> {
        let bounds = self.plot_bounds.lock().ok().and_then(|slot| slot.clone())?;
        let t = chart::px_to_x(&bounds, self.range.0, self.range.1, f32::from(position.x));
        Some(t.clamp(self.range.0, self.range.1))
    }

    fn on_chart_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(t) = self.time_at(event.position) else {
            return;
        };
        self.cursor = Some(t);
        if self.dragging {
            if event.pressed_button == Some(MouseButton::Left) {
                self.selection = Some((self.drag_anchor, t));
            } else {
                self.dragging = false;
                self.selection = None;
            }
        }
        cx.notify();
    }

    fn on_chart_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(t) = self.time_at(event.position) else {
            return;
        };
        if event.click_count >= 2 {
            self.reset_zoom(cx);
            return;
        }
        self.dragging = true;
        self.drag_anchor = t;
        self.selection = None;
        cx.notify();
    }

    fn on_chart_up(&mut self, _event: &MouseUpEvent, cx: &mut Context<Self>) {
        if self.dragging {
            if let Some((a, b)) = self.selection {
                let (low, high) = (a.min(b), a.max(b));
                if high - low > 2.0 {
                    self.range = (low, high);
                }
            }
        }
        self.dragging = false;
        self.selection = None;
        cx.notify();
    }

    // ----- pieces ---------------------------------------------------------

    fn metric_tile(label: &str, value: String, unit: &str, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .truncate()
                    .child(label.to_string()),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap_1()
                    .child(div().text_2xl().font_semibold().truncate().child(value))
                    .when(!unit.is_empty(), |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(unit.to_string()),
                        )
                    }),
            )
            .into_any_element()
    }

    fn section_heading(title: &str, detail: &str, cx: &App) -> AnyElement {
        h_flex()
            .w_full()
            .items_baseline()
            .justify_between()
            .gap_3()
            .child(div().text_sm().font_semibold().child(title.to_string()))
            .when(!detail.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail.to_string()),
                )
            })
            .into_any_element()
    }

    fn overview_hero(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let s = &session.summary;
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let pace = session.pace;
        let map_height = (self.overview_top_height - 124.0).max(80.0);
        let speed_label = if pace { i18n::tr(language, "平均配速", "Avg pace") } else { i18n::tr(language, "平均速度", "Avg speed") };
        let speed_unit = if pace { "/km" } else { "km/h" };
        let speed_value = s
            .avg_speed
            .map(|v| if pace { format::pace(v) } else { format::speed(v) })
            .unwrap_or_else(|| "--".to_string());
        let optional = |value: Option<f64>, f: fn(f64) -> String| {
            value.map(f).unwrap_or_else(|| "--".to_string())
        };
        let tss = optional(s.tss, format::integer);
        let intensity = optional(s.intensity_factor, |v| format!("{v:.2}"));
        let calories = optional(s.calories, format::integer);


        let route = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .p_3()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child(i18n::tr(language, "路线", "Route")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::tr(language, "滚轮缩放 · 拖动平移", "Scroll to zoom · Drag to pan")),
                    ),
            )
            .child(self.map_toolbar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.map_element("map-overview", Some(map_height), cx)),
            );

        let load_unit = if intensity == "--" {
            "TSS".to_string()
        } else {
            format!("TSS · IF {intensity}")
        };
        let mut first_row = vec![Self::metric_tile(
            i18n::tr(language, "累计爬升", "Ascent"),
            format::elevation(s.ascent),
            "m",
            cx,
        )];
        let mut second_row = Vec::new();
        if s.avg_power.is_some() {
            first_row.push(Self::metric_tile(
                i18n::tr(language, "训练负荷", "Training load"),
                tss,
                &load_unit,
                cx,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "平均心率", "Avg heart rate"),
                optional(s.avg_heart_rate, format::integer),
                "bpm",
                cx,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "热量", "Calories"),
                calories,
                "kcal",
                cx,
            ));
        } else {
            first_row.push(Self::metric_tile(
                i18n::tr(language, "平均心率", "Avg heart rate"),
                optional(s.avg_heart_rate, format::integer),
                "bpm",
                cx,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "热量", "Calories"),
                calories,
                "kcal",
                cx,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "平均踏频", "Avg cadence"),
                optional(s.avg_cadence, format::integer),
                "rpm",
                cx,
            ));
        }

        let metrics = v_flex()
            .w(px(320.))
            .h_full()
            .flex_shrink_0()
            .gap_3()
            .p_3()
            .border_l_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(i18n::tr(language, "距离", "Distance")))
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_semibold()
                                    .child(format::distance_km(s.distance)),
                            )
                            .child(div().text_sm().text_color(muted).child("km")),
                    ),
            )
            .child(
                h_flex()
                    .gap_4()
                    .child(Self::metric_tile(
                        i18n::tr(language, "移动时间", "Moving time"),
                        format::duration(s.moving_time),
                        "",
                        cx,
                    ))
                    .child(Self::metric_tile(speed_label, speed_value, speed_unit, cx)),
            )
            .child(h_flex().gap_4().children(first_row))
            .child(h_flex().gap_4().children(second_row))
            .child(div().flex_1());
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_sm()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .child(
                h_flex()
                    .h(px(32.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_xs().font_semibold().child(i18n::tr(self.language, "活动概览", "Activity overview")))
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(theme::hex(theme::ACCENT).opacity(0.14))
                            .text_xs()
                            .text_color(theme::hex(theme::ACCENT))
                            .child("FIT"),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(route)
                    .child(metrics),
            )
            .into_any_element()
    }
    fn chart_section(
        &self,
        ids: &[&'static str],
        height: f32,
        title: &str,
        detail: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .w_full()
            .gap_2()
            .child(Self::section_heading(title, detail, cx))
            .child(
                div()
                    .w_full()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .child(self.charts_column(ids, height, cx)),
            )
            .into_any_element()
    }
    fn readout(&self, cx: &App) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let Some(cursor) = self.cursor else {
            return div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(cx.theme().muted)
                .text_xs()
                .text_color(muted)
                .child(i18n::tr(language, "把鼠标移到图表上查看该时刻的数值；在图表上拖动可放大，双击还原", "Hover charts for values; drag to zoom and double-click to reset"))
                .into_any_element();
        };
        let Some(index) = session.record_index_at(cursor) else {
            return div().into_any_element();
        };
        let record = &session.activity.records[index];
        let pace = session.pace;
        let mut items = vec![
            (i18n::tr(language, "时间", "Time"), format::duration(cursor), ""),
            (
                i18n::tr(language, "距离", "Distance"),
                record.distance.map(format::distance_km).unwrap_or_default(),
                "km",
            ),
        ];
        if let Some(speed) = record.speed {
            items.push((
                if pace { i18n::tr(language, "配速", "Pace") } else { i18n::tr(language, "速度", "Speed") },
                if pace {
                    format::pace(speed)
                } else {
                    format::speed(speed)
                },
                if pace { "/km" } else { "km/h" },
            ));
        }
        for (label, value, unit) in [
            (i18n::tr(language, "功率", "Power"), record.power, "W"),
            (i18n::tr(language, "心率", "Heart rate"), record.heart_rate, "bpm"),
            (i18n::tr(language, "踏频", "Cadence"), record.cadence, "rpm"),
            (i18n::tr(language, "海拔", "Altitude"), record.altitude, "m"),
        ] {
            if let Some(value) = value {
                items.push((label, format::integer(value), unit));
            }
        }
        h_flex()
            .flex_wrap()
            .gap_4()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(cx.theme().muted)
            .children(items.into_iter().map(|(label, value, unit)| {
                h_flex()
                    .gap_1()
                    .items_baseline()
                    .child(div().text_xs().text_color(muted).child(label))
                    .child(div().text_sm().font_semibold().child(value))
                    .child(div().text_xs().text_color(muted).child(unit))
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn chart_card(
        series: &Series,
        spec: ChartSpec,
        cell: Arc<Mutex<Option<Bounds<Pixels>>>>,
        height: f32,
        language: Language,
        cx: &App,
    ) -> AnyElement {
        let show_axis = spec.show_x_axis;
        let pace = spec.pace;
        let spec_for_paint = spec;
        v_flex()
            .h(px(height))
            .child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} ({})", i18n::series_label(language, series.id), series.unit_label(pace))),
            )
            .child(
                div().flex_1().min_h_0().overflow_hidden().child(
                    canvas(
                        move |bounds, _window, _cx| {
                            if let Ok(mut slot) = cell.lock() {
                                *slot = Some(chart::plot_bounds(bounds, show_axis));
                            }
                            bounds
                        },
                        move |bounds, _state, window, cx| {
                            chart::paint_chart(&spec_for_paint, bounds, window, cx)
                        },
                    )
                    .size_full(),
                ),
            )
            .into_any_element()
    }

    fn charts_column(
        &self,
        ids: &[&'static str],
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let lap_marks: Arc<Vec<f64>> = Arc::new(
            session
                .activity
                .laps
                .iter()
                .map(|lap| lap.start_t)
                .collect(),
        );
        let mut children = Vec::new();
        for (position, id) in ids.iter().enumerate() {
            let Some(series) = session.series.iter().find(|s| s.id == *id) else {
                continue;
            };
            let spec = ChartSpec {
                series: series.clone(),
                x_min: self.range.0,
                x_max: self.range.1,
                cursor: self.cursor,
                selection: self.selection,
                lap_marks: lap_marks.clone(),
                colors: ChartColors::dark(),
                show_x_axis: position + 1 == ids.len(),
                pace: session.pace,
            };
            children.push(Self::chart_card(
                series,
                spec,
                self.plot_bounds.clone(),
                height,
                self.language,
                cx,
            ));
        }
        v_flex()
            .id("charts-column")
            .gap_1()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                this.on_chart_move(event, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    this.on_chart_down(event, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.on_chart_up(event, cx)
                }),
            )
            .children(children)
            .into_any_element()
    }

    fn map_canvas(&self, width: f32, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(spec) = self.map_spec() else {
            return div().into_any_element();
        };
        let cell = self.map_bounds.clone();
        let entity = cx.entity_id();
        canvas(
            move |bounds, _window, cx| {
                let changed = match cell.lock() {
                    Ok(mut slot) => {
                        let changed = slot
                            .map(|previous| previous.size != bounds.size)
                            .unwrap_or(true);
                        *slot = Some(bounds);
                        changed
                    }
                    Err(_) => false,
                };
                if changed {
                    cx.notify(entity);
                }
                bounds
            },
            move |bounds, _state, window, _cx| map_view::paint_track(&spec, bounds, window),
        )
        .w(px(width))
        .h(px(height))
        .into_any_element()
    }

    fn map_element(&self, id: &'static str, height: Option<f32>, cx: &mut Context<Self>) -> AnyElement {
        let (viewport_width, viewport_height) = self.map_viewport();
        let spec = self.map_spec();
        let mut tile_layers = Vec::new();
        if let Some(spec) = spec.as_ref() {
            for key in self.map.visible_tiles(viewport_width, viewport_height) {
                if let Some(image) = spec.tiles.get(&key) {
                    let left = (key.x as f64 * 256.0 - spec.origin.0) as f32;
                    let top = (key.y as f64 * 256.0 - spec.origin.1) as f32;
                    tile_layers.push(
                        img(image.clone())
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(256.))
                            .h(px(256.))
                            .into_any_element(),
                    );
                }
            }
        }

        let mut container = div()
            .id(id)
            .relative()
            .overflow_hidden()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background);
        container = match height {
            Some(height) => container.h(px(height)),
            None => container.flex_1().min_h_0(),
        };

        container
            .children(tile_layers)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .bg(cx.theme().background.opacity(0.40)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .child(self.map_canvas(viewport_width, viewport_height, cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    this.on_map_down(event, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                this.on_map_move(event, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.on_map_up(event, cx)
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                this.on_map_scroll(event, cx)
            }))
            .child(
                div()
                    .absolute()
                    .bottom_1()
                    .right_1()
                    .px_1()
                    .rounded_sm()
                    .bg(cx.theme().background.opacity(0.72))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("© 高德地图 · OpenStreetMap"),
            )
            .into_any_element()
    }
    fn map_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let (low, high) = session.metric_range(self.map_metric);
        let pace = session.pace;
        h_flex()
            .gap_2()
            .items_center()
            .child(div().text_xs().text_color(muted).child(i18n::tr(self.language, "轨迹着色", "Track color")))
            .children(MapMetric::ALL.iter().enumerate().map(|(index, metric)| {
                let metric = *metric;
                let selected = metric == self.map_metric;
                div()
                    .id(("map-metric", index))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_xs()
                    .bg(if selected {
                        theme::hex(theme::ACCENT)
                    } else {
                        cx.theme().muted
                    })
                    .text_color(if selected {
                        gpui_kit::white()
                    } else {
                        cx.theme().foreground
                    })
                    .child(i18n::map_metric_label(self.language, index))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.map_metric = metric;
                        cx.notify();
                    }))
                    .into_any_element()
            }))
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{} {}", self.map_metric.format(low, pace), self.map_metric.unit(pace))),
            )
            .child(
                div()
                    .w(px(140.))
                    .h(px(8.))
                    .rounded_full()
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(theme::hex(0x2563EB), 0.0),
                        linear_color_stop(theme::hex(0xEF4444), 1.0),
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{} {}", self.map_metric.format(high, pace), self.map_metric.unit(pace))),
            )
            .into_any_element()
    }

    fn zone_rows(&self, data: &ZoneData, unit: &str, power: bool, cx: &App) -> Vec<AnyElement> {
        let muted = cx.theme().muted_foreground;
        data.zones
            .iter()
            .enumerate()
            .map(|(index, zone)| {
                let share = data.share(index);
                let seconds = data.seconds.get(index).copied().unwrap_or(0.0);
                let color = theme::hex(theme::ZONE_COLORS[index.min(theme::ZONE_COLORS.len() - 1)]);
                let range = if zone.high.is_finite() {
                    format!("{:.0}–{:.0} {}", zone.low, zone.high, unit)
                } else {
                    format!("{:.0}+ {}", zone.low, unit)
                };
                h_flex()
                    .gap_3()
                    .items_center()
                    .py_1()
                    .child(div().w(px(12.)).h(px(12.)).rounded_full().bg(color))
                    .child(div().w(px(92.)).text_sm().child(format!("Z{} {}", zone.index, if power { i18n::power_zone_name(self.language, zone.index) } else { i18n::heart_rate_zone_name(self.language, zone.index) })))
                    .child(div().w(px(110.)).text_xs().text_color(muted).child(range))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(8.))
                            .rounded_full()
                            .bg(cx.theme().muted)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(color)
                                    .w(px((share * 100.0).max(share.min(1.0) * 2.0) as f32)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(72.))
                            .text_xs()
                            .text_right()
                            .child(format::duration(seconds)),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .text_xs()
                            .text_right()
                            .text_color(muted)
                            .child(format::percent(share)),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn zone_bar_chart(
        &self,
        title: &str,
        data: &ZoneData,
        unit: &str,
        power: bool,
        cx: &App,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let rows: Vec<AnyElement> = data
            .zones
            .iter()
            .enumerate()
            .map(|(index, zone)| {
                let share = data.share(index).clamp(0.0, 1.0);
                let seconds = data.seconds.get(index).copied().unwrap_or(0.0);
                let color = theme::hex(theme::ZONE_COLORS[index.min(theme::ZONE_COLORS.len() - 1)]);
                let range = if zone.high.is_finite() {
                    format!("{:.0}–{:.0} {}", zone.low, zone.high, unit)
                } else {
                    format!("{:.0}+ {}", zone.low, unit)
                };
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .child(
                        v_flex()
                            .w(px(112.))
                            .flex_shrink_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .child(format!("Z{} {}", zone.index, if power { i18n::power_zone_name(self.language, zone.index) } else { i18n::heart_rate_zone_name(self.language, zone.index) })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(range),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(12.))
                            .rounded_full()
                            .bg(cx.theme().background)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(color)
                                    .w(relative(share as f32))
                                    .when(share > 0.0, |this| this.min_w(px(2.))),
                            ),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .text_xs()
                            .text_right()
                            .child(format::percent(share)),
                    )
                    .child(
                        div()
                            .w(px(62.))
                            .text_xs()
                            .text_right()
                            .text_color(muted)
                            .child(format::duration(seconds)),
                    )
                    .into_any_element()
            })
            .collect();

        v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                h_flex()
                    .items_baseline()
                    .justify_between()
                    .child(div().text_sm().font_semibold().child(title.to_string()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format::duration(data.total)),
                    ),
            )
            .children(rows)
            .into_any_element()
    }
    fn zone_summary(&self, cx: &App) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let mut charts = Vec::new();
        if let Some(data) = &session.power_zones {
            charts.push(self.zone_bar_chart(i18n::tr(self.language, "功率区间", "Power zones"), data, "W", true, cx));
        }
        if let Some(data) = &session.heart_rate_zones {
            charts.push(self.zone_bar_chart(i18n::tr(self.language, "心率区间", "Heart-rate zones"), data, "bpm", false, cx));
        }
        if charts.is_empty() {
            return div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(i18n::tr(self.language, "该活动没有功率或心率数据，无法计算区间分布", "This activity has no power or heart-rate data for zone analysis"))
                .into_any_element();
        }
        h_flex()
            .w_full()
            .items_stretch()
            .gap_6()
            .children(charts)
            .into_any_element()
    }
    fn cell(text: String, width: f32, strong: bool, _cx: &App) -> AnyElement {
        let cell = div().w(px(width)).text_xs().truncate();
        if strong {
            cell.font_semibold().child(text).into_any_element()
        } else {
            cell.child(text).into_any_element()
        }
    }

    fn laps_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let laps = &session.activity.laps;
        let pace = session.pace;
        let use_power = laps.iter().any(|lap| lap.stats.avg_power.is_some());
        let peak = laps
            .iter()
            .filter_map(|lap| {
                if use_power {
                    lap.stats.avg_power
                } else {
                    lap.stats.avg_speed
                }
            })
            .fold(0.0, f64::max);

        let mut rows = vec![
            h_flex()
                .gap_2()
                .px_2()
                .py_1()
                .text_color(muted)
                .children(
                    [
                        (i18n::tr(language, "圈", "Lap"), 48.0),
                        (i18n::tr(language, "时间", "Time"), 84.0),
                        (i18n::tr(language, "距离", "Distance"), 84.0),
                        (i18n::tr(language, "平均速度", "Avg speed"), 96.0),
                        (i18n::tr(language, "平均功率", "Avg power"), 84.0),
                        (i18n::tr(language, "标准化功率", "Normalized power"), 96.0),
                        (i18n::tr(language, "平均心率", "Avg heart rate"), 84.0),
                        (i18n::tr(language, "爬升", "Ascent"), 72.0),
                    ]
                    .into_iter()
                    .map(|(label, width)| Self::cell(label.to_string(), width, false, cx)),
                )
                .child(div().flex_1().text_xs().child(if use_power { i18n::tr(language, "平均功率", "Avg power") } else { i18n::tr(language, "平均速度", "Avg speed") }))
                .into_any_element(),
        ];

        for lap in laps {
            let stats = &lap.stats;
            let bar_value = if use_power {
                stats.avg_power.unwrap_or(0.0)
            } else {
                stats.avg_speed.unwrap_or(0.0)
            };
            let bar = if peak > 0.0 { bar_value / peak } else { 0.0 };
            let index = lap.index;
            let (start_t, end_t) = (lap.start_t, lap.end_t);
            rows.push(
                h_flex()
                    .id(("lap", index))
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(cx.theme().muted)
                    .children([
                        Self::cell(format!("{index}"), 48.0, true, cx),
                        Self::cell(format::duration(stats.elapsed_time), 84.0, false, cx),
                        Self::cell(format::distance_km(stats.distance), 84.0, false, cx),
                        Self::cell(
                            stats
                                .avg_speed
                                .map(|v| {
                                    if pace {
                                        format::pace(v)
                                    } else {
                                        format::speed(v)
                                    }
                                })
                                .unwrap_or_else(|| "--".to_string()),
                            96.0,
                            false,
                            cx,
                        ),
                        Self::cell(
                            stats.avg_power.map(format::integer).unwrap_or_else(|| "--".into()),
                            84.0,
                            false,
                            cx,
                        ),
                        Self::cell(
                            stats
                                .normalized_power
                                .map(format::integer)
                                .unwrap_or_else(|| "--".into()),
                            96.0,
                            false,
                            cx,
                        ),
                        Self::cell(
                            stats
                                .avg_heart_rate
                                .map(format::integer)
                                .unwrap_or_else(|| "--".into()),
                            84.0,
                            false,
                            cx,
                        ),
                        Self::cell(format::elevation(stats.ascent), 72.0, false, cx),
                    ])
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(8.))
                            .rounded_full()
                            .bg(cx.theme().background)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(theme::hex(theme::ACCENT))
                                    .w(px((bar * 100.0).max(2.0) as f32)),
                            ),
                    )
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.range = (start_t, end_t.max(start_t + 1.0));
                        this.tab = Tab::Analysis;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        div()
            .id("laps-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::tr(language, "点击某一圈可把图表缩放到该圈，并在分析页查看", "Click a lap to zoom the charts and open Analysis")),
                    )
                    .children(rows),
            )
            .into_any_element()
    }

    fn zones_tab(&self, cx: &App) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let athlete = &session.athlete;
        let source_note = |source: ValueSource, estimated: &str| match source {
            ValueSource::FromFile => i18n::tr(language, "来自文件", "From file").to_string(),
            ValueSource::Estimated => estimated.to_string(),
            ValueSource::User => i18n::tr(language, "手动设置", "Manual").to_string(),
        };
        let ftp_text = athlete
            .ftp
            .map(|v| {
                format!(
                    "{v:.0} W（{}）",
                    source_note(athlete.ftp_source, i18n::tr(language, "按最佳 20 分钟功率的 95% 估算", "Estimated from 95% of best 20-minute power"))
                )
            })
            .unwrap_or_else(|| i18n::tr(language, "无功率数据", "No power data").to_string());
        let max_hr_text = athlete
            .max_hr
            .map(|v| {
                format!(
                    "{v:.0} bpm（{}）",
                    source_note(athlete.max_hr_source, i18n::tr(language, "取本次活动的最高心率", "Observed maximum heart rate"))
                )
            })
            .unwrap_or_else(|| i18n::tr(language, "无心率数据", "No heart-rate data").to_string());

        let mut children = vec![
            v_flex()
                .gap_1()
                .child(div().text_sm().font_semibold().child(i18n::tr(language, "阈值", "Thresholds")))
                .child(div().text_xs().text_color(muted).child(format!("{}: {ftp_text}", i18n::tr(language, "功能阈值功率 FTP", "FTP"))))
                .child(div().text_xs().text_color(muted).child(format!("{}: {max_hr_text}", i18n::tr(language, "最大心率", "Max heart rate"))))
                .into_any_element(),
        ];
        if let Some(data) = &session.power_zones {
            children.push(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(i18n::tr(language, "功率区间", "Power zones")))
                    .children(self.zone_rows(data, "W", true, cx))
                    .into_any_element(),
            );
        }
        if let Some(data) = &session.heart_rate_zones {
            children.push(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(i18n::tr(language, "心率区间", "Heart-rate zones")))
                    .children(self.zone_rows(data, "bpm", false, cx))
                    .into_any_element(),
            );
        }
        if !session.power_curve.is_empty() {
            let peak = session
                .power_curve
                .iter()
                .map(|effort| effort.value)
                .fold(0.0, f64::max);
            let mut rows = vec![
                h_flex()
                    .gap_3()
                    .py_1()
                    .text_color(muted)
                    .child(Self::cell(i18n::tr(language, "时长", "Duration").to_string(), 96.0, false, cx))
                    .child(Self::cell(i18n::tr(language, "平均功率", "Avg power").to_string(), 96.0, false, cx))
                    .child(div().flex_1().text_xs().child(""))
                    .into_any_element(),
            ];
            for effort in &session.power_curve {
                let label = if effort.seconds < 60 {
                    if language == Language::Chinese { format!("{} 秒", effort.seconds) } else { format!("{} sec", effort.seconds) }
                } else if effort.seconds % 60 == 0 {
                    if language == Language::Chinese { format!("{} 分钟", effort.seconds / 60) } else { format!("{} min", effort.seconds / 60) }
                } else {
                    format::duration(effort.seconds as f64)
                };
                let bar = if peak > 0.0 { effort.value / peak } else { 0.0 };
                rows.push(
                    h_flex()
                        .gap_3()
                        .py_1()
                        .items_center()
                        .child(Self::cell(label, 96.0, true, cx))
                        .child(Self::cell(format::integer(effort.value), 96.0, false, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(px(8.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(theme::hex(theme::POWER))
                                        .w(px((bar * 100.0).max(2.0) as f32)),
                                ),
                        )
                        .into_any_element(),
                );
            }
            children.push(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(i18n::tr(language, "最佳功率（平均最大功率）", "Best power (best average)")))
                    .children(rows)
                    .into_any_element(),
            );
        }

        div()
            .id("zones-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .child(v_flex().gap_4().children(children))
            .into_any_element()
    }

    fn data_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(index) = self.selected else {
            return div().into_any_element();
        };
        if self.raw_table.as_ref().map(|(i, language, _)| (*i, *language)) != Some((index, self.language)) {
            let delegate = RawDelegate::new(&self.sessions[index].activity, self.language);
            let state = cx.new(|cx| {
                TableState::new(delegate, window, cx)
                    .col_selectable(false)
                    .col_movable(false)
            });
            self.raw_table = Some((index, self.language, state));
        }
        let Some((_, _, state)) = self.raw_table.as_ref() else {
            return div().into_any_element();
        };
        let activity = &self.sessions[index].activity;
        let summary = if self.language == Language::Chinese {
            format!(
                "共 {} 条消息、{} 个字段，文件大小 {}",
                activity.raw_messages.len(),
                activity.raw_messages.iter().map(|m| m.fields.len()).sum::<usize>(),
                format::distance(activity.file_size as f64).replace(" km", " KB")
            )
        } else {
            format!(
                "{} messages · {} fields · {}",
                activity.raw_messages.len(),
                activity.raw_messages.iter().map(|m| m.fields.len()).sum::<usize>(),
                format::distance(activity.file_size as f64).replace(" km", " KB")
            )
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .p_4()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(summary),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(DataTable::new(state).bordered(false).stripe(true).small()),
            )
            .into_any_element()
    }

    // ----- layout ---------------------------------------------------------

    fn import_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let current_card = self.current().map(|session| {
            let sport = session
                .activity
                .sport
                .label()
                .chars() // used only for the compact sport badge
                .next()
                .unwrap_or('·')
                .to_string();
            v_flex()
                .w_full()
                .gap_2()
                .p_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background.opacity(0.45))
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(28.))
                                .h(px(28.))
                                .rounded_sm()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(theme::hex(theme::ACCENT))
                                .text_xs()
                                .font_semibold()
                                .text_color(gpui_kit::white())
                                .child(sport),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .truncate()
                                        .child(session.title()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .truncate()
                                        .child(localized_subtitle(language, session, self.tz_offset)),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("{} km", format::distance_km(session.summary.distance))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(format::duration(session.summary.moving_time)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(i18n::sport_label(language, session.activity.sport)),
                        ),
                )
                .into_any_element()
        });

        let mut rows = Vec::new();
        for (index, session) in self.sessions.iter().enumerate() {
            let selected = self.selected == Some(index);
            let sport = session
                .activity
                .sport
                .label()
                .chars() // used only for the compact sport badge
                .next()
                .unwrap_or('·')
                .to_string();
            rows.push(
                div()
                    .id(("session-row", index))
                    .role(Role::Button)
                    .aria_label(session.title())
                    .w_full()
                    .px_2()
                    .py_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(if selected {
                        theme::hex(theme::ACCENT).opacity(0.40)
                    } else {
                        transparent_black()
                    })
                    .bg(if selected {
                        theme::hex(theme::ACCENT).opacity(0.13)
                    } else {
                        transparent_black()
                    })
                    .cursor_pointer()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(if selected {
                                        theme::hex(theme::ACCENT)
                                    } else {
                                        cx.theme().muted
                                    })
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(if selected {
                                        gpui_kit::white()
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(sport),
                            )
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .truncate()
                                            .child(session.title()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .truncate()
                                            .child(format!(
                                                "{} · {} · {} km",
                                                i18n::sport_label(language, session.activity.sport),
                                                format::duration(session.summary.moving_time),
                                                format::distance_km(session.summary.distance)
                                            )),
                                    ),
                            ),
                    )
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.select(index, cx)
                    }))
                    .into_any_element(),
            );
        }

        let list = if rows.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .text_xs()
                .text_color(muted)
                .child(i18n::tr(language, "拖入 FIT 文件，或点击右上角 +", "Drop a FIT file here or click +"))
                .into_any_element()
        } else {
            div()
                .id("loaded-activities")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(v_flex().gap_1().p_2().children(rows))
                .into_any_element()
        };

        v_flex()
            .w(px(392.))
            .h_full()
            .flex_shrink_0()
            .rounded_sm()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .child(
                h_flex()
                    .h(px(32.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_xs().font_semibold().child(i18n::tr(language, "项目", "Project")))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(if language == Language::Chinese { format!("{} 个文件", self.sessions.len()) } else { format!("{} files", self.sessions.len()) }),
                            )
                            .child(
                                div()
                                    .id("import-fit-plus")
                                    .role(Role::Button)
                                    .aria_label(i18n::tr(language, "选择 FIT 文件", "Choose FIT file"))
                                    .w(px(24.))
                                    .h(px(22.))
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(theme::hex(theme::ACCENT))
                                    .text_color(gpui_kit::white())
                                    .font_semibold()
                                    .cursor_pointer()
                                    .child("+")
                                    .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                                        this.open_dialog(cx)
                                    })),
                            ),
                    ),
            )
            .when_some(current_card, |this, card| this.child(card))
            .child(
                h_flex()
                    .h(px(28.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_xs().font_semibold().child(i18n::tr(language, "文件列表", "Files")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::tr(language, "拖拽导入", "Drag to import")),
                    ),
            )
            .child(list)

            .into_any_element()
    }
    fn tab_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .p_1()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .children(Tab::ALL.iter().enumerate().map(|(index, tab)| {
                let tab = *tab;
                let selected = tab == self.tab;
                div()
                    .id(("tab", index))
                    .role(Role::Button)
                    .aria_label(tab.label(self.language))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_xs()
                    .font_semibold()
                    .bg(if selected {
                        theme::hex(theme::ACCENT).opacity(0.16)
                    } else {
                        transparent_black()
                    })
                    .text_color(if selected {
                        theme::hex(theme::ACCENT)
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(tab.label(self.language))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.tab = tab;
                        cx.notify();
                    }))
                    .into_any_element()
            }))
            .into_any_element()
    }
    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let zoomed = self
            .current()
            .is_some_and(|session| self.range.0 > 0.0 || self.range.1 < session.duration - 0.5);
        h_flex()
            .w_full()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(self.tab_bar(cx))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when(zoomed, |this| {
                        this.child(
                            Button::new("reset-zoom-header")
                                .label(i18n::tr(self.language, "重置缩放", "Reset zoom"))
                                .outline()
                                .small()
                                .on_click(cx.listener(
                                    |this, _event: &ClickEvent, _window, cx| this.reset_zoom(cx),
                                )),
                        )
                    })
                    .child(
                        div()
                            .id("language-toggle")
                            .role(Role::Button)
                            .aria_label(self.language.switch_label())
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(cx.theme().muted)
                            .text_xs()
                            .font_semibold()
                            .cursor_pointer()
                            .child(self.language.switch_label())
                            .on_click(cx.listener(
                                |this, _event: &ClickEvent, _window, cx| {
                                    this.language = this.language.toggle();
                                    cx.notify();
                                },
                            )),
                    ),
            )
            .into_any_element()
    }
    fn overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let top_height = self.overview_top_height;
        v_flex()
            .flex_1()
            .min_h_0()
            .p_3()
            .child(
                h_flex()
                    .w_full()
                    .h(px(top_height))
                    .flex_shrink_0()
                    .items_stretch()
                    .gap_3()
                    .child(self.import_panel(cx))
                    .child(self.overview_hero(cx)),
            )
            .child(
                div()
                    .id("overview-splitter")
                    .w_full()
                    .h(px(10.))
                    .flex_shrink_0()
                    .cursor_row_resize()
                    .flex()
                    .items_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                            this.on_overview_split_down(event, cx)
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                        this.on_overview_split_move(event, window, cx)
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                            this.on_overview_split_up(event, cx)
                        }),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(1.))
                            .bg(cx.theme().border),
                    ),
            )
            .child(
                div()
                    .id("overview-bottom")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .gap_3()
                            .child(self.readout(cx))
                            .child(self.chart_section(
                                &["speed", "heart_rate", "power", "altitude"],
                                158.0,
                                i18n::tr(self.language, "时间轴分析", "Timeline analysis"),
                                i18n::tr(self.language, "拖动选择区间 · 双击还原 · 十字准星联动", "Drag to select a range · Double-click to reset · Synced crosshair"),
                                cx,
                            ))
                            .child(Self::section_heading(i18n::tr(self.language, "区间分布", "Zone distribution"), i18n::tr(self.language, "按训练阈值统计", "Based on training thresholds"), cx))
                            .child(
                                div()
                                    .w_full()
                                    .p_3()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().tab_bar)
                                    .child(self.zone_summary(cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
    fn analysis(&self, cx: &mut Context<Self>) -> AnyElement {
        let ids: Vec<&'static str> = match self.current() {
            Some(session) => session.series.iter().map(|series| series.id).collect(),
            None => Vec::new(),
        };
        div()
            .id("analysis-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .child(
                v_flex()
                    .gap_4()
                    .child(self.readout(cx))
                    .child(self.chart_section(
                        &ids,
                        186.0,
                        i18n::tr(self.language, "逐秒分析", "Second-by-second analysis"),
                        i18n::tr(self.language, "所有数据通道 · 十字准星联动", "All channels · Synced crosshair"),
                        cx,
                    )),
            )
            .into_any_element()
    }
    fn map_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .p_5()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().font_semibold().child(i18n::tr(self.language, "路线回放", "Route playback")))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child({
                                        let count = self.current().map(|s| s.track.len()).unwrap_or(0);
                                        let tile_state = if !self.map.pending.is_empty() {
                                            i18n::tr(self.language, "地图加载中", "Loading map").to_string()
                                        } else if !self.map.failed.is_empty() {
                                            i18n::tr(self.language, "部分瓦片暂不可用", "Some map tiles are unavailable").to_string()
                                        } else {
                                            if self.language == Language::Chinese { format!("{} 个瓦片已缓存", self.map.tiles.len()) } else { format!("{} tiles cached", self.map.tiles.len()) }
                                        };
                                        if self.language == Language::Chinese {
                                            format!("{count} 个定位点 · zoom {} · {tile_state}", self.map.zoom)
                                        } else {
                                            format!("{count} GPS points · zoom {} · {tile_state}", self.map.zoom)
                                        }
                                    }),
                            ),
                    )
                    .child(self.map_toolbar(cx)),
            )
            .child(self.map_element("map-full", Some(590.0), cx))
            .into_any_element()
    }
    fn empty_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .flex_1()
            .min_h_0()
            .items_stretch()
            .gap_3()
            .p_4()
            .child(self.import_panel(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .rounded_sm()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .child(
                        h_flex()
                            .h(px(32.))
                            .flex_shrink_0()
                            .items_center()
                            .px_3()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().text_xs().font_semibold().child(i18n::tr(self.language, "活动概览", "Activity overview"))),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_lg()
                                    .font_semibold()
                                    .child(i18n::tr(self.language, "加载活动后显示地图、数据概览与时间轴", "Load an activity to view maps, metrics, and timeline charts")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(i18n::tr(self.language, "支持拖拽 FIT 文件到窗口，或点击项目面板右上角 +", "Drag a FIT file into the window or click + in the Project panel")),
                            ),
                    ),
            )
            .into_any_element()
    }
    fn main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = if self.current().is_none() {
            self.empty_state(cx)
        } else {
            match self.tab {
                Tab::Overview => self.overview(cx),
                Tab::Analysis => self.analysis(cx),
                Tab::Map => self.map_tab(cx),
                Tab::Laps => self.laps_tab(cx),
                Tab::Zones => self.zones_tab(cx),
                Tab::Data => self.data_tab(window, cx),
            }
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .child(self.header(cx))
            .child(content)
            .into_any_element()
    }
}

fn localized_subtitle(language: Language, session: &Session, offset_hours: i32) -> String {
    let mut parts = vec![i18n::sport_label(language, session.activity.sport).to_string()];
    if let Some(start) = session.activity.start_time {
        parts.push(format::datetime(start, offset_hours));
    }
    if let Some(device) = &session.activity.device_name {
        parts.push(device.clone());
    }
    parts.join(" · ")
}
impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.request_map_tiles(cx);
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                this.open_paths(paths.paths(), cx)
            }))
            .child(self.main(window, cx))
    }
}
