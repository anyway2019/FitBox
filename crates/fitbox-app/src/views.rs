//! The application window: activity list, tabs, and every analysis panel.

mod cloud;
mod export;
mod fields;
mod preset;
mod workout;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fitbox_core::channels::{
    ChannelDescriptor, ChannelSource, DataHealth, HealthIssue, HealthSeverity,
};
use fitbox_core::compare::{
    align_channel, compare_metrics, largest_divergence, Alignment, CompareChannel,
};
use fitbox_core::format;
use fitbox_core::intervals::Interval;
use fitbox_core::metrics::ValueSource;
use fitbox_core::model::Activity;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::chart::{self, ChartSpec, CompareChartSpec};
use crate::i18n::{self, Language};
use crate::map_view::{self, MapColors, MapSpec, MapState};
use crate::session::{MapMetric, Series, Session, SessionSegment, ZoneData};
use crate::tables::RawDelegate;
use crate::theme::{self, ChartColors};

/// The six views an activity can be explored from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Analysis,
    Compare,
    Map,
    Laps,
    Zones,
    Data,
}

impl Tab {
    const ALL: [Tab; 7] = [
        Tab::Overview,
        Tab::Analysis,
        Tab::Compare,
        Tab::Map,
        Tab::Laps,
        Tab::Zones,
        Tab::Data,
    ];

    fn label(self, language: Language) -> &'static str {
        match self {
            Tab::Overview => i18n::tab_label(language, 0),
            Tab::Analysis => i18n::tab_label(language, 1),
            Tab::Compare => i18n::tab_label(language, 2),
            Tab::Map => i18n::tab_label(language, 3),
            Tab::Laps => i18n::tab_label(language, 4),
            Tab::Zones => i18n::tab_label(language, 5),
            Tab::Data => i18n::tab_label(language, 6),
        }
    }

    fn from_index(index: usize) -> Tab {
        match index {
            1 => Tab::Analysis,
            2 => Tab::Compare,
            3 => Tab::Map,
            4 => Tab::Laps,
            5 => Tab::Zones,
            6 => Tab::Data,
            _ => Tab::Overview,
        }
    }
}

#[derive(Clone, Copy)]
enum InsightAction {
    AnalysisRange(f64, f64),
    Open(Tab),
}

/// Root view of the application.
pub struct AppView {
    sessions: Vec<Session>,
    selected: Option<usize>,
    /// One FIT session segment inside the selected file; `None` means all.
    scope: Option<usize>,
    compare_with: Option<usize>,
    compare_alignment: Alignment,
    compare_channel: CompareChannel,
    /// Normalised 0..=1 cursor on the aligned comparison chart.
    compare_cursor: Option<f64>,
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
    compare_plot_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    map_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    raw_table: Option<(usize, Language, Entity<TableState<RawDelegate>>)>,
    tz_offset: i32,
    overview_top_height: f32,
    split_dragging: bool,
    split_drag_start_y: f32,
    split_start_height: f32,
    language: Language,
    library_index: fitbox_core::LibraryIndex,
    library_path: Option<PathBuf>,
    search_input: Option<Entity<InputState>>,
    search_query: String,
    /// Whether the project panel shows the M0.4/M0.5 status cards.
    project_status_expanded: bool,
    export: Option<export::ExportPanel>,
    cloud: Option<cloud::CloudPanel>,
    field_editor: Option<fields::FieldEditor>,
    default_fields: Vec<fitbox_core::Formula>,
    field_status: Option<preset::Notice>,
    workout_template: usize,
    imported_workout: Option<fitbox_core::IntervalTemplate>,
    workout_status: Option<preset::Notice>,
}

impl AppView {
    pub fn new(files: Vec<PathBuf>, cx: &mut Context<Self>) -> AppView {
        let library_path = fitbox_core::default_library_path();
        let defaults = library_path
            .as_deref()
            .map(fitbox_core::presets::load_default_fields)
            .transpose();
        let field_status = defaults.is_err().then_some(preset::Notice::DefaultError);
        let library_index = library_path
            .as_deref()
            .map(fitbox_core::load_library)
            .transpose()
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut view = AppView {
            sessions: Vec::new(),
            selected: None,
            scope: None,
            compare_with: None,
            compare_alignment: Alignment::ElapsedTime,
            compare_channel: CompareChannel::Power,
            compare_cursor: None,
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
            compare_plot_bounds: Arc::new(Mutex::new(None)),
            map_bounds: Arc::new(Mutex::new(None)),
            raw_table: None,
            tz_offset: chrono::Local::now().offset().local_minus_utc() / 3600,
            overview_top_height: 372.0,
            split_dragging: false,
            split_drag_start_y: 0.0,
            split_start_height: 372.0,
            language: Language::Chinese,
            library_index,
            library_path,
            search_input: None,
            search_query: String::new(),
            project_status_expanded: false,
            export: None,
            cloud: None,
            field_editor: None,
            default_fields: defaults.ok().flatten().unwrap_or_default(),
            field_status,
            workout_template: 0,
            imported_workout: None,
            workout_status: None,
        };
        let startup_paths = if files.is_empty() {
            view.library_index
                .entries
                .iter()
                .map(|entry| PathBuf::from(&entry.path))
                .filter(|path| path.is_file())
                .collect()
        } else {
            files
        };
        let mut seen = HashSet::new();
        for path in startup_paths {
            let key = path
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase();
            if path.is_file() && seen.insert(key) {
                view.load_file(&path, cx);
            }
        }
        view
    }

    // ----- data -----------------------------------------------------------

    fn load_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        match fitbox_core::load_activity(path) {
            Ok(activity) => {
                fitbox_core::upsert_activity(&mut self.library_index, path, &activity);
                self.push_activity(activity, cx);
                self.save_library();
                cx.notify();
            }
            Err(error) => {
                self.error = Some(format!("{}: {error}", path.display()));
                cx.notify();
            }
        }
    }

    fn save_library(&mut self) {
        let Some(path) = self.library_path.clone() else {
            return;
        };
        if let Err(error) = fitbox_core::save_library(&self.library_index, &path) {
            if self.error.is_none() {
                self.error = Some(format!("library: {error}"));
            }
        }
    }

    fn ensure_search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search_input.is_some() {
            return;
        }
        let placeholder = i18n::tr(
            self.language,
            "搜索文件名、运动或设备",
            "Search file, sport, or device",
        );
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        cx.subscribe(&input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().trim().to_ascii_lowercase();
                cx.notify();
            }
        })
        .detach();
        self.search_input = Some(input);
    }

    fn matches_search(&self, session: &Session) -> bool {
        let query = self.search_query.as_str();
        if query.is_empty() {
            return true;
        }
        let sport = i18n::sport_label(self.language, session.activity.sport);
        let start_time = session
            .activity
            .start_time
            .map(|time| time.to_rfc3339())
            .unwrap_or_default();
        let values = [
            session.title().to_ascii_lowercase(),
            session.activity.file_name.to_ascii_lowercase(),
            sport.to_ascii_lowercase(),
            session
                .activity
                .device_name
                .clone()
                .unwrap_or_default()
                .to_ascii_lowercase(),
            start_time.to_ascii_lowercase(),
        ];
        values.into_iter().any(|value| value.contains(query))
    }

    fn push_activity(&mut self, activity: Activity, cx: &mut Context<Self>) {
        let mut session = Session::new(activity);
        if session.apply_fields(&self.default_fields).is_err() {
            self.field_status = Some(preset::Notice::DefaultError);
        }
        let duration = session.duration;
        self.sessions.push(session);
        self.selected = Some(self.sessions.len() - 1);
        self.cloud = None;
        self.field_editor = None;
        self.export = None;
        self.scope = None;
        self.cursor = None;
        self.range = (0.0, duration.max(1.0));
        self.selection = None;
        self.dragging = false;
        self.map.fitted = None;
        self.compare_cursor = None;
        self.error = None;
        cx.notify();
    }

    fn open_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            let is_fit = path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("fit"))
                .unwrap_or(false);
            let snapshot = path.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(".strava.json")
            });
            if (is_fit || snapshot) && path.is_file() {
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
                        .add_filter("Strava (*.strava.json)", &["json"])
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
        self.cloud = None;
        self.export = None;
        self.field_editor = None;
        self.scope = None;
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

    fn current_segment(&self) -> Option<&SessionSegment> {
        let session = self.current()?;
        self.scope.and_then(|index| session.segment(index))
    }

    fn scope_origin(&self) -> f64 {
        self.current_segment()
            .map(|segment| segment.start_t)
            .unwrap_or(0.0)
    }

    fn select_scope(&mut self, scope: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.current() else {
            return;
        };
        let scope =
            scope.filter(|index| *index < session.segments.len() && session.segments.len() > 1);
        let (start, end) = scope
            .and_then(|index| session.segment(index))
            .map(|segment| (segment.start_t, segment.end_t))
            .unwrap_or((0.0, session.duration));
        self.scope = scope;
        self.range = (start, end.max(start + 1.0));
        if self.export.is_some() {
            self.open_export(window, cx);
        }
        self.cursor = None;
        self.selection = None;
        self.dragging = false;
        self.map.fitted = None;
        self.compare_cursor = None;
        cx.notify();
    }

    fn comparison_index(&self) -> Option<usize> {
        let selected = self.selected?;
        if self.sessions.len() < 2 {
            return None;
        }
        self.compare_with
            .filter(|index| *index < self.sessions.len() && *index != selected)
            .or_else(|| {
                self.sessions
                    .iter()
                    .enumerate()
                    .find_map(|(index, _)| (index != selected).then_some(index))
            })
    }

    fn cycle_comparison(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.selected else {
            return;
        };
        if self.sessions.len() < 2 {
            return;
        }
        let current = self.comparison_index().unwrap_or(selected);
        let mut next = current;
        for _ in 0..self.sessions.len() {
            next = (next + 1) % self.sessions.len();
            if next != selected {
                break;
            }
        }
        self.compare_with = Some(next);
        self.compare_cursor = None;
        cx.notify();
    }

    fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.current() {
            self.range = self
                .current_segment()
                .map(|segment| (segment.start_t, segment.end_t.max(segment.start_t + 1.0)))
                .unwrap_or((0.0, session.duration.max(1.0)));
            self.selection = None;
            self.map.fitted = None;
            self.map.fitted_size = None;
            self.map.manual = false;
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
        let bounds = self.map_bounds.lock().ok().and_then(|slot| slot.clone());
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
        // A deliberate pan/zoom should survive panel resizes; switching file
        // or scope still resets `fitted` and frames the new route.
        if self.map.fitted != Some(index) || (size_changed && !self.map.manual) {
            let bounds = self
                .current_segment()
                .and_then(|segment| segment.track_bounds)
                .or(session.track_bounds);
            self.map.fit(index, bounds, width, height);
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

    fn map_spec(&self) -> Option<MapSpec> {
        let session = self.current()?;
        let segment = self.current_segment();
        let track = segment
            .map(|segment| segment.track.clone())
            .unwrap_or_else(|| session.track.clone());
        let values: Arc<Vec<f32>> = Arc::new(
            track
                .iter()
                .map(|point| {
                    segment
                        .map(|segment| {
                            segment.metric_norm(&session.activity, self.map_metric, point.index)
                        })
                        .unwrap_or_else(|| session.metric_norm(self.map_metric, point.index))
                        as f32
                })
                .collect(),
        );
        let lap_starts: Arc<Vec<usize>> = Arc::new(
            session
                .activity
                .laps
                .iter()
                .filter(|lap| {
                    self.scope.is_none_or(|scope| {
                        lap.session_index
                            .is_none_or(|lap_session| lap_session == scope)
                    })
                })
                .filter_map(|lap| {
                    let position = track.partition_point(|point| point.index < lap.record_start);
                    (position < track.len() && track[position].index == lap.record_start)
                        .then_some(position)
                })
                .collect(),
        );
        let cursor_index = self
            .cursor
            .and_then(|t| session.record_index_at(t))
            .and_then(|record| {
                let position = track.partition_point(|point| point.index < record);
                (position < track.len() && track[position].index == record).then_some(position)
            });
        Some(MapSpec {
            zoom: self.map.zoom,
            center: self.map.center,
            tiles: Arc::new(self.map.tiles.clone()),
            track,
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
            self.map.manual = true;
            let (width, height) = self.map_viewport();
            self.map.center = center;
            self.map.pan(dx, dy, width, height);
            cx.notify();
        }
    }

    fn on_map_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let was_click = self.map.drag.is_some() && !self.map.moved;
        self.map.drag = None;
        if was_click {
            self.pick_track_point(event.position, cx);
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
        self.map
            .zoom_by(if delta < 0.0 { 1 } else { -1 }, anchor, width, height);
        self.map.manual = true;
        cx.notify();
    }

    /// Move the cursor to the track point nearest to the pointer.
    fn pick_track_point(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(session) = self.current() else {
            return;
        };
        let Some(bounds) = self.map_bounds.lock().ok().and_then(|slot| slot.clone()) else {
            return;
        };
        let width = f32::from(bounds.size.width).max(50.0);
        let height = f32::from(bounds.size.height).max(50.0);
        let Some(spec) = self.map_spec() else {
            return;
        };
        let pointer = (
            f32::from(position.x - bounds.origin.x),
            f32::from(position.y - bounds.origin.y),
        );
        let mut best: Option<(f32, usize)> = None;
        let track = self
            .current_segment()
            .map(|segment| segment.track.clone())
            .unwrap_or_else(|| session.track.clone());
        for (index, point) in track.iter().enumerate() {
            let (x, y) = spec.project_point(point.lat, point.lon, width, height);
            let distance = (x - pointer.0).powi(2) + (y - pointer.1).powi(2);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, index));
            }
        }
        if let Some((distance, index)) = best {
            if distance <= 30.0 * 30.0 {
                self.cursor = Some(track[index].t);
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

    fn metric_tile(label: &str, value: String, unit: &str, cx: &App, compact: bool) -> AnyElement {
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
                    .child(
                        div()
                            .when(compact, |this| this.text_xl())
                            .when(!compact, |this| this.text_2xl())
                            .font_semibold()
                            .truncate()
                            .child(value),
                    )
                    .when(!unit.is_empty(), |this| {
                        this.child(div().text_xs().text_color(muted).child(unit.to_string()))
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

    fn data_stat_card(
        label: &str,
        value: String,
        unit: &str,
        detail: String,
        cx: &App,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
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
                    .child(div().text_lg().font_semibold().truncate().child(value))
                    .when(!unit.is_empty(), |this| {
                        this.child(div().text_xs().text_color(muted).child(unit.to_string()))
                    }),
            )
            .child(div().text_xs().text_color(muted).truncate().child(detail))
            .into_any_element()
    }

    fn channel_tint(source: ChannelSource) -> Hsla {
        match source {
            ChannelSource::Native | ChannelSource::Strava => theme::hex(theme::SPEED),
            ChannelSource::Developer => theme::hex(0xA78BFA),
            ChannelSource::Hrv => theme::hex(theme::HEART_RATE),
            ChannelSource::Derived => theme::hex(theme::CADENCE),
            ChannelSource::Estimated => theme::hex(theme::TEMPERATURE),
        }
    }

    fn channel_row(&self, channel: &ChannelDescriptor, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let tint = Self::channel_tint(channel.source);
        let name = i18n::channel_name(self.language, channel);
        let source = i18n::channel_source_label(self.language, channel.source);
        let coverage_text = channel
            .coverage
            .map(format::percent)
            .unwrap_or_else(|| i18n::tr(self.language, "聚合", "Aggregate").to_string());
        let sample_text = match (channel.sample_count, channel.expected_samples) {
            (count, Some(expected)) => format!("{count} / {expected}"),
            (count, None) => {
                if self.language == Language::Chinese {
                    format!("{count} 个 RR 样本")
                } else {
                    format!("{count} RR samples")
                }
            }
        };
        let bar_share = if channel.has_data() {
            channel.coverage.unwrap_or(1.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        h_flex()
            .w_full()
            .items_center()
            .gap_3()
            .py_1()
            .child(
                div()
                    .w(px(8.))
                    .h(px(8.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(tint),
            )
            .child(
                v_flex()
                    .w(px(190.))
                    .flex_shrink_0()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_xs().font_semibold().truncate().child(name))
                    .when(channel.developer_application.is_some(), |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .truncate()
                                .child(channel.developer_application.clone().unwrap_or_default()),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(88.))
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .bg(tint.opacity(0.14))
                    .text_xs()
                    .text_color(tint)
                    .child(source),
            )
            .child(
                div()
                    .w(px(60.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted)
                    .child(channel.unit.clone()),
            )
            .child(
                div()
                    .w(px(104.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted)
                    .child(sample_text),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(6.))
                    .rounded_full()
                    .bg(cx.theme().background)
                    .when(bar_share > 0.0, |this| {
                        this.child(
                            div()
                                .h_full()
                                .min_w(px(2.))
                                .rounded_full()
                                .bg(tint)
                                .w(relative(bar_share as f32)),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(58.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_right()
                    .text_color(if channel.has_data() {
                        cx.theme().foreground
                    } else {
                        muted
                    })
                    .child(coverage_text),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn insight_card(
        id: &'static str,
        title: String,
        body: String,
        tag: &'static str,
        color: Hsla,
        action: InsightAction,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        h_flex()
            .id(id)
            .flex_1()
            .min_w(px(230.))
            .items_start()
            .gap_3()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(color.opacity(0.26))
            .bg(cx.theme().tab_bar)
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _event: &ClickEvent, _window, cx| match action {
                    InsightAction::AnalysisRange(start, end) => {
                        this.range = (start, end.max(start + 1.0));
                        this.selection = Some((start, end));
                        this.tab = Tab::Analysis;
                        cx.notify();
                    }
                    InsightAction::Open(tab) => {
                        this.tab = tab;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .bg(color.opacity(0.16))
                    .text_xs()
                    .font_semibold()
                    .text_color(color)
                    .child(tag),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_sm().font_semibold().truncate().child(title))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(body),
                    ),
            )
            .into_any_element()
    }

    fn insight_cards(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let segment = self.current_segment();
        let summary = segment
            .map(|segment| &segment.summary)
            .unwrap_or(&session.summary);
        let intervals = segment
            .map(|segment| segment.intervals.as_slice())
            .unwrap_or(session.intervals.as_slice());
        let power_curve = segment
            .map(|segment| segment.power_curve.as_slice())
            .unwrap_or(session.power_curve.as_slice());
        let language = self.language;
        let health = &session.channels.health;
        let mut cards = Vec::new();

        // Evidence card 1: the strongest explainable work interval, or a best
        // sustained effort when no automatic interval passes the threshold.
        if let Some(interval) = intervals.iter().max_by(|a, b| {
            a.avg_power
                .unwrap_or(a.avg_heart_rate.unwrap_or(0.0))
                .partial_cmp(&b.avg_power.unwrap_or(b.avg_heart_rate.unwrap_or(0.0)))
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let output = interval
                .avg_power
                .map(|value| format!("{} W", format::integer(value)))
                .or_else(|| {
                    interval
                        .avg_heart_rate
                        .map(|value| format!("{} bpm", format::integer(value)))
                })
                .unwrap_or_else(|| i18n::tr(language, "无功率/心率", "No power/HR").to_string());
            let title = if language == Language::Chinese {
                format!("{} · 关键区间", interval.label)
            } else {
                format!("{} · key interval", interval.label)
            };
            let body = if language == Language::Chinese {
                format!(
                    "{}–{} · {} · {output} · 置信度 {}%",
                    format::duration(interval.start_t),
                    format::duration(interval.end_t),
                    format::duration(interval.duration),
                    interval.confidence
                )
            } else {
                format!(
                    "{}–{} · {} · {output} · {}% confidence",
                    format::duration(interval.start_t),
                    format::duration(interval.end_t),
                    format::duration(interval.duration),
                    interval.confidence
                )
            };
            cards.push(Self::insight_card(
                "insight-interval",
                title,
                body,
                i18n::tr(language, "区间", "Interval"),
                theme::hex(theme::POWER),
                InsightAction::AnalysisRange(interval.start_t, interval.end_t),
                cx,
            ));
        } else if let Some(effort) = power_curve
            .iter()
            .find(|effort| effort.seconds == 300)
            .or_else(|| power_curve.last())
        {
            let title = if language == Language::Chinese {
                format!("{} 最佳输出", format::duration(effort.seconds as f64))
            } else {
                format!("Best {} effort", format::duration(effort.seconds as f64))
            };
            let body = if language == Language::Chinese {
                format!(
                    "{} W · 起点 {} · 点击从时间轴定位",
                    format::integer(effort.value),
                    format::duration(effort.start_t)
                )
            } else {
                format!(
                    "{} W · starts at {} · click to inspect the timeline",
                    format::integer(effort.value),
                    format::duration(effort.start_t)
                )
            };
            cards.push(Self::insight_card(
                "insight-best-effort",
                title,
                body,
                "PDC",
                theme::hex(theme::POWER),
                InsightAction::AnalysisRange(
                    effort.start_t,
                    effort.start_t + effort.seconds as f64,
                ),
                cx,
            ));
        }

        // Evidence card 2: training load with explicit threshold provenance, or
        // a factual HR summary when power/TSS cannot be calculated.
        if let Some(tss) = summary.tss {
            let source = match session.athlete.ftp_source {
                ValueSource::FromFile => i18n::tr(language, "来自文件 FTP", "FTP from file"),
                ValueSource::Estimated => i18n::tr(language, "FTP 自动估算", "estimated FTP"),
                ValueSource::User => i18n::tr(language, "手动 FTP", "manual FTP"),
            };
            let title = i18n::tr(language, "训练负荷估算", "Estimated training load").to_string();
            let body = format!(
                "{tss} TSS · IF {} · {source}",
                summary
                    .intensity_factor
                    .map(|value| format!("{value:.2}"))
                    .unwrap_or_else(|| "--".to_string())
            );
            cards.push(Self::insight_card(
                "insight-load",
                title,
                body,
                "TSS",
                theme::hex(theme::TEMPERATURE),
                InsightAction::Open(Tab::Zones),
                cx,
            ));
        } else if let (Some(avg), Some(max)) = (summary.avg_heart_rate, summary.max_heart_rate) {
            let title = i18n::tr(language, "心率区间依据", "Heart-rate evidence").to_string();
            let body = if language == Language::Chinese {
                format!(
                    "平均 {} bpm · 最高 {} bpm · 最高心率由记录峰值估算，非医学评估",
                    format::integer(avg),
                    format::integer(max)
                )
            } else {
                format!(
                    "Avg {} bpm · max {} bpm · max HR estimated from observed peak, not a medical assessment",
                    format::integer(avg),
                    format::integer(max)
                )
            };
            cards.push(Self::insight_card(
                "insight-heart-rate",
                title,
                body,
                "HR",
                theme::hex(theme::HEART_RATE),
                InsightAction::Open(Tab::Zones),
                cx,
            ));
        }

        // Evidence card 3: trust and completeness. Warnings win over optional
        // HRV/event context so the user sees what could change interpretation.
        if let Some(issue) = health
            .issues
            .iter()
            .find(|issue| !matches!(issue.severity, HealthSeverity::Info))
        {
            let title = i18n::health_issue_label(language, issue.code).to_string();
            let detail = health_issue_detail(language, issue, health);
            let body = if language == Language::Chinese {
                format!("{} · 点击进入数据健康中心", detail)
            } else {
                format!("{} · open Data health for evidence", detail)
            };
            cards.push(Self::insight_card(
                "insight-health",
                title,
                body,
                i18n::tr(language, "质量", "Quality"),
                theme::hex(theme::TEMPERATURE),
                InsightAction::Open(Tab::Data),
                cx,
            ));
        } else if let Some(hrv) = &session.channels.hrv {
            let title = i18n::tr(language, "HRV 数据可用", "HRV available").to_string();
            let body = if language == Language::Chinese {
                format!(
                    "{} 个 RR 样本 · SDNN {} ms · RMSSD {} ms · 独立轨道，不与 record 混轴",
                    hrv.rr_count,
                    hrv.sdnn_ms
                        .map(|value| format!("{value:.1}"))
                        .unwrap_or_else(|| "--".to_string()),
                    hrv.rmssd_ms
                        .map(|value| format!("{value:.1}"))
                        .unwrap_or_else(|| "--".to_string())
                )
            } else {
                format!(
                    "{} RR samples · SDNN {} ms · RMSSD {} ms · separate track, never mixed with records",
                    hrv.rr_count,
                    hrv.sdnn_ms
                        .map(|value| format!("{value:.1}"))
                        .unwrap_or_else(|| "--".to_string()),
                    hrv.rmssd_ms
                        .map(|value| format!("{value:.1}"))
                        .unwrap_or_else(|| "--".to_string())
                )
            };
            cards.push(Self::insight_card(
                "insight-hrv",
                title,
                body,
                "HRV",
                theme::hex(theme::SPEED),
                InsightAction::Open(Tab::Data),
                cx,
            ));
        } else {
            let title = i18n::tr(language, "数据完整性", "Data integrity").to_string();
            let interval = health
                .median_interval
                .map(|value| format!("{value:.1} s"))
                .unwrap_or_else(|| "--".to_string());
            let body = if language == Language::Chinese {
                format!(
                    "质量 {}% · {} 个通道有数据 · 中位采样间隔 {interval}",
                    health.quality_score, health.present_channels
                )
            } else {
                format!(
                    "{}% quality · {} channels with data · median interval {interval}",
                    health.quality_score, health.present_channels
                )
            };
            cards.push(Self::insight_card(
                "insight-data",
                title,
                body,
                i18n::tr(language, "质量", "Quality"),
                theme::hex(theme::CADENCE),
                InsightAction::Open(Tab::Data),
                cx,
            ));
        }

        h_flex()
            .w_full()
            .items_stretch()
            .gap_3()
            .children(cards)
            .into_any_element()
    }

    fn interval_rows(&self, intervals: &[Interval], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let language = self.language;
        let muted = cx.theme().muted_foreground;
        intervals
            .iter()
            .map(|interval| {
                let id = interval.id;
                let start_t = interval.start_t;
                let end_t = interval.end_t;
                let duration = format::duration(interval.duration);
                let average_power = interval
                    .avg_power
                    .map(|value| format!("{} W", format::integer(value)))
                    .unwrap_or_else(|| "--".to_string());
                let normalized = interval
                    .normalized_power
                    .map(|value| format!("{} W", format::integer(value)))
                    .unwrap_or_else(|| "--".to_string());
                let heart_rate = interval
                    .avg_heart_rate
                    .map(|value| format!("{} bpm", format::integer(value)))
                    .unwrap_or_else(|| "--".to_string());
                let confidence = interval.confidence as f32 / 100.0;
                let evidence = interval
                    .evidence
                    .first()
                    .map(|code| i18n::evidence_label(language, code))
                    .unwrap_or("");
                let subtitle = if evidence.is_empty() {
                    i18n::interval_source_label(language, interval.source).to_string()
                } else {
                    format!(
                        "{} · {}",
                        i18n::interval_source_label(language, interval.source),
                        evidence
                    )
                };
                let confidence_color = if interval.confidence >= 75 {
                    theme::hex(theme::CADENCE)
                } else if interval.confidence >= 50 {
                    theme::hex(theme::POWER)
                } else {
                    theme::hex(theme::HEART_RATE)
                };
                h_flex()
                    .id(("detected-interval", id))
                    .w_full()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background.opacity(0.42))
                    .cursor_pointer()
                    .child(
                        v_flex()
                            .w(px(136.))
                            .flex_shrink_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .child(interval.label.clone()),
                            )
                            .child(div().text_xs().text_color(muted).truncate().child(subtitle)),
                    )
                    .child(
                        v_flex()
                            .w(px(112.))
                            .flex_shrink_0()
                            .gap_1()
                            .child(div().text_xs().font_semibold().child(format!(
                                "{} – {}",
                                format::duration(start_t),
                                format::duration(end_t)
                            )))
                            .child(div().text_xs().text_color(muted).child(duration)),
                    )
                    .child(Self::cell(average_power, 78.0, true, cx))
                    .child(Self::cell(normalized, 78.0, false, cx))
                    .child(Self::cell(heart_rate, 84.0, false, cx))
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
                                    .min_w(px(2.))
                                    .rounded_full()
                                    .bg(confidence_color)
                                    .w(relative(confidence)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(42.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_right()
                            .font_semibold()
                            .child(format!("{}%", interval.confidence)),
                    )
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.range = (start_t, end_t.max(start_t + 1.0));
                        this.tab = Tab::Analysis;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }
    fn overview_hero(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let segment = self.current_segment();
        let s = segment
            .map(|segment| &segment.summary)
            .unwrap_or(&session.summary);
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let pace = segment.map(|segment| segment.pace).unwrap_or(session.pace);
        let health = &session.channels.health;
        let score_color = if health.quality_score >= 85 {
            theme::hex(theme::CADENCE)
        } else if health.quality_score >= 70 {
            theme::hex(theme::ACCENT)
        } else {
            theme::hex(theme::HEART_RATE)
        };
        let declared_segments = session.activity.sessions.len();
        let segment_badge = if let Some(segment) = segment {
            Some(format!(
                "S{} · {}",
                segment.index + 1,
                i18n::sport_label(language, segment.sport)
            ))
        } else if declared_segments > 1 {
            Some(if language == Language::Chinese {
                format!("{declared_segments} 段 Session")
            } else {
                format!("{declared_segments} sessions")
            })
        } else {
            None
        };
        let map_height = (self.overview_top_height - 124.0).max(80.0);
        let compact = self.overview_top_height < 344.0;
        let speed_label = if pace {
            i18n::tr(language, "平均配速", "Avg pace")
        } else {
            i18n::tr(language, "平均速度", "Avg speed")
        };
        let speed_unit = if pace { "/km" } else { "km/h" };
        let speed_value = s
            .avg_speed
            .map(|v| {
                if pace {
                    format::pace(v)
                } else {
                    format::speed(v)
                }
            })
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
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .child(i18n::tr(language, "路线", "Route")),
                    )
                    .child(div().text_xs().text_color(muted).child(i18n::tr(
                        language,
                        "滚轮缩放 · 拖动平移",
                        "Scroll to zoom · Drag to pan",
                    ))),
            )
            .child(self.map_toolbar(cx))
            .child(div().flex_1().min_h_0().child(self.map_element(
                "map-overview",
                Some(map_height),
                cx,
            )));

        let load_unit = if intensity == "--" {
            "TSS".to_string()
        } else {
            format!("TSS · IF {intensity}")
        };
        let mut first_row = vec![Self::metric_tile(
            i18n::tr(language, "累计爬升", "Ascent"),
            optional(s.has_ascent.then_some(s.ascent), format::elevation),
            "m",
            cx,
            compact,
        )];
        let mut second_row = Vec::new();
        if s.avg_power.is_some() {
            first_row.push(Self::metric_tile(
                i18n::tr(language, "训练负荷", "Training load"),
                tss,
                &load_unit,
                cx,
                compact,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "平均心率", "Avg heart rate"),
                optional(s.avg_heart_rate, format::integer),
                "bpm",
                cx,
                compact,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "热量", "Calories"),
                calories,
                "kcal",
                cx,
                compact,
            ));
        } else {
            first_row.push(Self::metric_tile(
                i18n::tr(language, "平均心率", "Avg heart rate"),
                optional(s.avg_heart_rate, format::integer),
                "bpm",
                cx,
                compact,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "热量", "Calories"),
                calories,
                "kcal",
                cx,
                compact,
            ));
            second_row.push(Self::metric_tile(
                i18n::tr(language, "平均踏频", "Avg cadence"),
                optional(s.avg_cadence, format::integer),
                "rpm",
                cx,
                compact,
            ));
        }

        let metrics = v_flex()
            .w(px(320.))
            .h_full()
            .flex_shrink_0()
            .when(compact, |this| this.gap_2().p_2())
            .when(!compact, |this| this.gap_3().p_3())
            .border_l_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::tr(language, "距离", "Distance")),
                    )
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .when(compact, |this| this.text_xl())
                                    .when(!compact, |this| this.text_2xl())
                                    .font_semibold()
                                    .child(distance_label(s)),
                            )
                            .child(div().text_sm().text_color(muted).child("km")),
                    ),
            )
            .child(
                h_flex()
                    .gap_4()
                    .child(Self::metric_tile(
                        i18n::tr(language, "移动时间", "Moving time"),
                        moving_label(s),
                        "",
                        cx,
                        compact,
                    ))
                    .child(Self::metric_tile(
                        speed_label,
                        speed_value,
                        speed_unit,
                        cx,
                        compact,
                    )),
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
                    .child(div().text_xs().font_semibold().child(i18n::tr(
                        self.language,
                        "活动概览",
                        "Activity overview",
                    )))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(segment_badge.is_some(), |this| {
                                this.child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(theme::hex(theme::ALTITUDE).opacity(0.16))
                                        .text_xs()
                                        .text_color(theme::hex(theme::ALTITUDE))
                                        .child(segment_badge.unwrap_or_default()),
                                )
                            })
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(score_color.opacity(0.14))
                                    .text_xs()
                                    .text_color(score_color)
                                    .child(format!(
                                        "{} {}%",
                                        i18n::tr(language, "数据质量", "Quality"),
                                        health.quality_score
                                    )),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(theme::hex(theme::ACCENT).opacity(0.14))
                                    .text_xs()
                                    .text_color(theme::hex(theme::ACCENT))
                                    .child(if session.activity.strava.is_some() {
                                        "Strava"
                                    } else {
                                        "FIT"
                                    }),
                            ),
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
        ids: &[&str],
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
                .child(i18n::tr(
                    language,
                    "把鼠标移到图表上查看该时刻的数值；在图表上拖动可放大，双击还原",
                    "Hover charts for values; drag to zoom and double-click to reset",
                ))
                .into_any_element();
        };
        let Some(index) = session.record_index_at(cursor) else {
            return div().into_any_element();
        };
        let record = &session.activity.records[index];
        let pace = self
            .current_segment()
            .map(|segment| segment.pace)
            .unwrap_or(session.pace);
        let mut items = vec![
            (
                i18n::tr(language, "时间", "Time").to_string(),
                format::duration((cursor - self.scope_origin()).max(0.0)),
                String::new(),
            ),
            (
                i18n::tr(language, "距离", "Distance").to_string(),
                record.distance.map(format::distance_km).unwrap_or_default(),
                "km".to_string(),
            ),
        ];
        if let Some(speed) = record.speed {
            items.push((
                if pace {
                    i18n::tr(language, "配速", "Pace")
                } else {
                    i18n::tr(language, "速度", "Speed")
                }
                .to_string(),
                if pace {
                    format::pace(speed)
                } else {
                    format::speed(speed)
                },
                if pace { "/km" } else { "km/h" }.to_string(),
            ));
        }
        for (label, value, unit) in [
            (i18n::tr(language, "功率", "Power"), record.power, "W"),
            (
                i18n::tr(language, "心率", "Heart rate"),
                record.heart_rate,
                "bpm",
            ),
            (i18n::tr(language, "踏频", "Cadence"), record.cadence, "rpm"),
            (i18n::tr(language, "海拔", "Altitude"), record.altitude, "m"),
        ] {
            if let Some(value) = value {
                items.push((label.to_string(), format::integer(value), unit.to_string()));
            }
        }
        for sample in &record.developer_fields {
            items.push((
                format!("{} · DEV", sample.name),
                format::one_decimal(sample.value),
                String::new(),
            ));
        }
        for field in session
            .series
            .iter()
            .filter(|s| s.id.starts_with("derived:"))
        {
            let value = field
                .points
                .get(index)
                .map(|p| p.1)
                .filter(|v| v.is_finite());
            items.push((
                format!(
                    "{} · {}",
                    i18n::series_label(language, &field.id),
                    i18n::channel_source_label(language, field.source)
                ),
                value
                    .map(|v| field.format(v, false))
                    .unwrap_or_else(|| "--".into()),
                field.unit.clone(),
            ));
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
                    .when(!unit.is_empty(), |this| {
                        this.child(div().text_xs().text_color(muted).child(unit))
                    })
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
        let title = i18n::series_label(language, &series.id);
        let source = i18n::channel_source_label(language, series.source);
        v_flex()
            .h(px(height))
            .child(
                h_flex()
                    .px_2()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(match series.unit_label(pace) {
                        "" => title,
                        unit => format!("{title} ({unit})"),
                    })
                    .when(series.source != ChannelSource::Native, |this| {
                        this.child(
                            div()
                                .px_1()
                                .rounded_sm()
                                .bg(Self::channel_tint(series.source).opacity(0.16))
                                .text_color(Self::channel_tint(series.source))
                                .child(source),
                        )
                    }),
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

    fn charts_column(&self, ids: &[&str], height: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let segment = self.current_segment();
        let mut marks: Vec<f64> = session
            .activity
            .laps
            .iter()
            .filter(|lap| {
                self.scope.is_none_or(|scope| {
                    lap.session_index
                        .is_none_or(|lap_session| lap_session == scope)
                })
            })
            .map(|lap| lap.start_t)
            .collect();
        let intervals = segment
            .map(|segment| segment.intervals.as_slice())
            .unwrap_or(session.intervals.as_slice());
        for interval in intervals {
            marks.push(interval.start_t);
            marks.push(interval.end_t);
        }
        marks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        marks.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        let lap_marks: Arc<Vec<f64>> = Arc::new(marks);
        let event_marks: Arc<Vec<f64>> = Arc::new(
            session
                .activity
                .events
                .iter()
                .filter_map(|event| event.t)
                .filter(|t| {
                    segment
                        .map(|segment| *t >= segment.start_t && *t <= segment.end_t)
                        .unwrap_or(true)
                })
                .collect(),
        );
        let pace = segment.map(|segment| segment.pace).unwrap_or(session.pace);
        let scope_bounds = segment.map(|segment| (segment.start_t, segment.end_t));
        let visible_series: Vec<&Series> = ids
            .iter()
            .filter_map(|id| session.series.iter().find(|series| series.id == *id))
            .filter(|series| series.has_samples(scope_bounds))
            .collect();
        let visible_count = visible_series.len();
        let mut children = Vec::new();
        for (position, series) in visible_series.into_iter().enumerate() {
            let spec = ChartSpec {
                series: series.clone(),
                scope_bounds,
                x_min: self.range.0,
                x_max: self.range.1,
                cursor: self.cursor,
                selection: self.selection,
                lap_marks: lap_marks.clone(),
                event_marks: event_marks.clone(),
                time_origin: self.scope_origin(),
                colors: ChartColors::dark(),
                show_x_axis: position + 1 == visible_count,
                pace,
                empty_label: i18n::tr(self.language, "无数据", "No data"),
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
                cx.listener(|this, event: &MouseUpEvent, _window, cx| this.on_chart_up(event, cx)),
            )
            .children(children)
            .into_any_element()
    }

    fn map_canvas(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(spec) = self.map_spec() else {
            return div().into_any_element();
        };
        let cell = self.map_bounds.clone();
        let view = cx.weak_entity();
        canvas(
            move |bounds, window, _cx| {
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
                    // Bounds are only known during prepaint. Re-enter the view
                    // on the next frame so fitting and tile requests use the
                    // real map size instead of the fallback or prior tab size.
                    let view = view.clone();
                    window.on_next_frame(move |window, cx| {
                        view.update(cx, |this, cx| {
                            this.request_map_tiles(cx);
                            cx.notify();
                        })
                        .ok();
                        window.refresh();
                    });
                }
                bounds
            },
            move |bounds, _state, window, _cx| map_view::paint_map(&spec, bounds, window),
        )
        .size_full()
        .into_any_element()
    }

    fn map_element(
        &self,
        id: &'static str,
        height: Option<f32>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut container = div()
            .id(id)
            .w_full()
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
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .w_full()
                    .h_full()
                    .child(self.map_canvas(cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    this.on_map_down(event, cx)
                }),
            )
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                    this.on_map_move(event, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| this.on_map_up(event, cx)),
            )
            .on_scroll(
                cx.listener(|this, event: &ScrollEvent, _window, cx| this.on_map_scroll(event, cx)),
            )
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
                    .child("© Esri · HERE · Garmin · OpenStreetMap contributors"),
            )
            .into_any_element()
    }
    fn map_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let segment = self.current_segment();
        let muted = cx.theme().muted_foreground;
        let (low, high) = segment
            .map(|segment| segment.metric_range(self.map_metric))
            .unwrap_or_else(|| session.metric_range(self.map_metric));
        let pace = segment.map(|segment| segment.pace).unwrap_or(session.pace);
        h_flex()
            .gap_2()
            .items_center()
            .child(div().text_xs().text_color(muted).child(i18n::tr(
                self.language,
                "轨迹着色",
                "Track color",
            )))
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
            .child(div().text_xs().text_color(muted).child(format!(
                "{} {}",
                self.map_metric.format(low, pace),
                self.map_metric.unit(pace)
            )))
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
            .child(div().text_xs().text_color(muted).child(format!(
                "{} {}",
                self.map_metric.format(high, pace),
                self.map_metric.unit(pace)
            )))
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
                    .child(div().w(px(92.)).text_sm().child(format!(
                        "Z{} {}",
                        zone.index,
                        if power {
                            i18n::power_zone_name(self.language, zone.index)
                        } else {
                            i18n::heart_rate_zone_name(self.language, zone.index)
                        }
                    )))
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
                            .child(div().text_xs().font_semibold().child(format!(
                                "Z{} {}",
                                zone.index,
                                if power {
                                    i18n::power_zone_name(self.language, zone.index)
                                } else {
                                    i18n::heart_rate_zone_name(self.language, zone.index)
                                }
                            )))
                            .child(div().text_xs().text_color(muted).child(range)),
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
        let (power_zones, heart_rate_zones) = match self.current_segment() {
            Some(segment) => (
                segment.power_zones.as_ref(),
                segment.heart_rate_zones.as_ref(),
            ),
            None => (
                session.power_zones.as_ref(),
                session.heart_rate_zones.as_ref(),
            ),
        };
        let mut charts = Vec::new();
        if let Some(data) = power_zones {
            charts.push(self.zone_bar_chart(
                i18n::tr(self.language, "功率区间", "Power zones"),
                data,
                "W",
                true,
                cx,
            ));
        }
        if let Some(data) = heart_rate_zones {
            charts.push(self.zone_bar_chart(
                i18n::tr(self.language, "心率区间", "Heart-rate zones"),
                data,
                "bpm",
                false,
                cx,
            ));
        }
        if charts.is_empty() {
            return div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(i18n::tr(
                    self.language,
                    "该活动没有功率或心率数据，无法计算区间分布",
                    "This activity has no power or heart-rate data for zone analysis",
                ))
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
        let laps: Vec<_> = session
            .activity
            .laps
            .iter()
            .filter(|lap| {
                self.scope.is_none_or(|scope| {
                    lap.session_index
                        .is_none_or(|lap_session| lap_session == scope)
                })
            })
            .collect();
        let pace = self
            .current_segment()
            .map(|segment| segment.pace)
            .unwrap_or(session.pace);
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

        if laps.is_empty() {
            let scoped = self.scope.is_some();
            let title = i18n::tr(language, "此范围没有圈数据", "No laps in this range");
            let detail = if scoped {
                i18n::tr(
                    language,
                    "当前 Session 未声明 lap 消息。仍可在分析页查看完整时间轴与自动区间。",
                    "This session contains no native lap messages. The full timeline and detected intervals remain available in Analysis.",
                )
            } else {
                i18n::tr(
                    language,
                    "文件未声明 lap 消息。仍可在分析页查看完整时间轴与自动区间。",
                    "This file contains no native lap messages. The full timeline and detected intervals remain available in Analysis.",
                )
            };
            return div()
                .id("laps-scroll")
                .flex_1()
                .min_h_0()
                .p_4()
                .child(
                    v_flex()
                        .w_full()
                        .h_full()
                        .min_h(px(280.))
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .px_6()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().tab_bar)
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(theme::hex(theme::ACCENT).opacity(0.14))
                                .text_xs()
                                .font_semibold()
                                .text_color(theme::hex(theme::ACCENT))
                                .child("LAP"),
                        )
                        .child(div().text_lg().font_semibold().child(title))
                        .child(
                            div()
                                .max_w(px(560.))
                                .text_center()
                                .text_sm()
                                .text_color(muted)
                                .child(detail),
                        ),
                )
                .into_any_element();
        }

        let mut rows = vec![h_flex()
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
            .child(div().flex_1().text_xs().child(if use_power {
                i18n::tr(language, "相对功率", "Relative power")
            } else {
                i18n::tr(language, "相对速度", "Relative speed")
            }))
            .into_any_element()];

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
                            stats
                                .avg_power
                                .map(format::integer)
                                .unwrap_or_else(|| "--".into()),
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
                    .child(div().text_xs().text_color(muted).child(i18n::tr(
                        language,
                        "点击某一圈可把图表缩放到该圈，并在分析页查看",
                        "Click a lap to zoom the charts and open Analysis",
                    )))
                    .children(rows),
            )
            .into_any_element()
    }

    fn zones_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let athlete = &session.athlete;
        let segment = self.current_segment();
        let (intervals, power_zones, heart_rate_zones, power_curve) = match segment {
            Some(segment) => (
                segment.intervals.as_slice(),
                segment.power_zones.as_ref(),
                segment.heart_rate_zones.as_ref(),
                segment.power_curve.as_slice(),
            ),
            None => (
                session.intervals.as_slice(),
                session.power_zones.as_ref(),
                session.heart_rate_zones.as_ref(),
                session.power_curve.as_slice(),
            ),
        };
        let has_power = segment
            .map(|segment| {
                session.activity.records[segment.record_start..segment.record_end]
                    .iter()
                    .any(|record| record.power.is_some())
            })
            .unwrap_or_else(|| session.activity.has_power());
        let has_heart_rate = segment
            .map(|segment| {
                session.activity.records[segment.record_start..segment.record_end]
                    .iter()
                    .any(|record| record.heart_rate.is_some())
            })
            .unwrap_or_else(|| session.activity.has_heart_rate());
        let source_note = |source: ValueSource, estimated: &str| match source {
            ValueSource::FromFile => i18n::tr(language, "来自文件", "From file").to_string(),
            ValueSource::Estimated => estimated.to_string(),
            ValueSource::User => i18n::tr(language, "手动设置", "Manual").to_string(),
        };
        let ftp_text = athlete
            .ftp
            .map(|v| {
                let estimate = fitbox_core::metrics::ftp_estimate_basis(&session.power_curve)
                    .map(|(effort, factor)| {
                        let minutes = effort.seconds / 60;
                        let percent = factor * 100.;
                        if language == Language::Chinese {
                            format!("按最佳 {minutes} 分钟功率的 {percent:.0}% 估算")
                        } else {
                            format!("Estimated from {percent:.0}% of best {minutes}-minute power")
                        }
                    })
                    .unwrap_or_else(|| i18n::tr(language, "估算", "Estimated").into());
                let note = source_note(athlete.ftp_source, &estimate);
                if language == Language::Chinese {
                    format!("{v:.0} W（{note}）")
                } else {
                    format!("{v:.0} W ({note})")
                }
            })
            .unwrap_or_else(|| {
                if has_power {
                    i18n::tr(
                        language,
                        "文件未提供 FTP，持续功率数据不足以估算",
                        "No FTP in file and insufficient sustained power to estimate it",
                    )
                } else {
                    i18n::tr(language, "无功率数据", "No power data")
                }
                .to_string()
            });
        let max_hr_text = athlete
            .max_hr
            .map(|v| {
                let note = source_note(
                    athlete.max_hr_source,
                    i18n::tr(
                        language,
                        "取本次活动的最高心率",
                        "Observed maximum heart rate",
                    ),
                );
                if language == Language::Chinese {
                    format!("{v:.0} bpm（{note}）")
                } else {
                    format!("{v:.0} bpm ({note})")
                }
            })
            .unwrap_or_else(|| i18n::tr(language, "无心率数据", "No heart-rate data").to_string());

        let mut children = vec![v_flex()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(i18n::tr(language, "阈值", "Thresholds")),
            )
            .child(div().text_xs().text_color(muted).child(format!(
                "{}: {ftp_text}",
                i18n::tr(language, "功能阈值功率 FTP", "FTP")
            )))
            .child(div().text_xs().text_color(muted).child(format!(
                "{}: {max_hr_text}",
                i18n::tr(language, "最大心率", "Max heart rate")
            )))
            .into_any_element()];

        children.push(self.workout_review(session, intervals, cx));

        if !intervals.is_empty() {
            children.push(
                v_flex()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .child(
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(div().text_sm().font_semibold().child(i18n::tr(
                                language,
                                "检测区间",
                                "Detected intervals",
                            )))
                            .child(div().text_xs().text_color(muted).child(i18n::tr(
                                language,
                                "阈值以上持续 ≥ 3 分钟 · 20 秒跌出容差 · 点击定位",
                                "≥ 3 min above threshold · 20 s dip tolerance · Click to locate",
                            ))),
                    )
                    .children(self.interval_rows(intervals, cx))
                    .into_any_element(),
            );
        } else if has_power || has_heart_rate {
            let detail = if has_power && athlete.ftp.is_none() {
                i18n::tr(
                    language,
                    "缺少 FTP，无法自动检测功率区间。可在图表中手动选择时间段。",
                    "Power detection requires FTP. Select a time range on the chart to review it manually.",
                )
            } else if has_power {
                i18n::tr(
                    language,
                    "未检测到持续 3 分钟以上、高于 115% FTP 的功率区间",
                    "No power interval stayed above 115% FTP for at least 3 minutes",
                )
            } else {
                i18n::tr(
                    language,
                    "未检测到持续 3 分钟以上、高于 88% 最大心率的心率区间",
                    "No heart-rate interval stayed above 88% max HR for at least 3 minutes",
                )
            };
            children.push(
                div()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .text_xs()
                    .text_color(muted)
                    .child(detail)
                    .into_any_element(),
            );
        }

        if let Some(data) = power_zones {
            children.push(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(i18n::tr(
                        language,
                        "功率区间",
                        "Power zones",
                    )))
                    .children(self.zone_rows(data, "W", true, cx))
                    .into_any_element(),
            );
        }
        if let Some(data) = heart_rate_zones {
            children.push(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(i18n::tr(
                        language,
                        "心率区间",
                        "Heart-rate zones",
                    )))
                    .children(self.zone_rows(data, "bpm", false, cx))
                    .into_any_element(),
            );
        }
        if !power_curve.is_empty() {
            let peak = power_curve
                .iter()
                .map(|effort| effort.value)
                .fold(0.0, f64::max);
            let mut rows = vec![h_flex()
                .gap_3()
                .py_1()
                .text_color(muted)
                .child(Self::cell(
                    i18n::tr(language, "时长", "Duration").to_string(),
                    96.0,
                    false,
                    cx,
                ))
                .child(Self::cell(
                    i18n::tr(language, "平均功率", "Avg power").to_string(),
                    96.0,
                    false,
                    cx,
                ))
                .child(div().flex_1().text_xs().child(""))
                .into_any_element()];
            for effort in power_curve {
                let label = if effort.seconds < 60 {
                    if language == Language::Chinese {
                        format!("{} 秒", effort.seconds)
                    } else {
                        format!("{} sec", effort.seconds)
                    }
                } else if effort.seconds % 60 == 0 {
                    if language == Language::Chinese {
                        format!("{} 分钟", effort.seconds / 60)
                    } else {
                        format!("{} min", effort.seconds / 60)
                    }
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
                    .child(div().text_sm().font_semibold().child(i18n::tr(
                        language,
                        "最佳功率（平均最大功率）",
                        "Best power (best average)",
                    )))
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
        if self
            .raw_table
            .as_ref()
            .map(|(i, language, _)| (*i, *language))
            != Some((index, self.language))
        {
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

        let session = &self.sessions[index];
        let activity = &session.activity;
        let registry = &session.channels;
        let health = &registry.health;
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let segment = self.current_segment();
        let scope_origin = self.scope_origin();

        let declared_sessions = activity.sessions.len();
        let session_count = declared_sessions.max(1);
        let session_detail = if activity.strava.is_some() {
            i18n::tr(
                language,
                "Strava 数据流，单段显示",
                "Strava streams, shown as one segment",
            )
            .into()
        } else if declared_sessions > 0 {
            if language == Language::Chinese {
                format!("文件中声明 {declared_sessions} 个 session")
            } else {
                format!("{declared_sessions} declared session message(s)")
            }
        } else {
            i18n::tr(
                language,
                "未声明 session 消息，按 1 段显示",
                "No session message; treated as one segment",
            )
            .to_string()
        };
        let sampling_value = health
            .median_interval
            .map(|seconds| format!("{seconds:.1}"))
            .unwrap_or_else(|| "--".to_string());
        let sampling_detail = health
            .longest_gap
            .map(|seconds| {
                if language == Language::Chinese {
                    format!(
                        "最长间隔 {seconds:.1} s · 不规则 {0}",
                        health.irregular_gaps
                    )
                } else {
                    format!(
                        "Longest gap {seconds:.1} s · {} irregular",
                        health.irregular_gaps
                    )
                }
            })
            .unwrap_or_else(|| {
                i18n::tr(
                    language,
                    "样本不足，无法估计采样间隔",
                    "Not enough samples for cadence",
                )
                .to_string()
            });
        let cards = vec![
            Self::data_stat_card(
                i18n::tr(language, "数据质量", "Data quality"),
                health.quality_score.to_string(),
                "%",
                if activity.strava.is_some() {
                    i18n::tr(
                        language,
                        "来源为 Strava 活动数据流",
                        "Source is Strava activity streams",
                    )
                    .into()
                } else if language == Language::Chinese {
                    format!(
                        "{} 个原生 · {} 个开发者通道",
                        health.native_channels, health.developer_channels
                    )
                } else {
                    format!(
                        "{} native · {} developer channels",
                        health.native_channels, health.developer_channels
                    )
                },
                cx,
            ),
            Self::data_stat_card(
                i18n::tr(language, "Record 样本", "Record samples"),
                health.total_records.to_string(),
                i18n::tr(language, "条", "records"),
                if activity.records.is_empty() {
                    i18n::tr(language, "未发现 record 消息", "No record messages").to_string()
                } else {
                    i18n::tr(language, "按真实时间戳排序", "Sorted by real timestamps").to_string()
                },
                cx,
            ),
            Self::data_stat_card(
                i18n::tr(language, "平均覆盖率", "Average coverage"),
                format::percent(health.average_coverage),
                "",
                if language == Language::Chinese {
                    format!(
                        "{}/{} 个通道有数据",
                        health.present_channels,
                        registry.channels.len()
                    )
                } else {
                    format!(
                        "{}/{} channels with data",
                        health.present_channels,
                        registry.channels.len()
                    )
                },
                cx,
            ),
            Self::data_stat_card(
                i18n::tr(language, "采样间隔", "Sample interval"),
                sampling_value,
                "s",
                sampling_detail,
                cx,
            ),
            Self::data_stat_card(
                i18n::tr(language, "GPS 覆盖", "GPS coverage"),
                format::percent(health.gps_coverage),
                "",
                if health.gps_samples > 0 {
                    if language == Language::Chinese {
                        format!("{} 个定位点", health.gps_samples)
                    } else {
                        format!("{} position fixes", health.gps_samples)
                    }
                } else {
                    i18n::tr(language, "室内或未记录位置", "Indoor / no position").to_string()
                },
                cx,
            ),
            Self::data_stat_card(
                i18n::tr(language, "Session", "Sessions"),
                session_count.to_string(),
                i18n::tr(language, "段", "segments"),
                session_detail,
                cx,
            ),
        ];

        let issue_pills: Vec<AnyElement> = health
            .issues
            .iter()
            .map(|issue| {
                let color = match issue.severity {
                    HealthSeverity::Error => theme::hex(theme::HEART_RATE),
                    HealthSeverity::Warning => theme::hex(theme::TEMPERATURE),
                    HealthSeverity::Info => theme::hex(theme::SPEED),
                };
                let detail = health_issue_detail(language, issue, health);
                h_flex()
                    .gap_2()
                    .items_center()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .bg(color.opacity(0.12))
                    .text_xs()
                    .text_color(color)
                    .child(i18n::health_issue_label(language, issue.code))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("· {}", detail)),
                    )
                    .into_any_element()
            })
            .collect();

        let hrv_card = registry.hrv.as_ref().map(|hrv| {
            let parts = [
                if language == Language::Chinese {
                    format!("{} 个 RR 样本", hrv.rr_count)
                } else {
                    format!("{} RR samples", hrv.rr_count)
                },
                hrv.mean_rr_ms
                    .map(|v| format!("mean {:.0} ms", v))
                    .unwrap_or_else(|| "mean --".to_string()),
                hrv.rmssd_ms
                    .map(|v| format!("RMSSD {:.0} ms", v))
                    .unwrap_or_else(|| "RMSSD --".to_string()),
                hrv.sdnn_ms
                    .map(|v| format!("SDNN {:.0} ms", v))
                    .unwrap_or_else(|| "SDNN --".to_string()),
                hrv.avg_hr_bpm
                    .map(|v| format!("{:.0} bpm", v))
                    .unwrap_or_else(|| "-- bpm".to_string()),
            ];
            v_flex()
                .gap_1()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(theme::hex(theme::HEART_RATE).opacity(0.35))
                .bg(theme::hex(theme::HEART_RATE).opacity(0.08))
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme::hex(theme::HEART_RATE))
                                .child("HRV"),
                        )
                        .child(div().text_xs().text_color(muted).child(i18n::tr(
                            language,
                            "独立时间对象，不与逐秒记录混轴",
                            "Separate timeline object, never mixed with scalar records",
                        ))),
                )
                .child(div().text_xs().child(parts.join(" · ")))
                .into_any_element()
        });

        let sessions_card = (session.segments.len() > 1).then(|| {
            v_flex()
                .gap_1()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(theme::hex(theme::ALTITUDE).opacity(0.30))
                .bg(theme::hex(theme::ALTITUDE).opacity(0.07))
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme::hex(theme::ALTITUDE))
                                .child(i18n::tr(language, "FIT Sessions", "FIT Sessions")),
                        )
                        .child(div().text_xs().text_color(muted).child(i18n::tr(
                            language,
                            "每段使用独立记录范围与统计，不合成单次活动",
                            "Each segment keeps its own record range and statistics",
                        ))),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .children(session.segments.iter().map(|segment| {
                            div()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(cx.theme().background.opacity(0.55))
                                .text_xs()
                                .child(format!(
                                    "S{} · {} · {} · {} km",
                                    segment.index + 1,
                                    i18n::sport_label(language, segment.sport),
                                    moving_label(&segment.summary),
                                    distance_label(&segment.summary)
                                ))
                                .into_any_element()
                        })),
                )
                .into_any_element()
        });

        let mut events: Vec<_> = activity
            .events
            .iter()
            .filter(|event| {
                event.t.is_some_and(|t| {
                    segment
                        .map(|segment| t >= segment.start_t && t <= segment.end_t)
                        .unwrap_or(true)
                })
            })
            .filter_map(|event| event.t.map(|t| (t, event)))
            .collect();
        events.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let events_panel = (!events.is_empty()).then(|| {
            v_flex()
                .w_full()
                .gap_2()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(theme::hex(theme::SPEED).opacity(0.28))
                .bg(cx.theme().tab_bar)
                .child(
                    h_flex()
                        .w_full()
                        .items_baseline()
                        .justify_between()
                        .child(div().text_sm().font_semibold().child(i18n::tr(
                            language,
                            "事件时间线",
                            "Event timeline",
                        )))
                        .child(div().text_xs().text_color(muted).child(
                            if language == Language::Chinese {
                                format!("{} 个事件 · 图表中显示为青色标记", events.len())
                            } else {
                                format!("{} events · shown as teal markers on charts", events.len())
                            },
                        )),
                )
                .child(
                    div()
                        .id("fit-event-scroll")
                        .w_full()
                        .max_h(px(92.))
                        .overflow_y_scroll()
                        .child(v_flex().gap_1().children(events.iter().map(|(t, event)| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(cx.theme().background.opacity(0.38))
                                .text_xs()
                                .child(
                                    div()
                                        .w(px(70.))
                                        .font_semibold()
                                        .child(format::duration((*t - scope_origin).max(0.0))),
                                )
                                .child(
                                    div()
                                        .w(px(100.))
                                        .text_color(theme::hex(theme::SPEED))
                                        .child(event.category.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(muted)
                                        .child(event.kind.clone()),
                                )
                                .when_some(event.event_group, |this, group| {
                                    this.child(div().text_color(muted).child(format!("#{group}")))
                                })
                                .into_any_element()
                        }))),
                )
                .into_any_element()
        });

        let channel_rows: Vec<AnyElement> = registry
            .channels
            .iter()
            .map(|channel| self.channel_row(channel, cx))
            .collect();
        let active_channels = registry
            .channels
            .iter()
            .filter(|channel| channel.has_data())
            .count();

        let summary = if activity.strava.is_some() {
            i18n::tr(
                language,
                "平台数据流不包含原始 FIT 消息。",
                "Platform streams contain no raw FIT messages.",
            )
            .into()
        } else if language == Language::Chinese {
            format!(
                "共 {} 条消息、{} 个字段，文件大小 {}",
                activity.raw_messages.len(),
                activity
                    .raw_messages
                    .iter()
                    .map(|message| message.fields.len())
                    .sum::<usize>(),
                format!("{:.1} KB", activity.file_size as f64 / 1024.0)
            )
        } else {
            format!(
                "{} messages · {} fields · {}",
                activity.raw_messages.len(),
                activity
                    .raw_messages
                    .iter()
                    .map(|message| message.fields.len())
                    .sum::<usize>(),
                format!("{:.1} KB", activity.file_size as f64 / 1024.0)
            )
        };

        v_flex()
            .flex_1()
            .min_h_0()
            .p_4()
            .gap_3()
            .child(h_flex().w_full().gap_2().items_stretch().children(cards))
            .when(!issue_pills.is_empty(), |this| {
                this.child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .gap_2()
                        .children(issue_pills)
                        .child(Button::new("health-export")
                            .small().outline()
                            .label(i18n::tr(language, "裁剪与另存", "Trim and save as"))
                            .on_click(cx.listener(|this, _, window, cx| this.open_export(window, cx)))),
                )
            })
            .child(
                v_flex()
                    .w_full()
                    .flex_shrink_0()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .child(
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(
                                div().text_sm().font_semibold().child(i18n::tr(
                                    language,
                                    "通道注册表",
                                    "Channel registry",
                                )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(if language == Language::Chinese {
                                        format!(
                                            "{active_channels} 个有数据 · 缺失字段保留为空，不补 0"
                                        )
                                    } else {
                                        format!(
                                            "{active_channels} with data · missing fields stay empty, never zero-filled"
                                        )
                                    }),
                            ),
                    )
                    .when(hrv_card.is_some(), |this| {
                        this.child(hrv_card.unwrap_or_else(|| div().into_any_element()))
                    })
                    .when(sessions_card.is_some(), |this| {
                        this.child(sessions_card.unwrap_or_else(|| div().into_any_element()))
                    })
                    .child(
                        div()
                            .id("channel-registry-scroll")
                            .w_full()
                            .max_h(px(218.))
                            .overflow_y_scroll()
                            .child(v_flex().gap_1().children(channel_rows)),
                    ),
            )
            .when(events_panel.is_some(), |this| {
                this.child(events_panel.unwrap_or_else(|| div().into_any_element()))
            })
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(i18n::tr(language, "原始 FIT 消息", "Raw FIT messages")),
                    )
                    .child(div().text_xs().text_color(muted).child(summary)),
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
        let trends = fitbox_core::weekly_trends(&self.library_index.entries, 4);
        let trend_card = (!trends.is_empty()).then(|| {
            v_flex()
                .w_full()
                .gap_1()
                .p_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background.opacity(0.32))
                .child(
                    h_flex()
                        .w_full()
                        .items_baseline()
                        .justify_between()
                        .child(div().text_xs().font_semibold().child(i18n::tr(
                            language,
                            "周趋势",
                            "Weekly trend",
                        )))
                        .child(div().text_xs().text_color(muted).child(i18n::tr(
                            language,
                            "最近 4 周",
                            "Last 4 weeks",
                        ))),
                )
                .children(trends.iter().map(|trend| {
                    let power = trend
                        .max_power
                        .map(|value| format!("{} W", format::integer(value)))
                        .unwrap_or_else(|| "--".to_string());
                    h_flex()
                        .w_full()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(div().text_xs().text_color(muted).child(trend.short_label()))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().text_xs().child(format!("{}×", trend.activity_count)))
                                .child(div().text_xs().child(format!(
                                        "{} km",
                                        trend
                                            .distance_m
                                            .map(format::distance_km)
                                            .unwrap_or_else(|| "--".into())
                                    )))
                                .child(div().text_xs().child(power)),
                        )
                        .into_any_element()
                }))
                .into_any_element()
        });
        let climbs = self
            .current()
            .map(|session| fitbox_core::detect_climbs(&session.activity.records, 400.0, 20.0))
            .unwrap_or_default();
        let repeats = fitbox_core::repeated_routes(&self.library_index.entries);
        let route_card = if climbs.is_empty() && repeats.is_empty() {
            None
        } else {
            Some(
                v_flex()
                    .w_full()
                    .gap_1()
                    .p_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background.opacity(0.24))
                    .child(
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .child(div().text_xs().font_semibold().child(i18n::tr(
                                language,
                                "爬坡 / 路线",
                                "Climbs / routes",
                            )))
                            .child(div().text_xs().text_color(muted).child(i18n::tr(
                                language,
                                "本地估算",
                                "Local estimate",
                            ))),
                    )
                    .children(climbs.iter().take(3).map(|climb| {
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .gap_2()
                            .child(div().text_xs().child(format!(
                                "{} · {:.1}%",
                                format::distance(climb.length_m),
                                climb.avg_grade_percent
                            )))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!("{} VAM", format::integer(climb.vam_m_per_h))),
                            )
                            .into_any_element()
                    }))
                    .when(!repeats.is_empty(), |this| {
                        let label = if language == Language::Chinese {
                            format!("重复路线 {} 组", repeats.len())
                        } else {
                            format!("{} repeated routes", repeats.len())
                        };
                        this.child(div().text_xs().text_color(muted).child(label))
                    })
                    .into_any_element(),
            )
        };
        let equipment = fitbox_core::equipment_usage(&self.library_index.entries);
        let weather_ready = self.current().is_some_and(|session| {
            session.activity.has_gps() && session.activity.start_time.is_some()
        });
        let context_card = if equipment.is_empty() && !weather_ready {
            None
        } else {
            Some(
                v_flex()
                    .w_full()
                    .gap_1()
                    .p_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background.opacity(0.2))
                    .child(
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .child(div().text_xs().font_semibold().child(i18n::tr(
                                language,
                                "天气 / 装备",
                                "Weather / gear",
                            )))
                            .child(div().text_xs().text_color(muted).child(i18n::tr(
                                language,
                                "可选上下文",
                                "Optional context",
                            ))),
                    )
                    .children(equipment.iter().take(3).map(|usage| {
                        h_flex()
                            .w_full()
                            .items_baseline()
                            .justify_between()
                            .gap_2()
                            .child(div().text_xs().truncate().child(usage.name.clone()))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div().text_xs().child(format!("{}×", usage.activity_count)),
                                    )
                                    .child(div().text_xs().child(format!(
                                            "{} km",
                                            usage
                                                .distance_m
                                                .map(format::distance_km)
                                                .unwrap_or_else(|| "--".into())
                                        ))),
                            )
                            .into_any_element()
                    }))
                    .when(weather_ready, |this| {
                        this.child(div().text_xs().text_color(muted).child(i18n::tr(
                            language,
                            "天气源：Open-Meteo 无 Key",
                            "Weather source: keyless Open-Meteo",
                        )))
                    })
                    .into_any_element(),
            )
        };
        let export_card = self.current().map(|_| {
            v_flex()
                .w_full()
                .gap_1()
                .p_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background.opacity(0.16))
                .child(
                    h_flex()
                        .w_full()
                        .items_baseline()
                        .justify_between()
                        .child(div().text_xs().font_semibold().child(i18n::tr(
                            language,
                            "导出 / 修复",
                            "Export / repair",
                        )))
                        .child(div().text_xs().text_color(muted).child(i18n::tr(
                            language,
                            "原文件只读",
                            "Source is read-only",
                        ))),
                )
                .child(div().text_xs().child(i18n::tr(
                    language,
                    "JSON · CSV · GPX · PNG · 报告包",
                    "JSON · CSV · GPX · PNG · Report",
                )))
                .child(
                    Button::new("project-export")
                        .small()
                        .outline()
                        .label(i18n::tr(
                            language,
                            "裁剪预览与导出",
                            "Trim preview and export",
                        ))
                        .on_click(cx.listener(|this, _, window, cx| this.open_export(window, cx))),
                )
                .into_any_element()
        });
        let presets = fitbox_core::layout_presets();
        let preset_card = v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.12))
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child(i18n::tr(
                        language,
                        "布局预设",
                        "Layout presets",
                    )))
                    .child(div().text_xs().text_color(muted).child(i18n::tr(
                        language,
                        "报告 = 概览",
                        "Report = Overview",
                    ))),
            )
            .children(presets.iter().map(|preset| {
                let index = preset.tab_index;
                let selected = self.tab == Tab::from_index(index);
                let label = match preset.preset {
                    fitbox_core::WorkspacePreset::Overview => {
                        i18n::tr(language, "概览", "Overview")
                    }
                    fitbox_core::WorkspacePreset::Analyze => i18n::tr(language, "分析", "Analyze"),
                    fitbox_core::WorkspacePreset::Compare => i18n::tr(language, "对比", "Compare"),
                    fitbox_core::WorkspacePreset::Report => i18n::tr(language, "报告", "Report"),
                };
                div()
                    .id(format!("layout-preset-{}", preset.preset.code()))
                    .role(Role::Button)
                    .w_full()
                    .px_2()
                    .py_1()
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
                    .text_xs()
                    .font_semibold()
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.tab = Tab::from_index(index);
                        cx.notify();
                    }))
                    .into_any_element()
            }))
            .into_any_element();
        let derived_count = self.current().map_or(0, |s| s.formulas.len());
        let derived_card = v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.1))
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child(i18n::tr(
                        language,
                        "派生字段",
                        "Derived fields",
                    )))
                    .child(div().text_xs().text_color(muted).child(i18n::tr(
                        language,
                        "本地计算",
                        "On device",
                    ))),
            )
            .child(div().text_xs().child(if language == Language::Chinese {
                format!("此活动已添加 {derived_count} 个字段")
            } else {
                format!("{derived_count} fields added to this activity")
            }))
            .when(self.current().is_some(), |card| {
                card.child(
                    Button::new("project-formulas")
                        .outline()
                        .small()
                        .label(i18n::tr(language, "编辑派生字段", "Edit derived fields"))
                        .on_click(cx.listener(|this, _, window, cx| this.open_fields(window, cx))),
                )
            })
            .into_any_element();
        let cli_card = v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.08))
            .child(div().text_xs().font_semibold().child(i18n::tr(
                language,
                "CLI 批处理",
                "CLI batch processing",
            )))
            .child(div().text_xs().text_color(muted).child(i18n::tr(
                language,
                "fitbox-cli 支持批量报告与 --field 公式",
                "fitbox-cli supports batch reports and --field formulas",
            )))
            .into_any_element();
        let cloud_card = v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.06))
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child(i18n::tr(
                        language,
                        "云平台导入",
                        "Cloud imports",
                    )))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::tr(language, "可选", "Optional")),
                    ),
            )
            .child(self.cloud_button("project-cloud", cx))
            .into_any_element();
        let training_templates = fitbox_core::builtin_templates().len();
        let training_card = v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.04))
            .child(div().text_xs().font_semibold().child(i18n::tr(
                language,
                "训练模板",
                "Training templates",
            )))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(if language == Language::Chinese {
                        format!("{training_templates} 个内置结构模板")
                    } else {
                        format!("{training_templates} built-in structure templates")
                    }),
            )
            .when(self.current().is_some(), |card| {
                card.child(
                    Button::new("project-workout")
                        .outline()
                        .small()
                        .label(i18n::tr(language, "回顾训练", "Review workout"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tab = Tab::Zones;
                            cx.notify();
                        })),
                )
            })
            .into_any_element();
        let current_card =
            self.current().map(|session| {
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
                                    .child(div().text_xs().text_color(muted).truncate().child(
                                        localized_subtitle(language, session, self.tz_offset),
                                    )),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_4()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!("{} km", distance_label(&session.summary))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(moving_label(&session.summary)),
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
        for (index, session) in self
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, session)| self.matches_search(session))
        {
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
                                    .child(div().text_xs().text_color(muted).truncate().child(
                                        format!(
                                            "{} · {} · {} km",
                                            i18n::sport_label(language, session.activity.sport),
                                            moving_label(&session.summary),
                                            distance_label(&session.summary)
                                        ),
                                    )),
                            ),
                    )
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.select(index, cx)
                    }))
                    .into_any_element(),
            );
        }

        let visible_count = rows.len();
        let total_sessions = self.sessions.len();
        let empty_text = if total_sessions == 0 {
            i18n::tr(
                language,
                "拖入 FIT 文件，或点击右上角 +",
                "Drop a FIT file here or click +",
            )
        } else {
            i18n::tr(language, "没有匹配的活动", "No matching activities")
        };
        // The panel body is one scroll region, so the file list sizes to its
        // content instead of competing with the status cards for the height.
        let list = if rows.is_empty() {
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .text_xs()
                .text_color(muted)
                .child(empty_text)
                .into_any_element()
        } else {
            div()
                .id("loaded-activities")
                .w_full()
                .max_h(px(168.))
                .overflow_y_scrollbar()
                .child(v_flex().gap_1().p_2().children(rows))
                .into_any_element()
        };
        let status_toggle = h_flex()
            .id("project-status-toggle")
            .role(Role::Button)
            .aria_label(i18n::tr(
                language,
                "状态与功能卡片",
                "Status and feature cards",
            ))
            .w_full()
            .h(px(30.))
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px_3()
            .cursor_pointer()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.04))
            .child(div().text_xs().font_semibold().child(i18n::tr(
                language,
                "状态与功能",
                "Status & features",
            )))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(if self.project_status_expanded {
                        "▾"
                    } else {
                        "▸"
                    }),
            )
            .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                this.project_status_expanded = !this.project_status_expanded;
                cx.notify();
            }))
            .into_any_element();

        v_flex()
            .w(px(392.))
            .h_full()
            .flex_shrink_0()
            .min_h_0()
            .rounded_sm()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tab_bar)
            .overflow_hidden()
            .child(
                h_flex()
                    .h(px(32.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .child(i18n::tr(language, "项目", "Project")),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(muted).child(
                                if language == Language::Chinese && visible_count == total_sessions
                                {
                                    format!("{} 个文件", total_sessions)
                                } else if language == Language::Chinese {
                                    format!("{}/{} 个文件", visible_count, total_sessions)
                                } else if visible_count == total_sessions {
                                    format!("{} files", total_sessions)
                                } else {
                                    format!("{visible_count}/{total_sessions} files")
                                },
                            ))
                            .child(
                                div()
                                    .id("import-fit-plus")
                                    .role(Role::Button)
                                    .aria_label(i18n::tr(
                                        language,
                                        "选择 FIT 文件",
                                        "Choose FIT file",
                                    ))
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
                                    .on_click(cx.listener(
                                        |this, _event: &ClickEvent, _window, cx| {
                                            this.open_dialog(cx)
                                        },
                                    )),
                            ),
                    ),
            )
            // The panel has a fixed height, so everything below the header
            // lives in one scroll region. The status cards added in M0.4/M0.5
            // used to overflow the panel and paint over the analysis area.
            .child(
                div()
                    .id("project-panel-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .w_full()
                            .when_some(current_card, |this, card| this.child(card))
                            .child(status_toggle)
                            .when(self.project_status_expanded, |this| {
                                this.child(
                                    v_flex()
                                        .w_full()
                                        .when_some(trend_card, |this, card| this.child(card))
                                        .when_some(route_card, |this, card| this.child(card))
                                        .when_some(context_card, |this, card| this.child(card))
                                        .when_some(export_card, |this, card| this.child(card))
                                        .child(preset_card)
                                        .child(derived_card)
                                        .child(cli_card)
                                        .child(cloud_card)
                                        .child(training_card),
                                )
                            })
                            .child(h_flex().w_full().px_3().pb_2().pt_1().child(
                                if let Some(input) = self.search_input.as_ref() {
                                    Input::new(input)
                                        .id("project-search")
                                        .aria_label(i18n::tr(
                                            language,
                                            "搜索活动",
                                            "Search activities",
                                        ))
                                        .w_full()
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                },
                            ))
                            .child(
                                h_flex()
                                    .h(px(28.))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_between()
                                    .px_3()
                                    .border_b_1()
                                    .border_color(cx.theme().border)
                                    .child(div().text_xs().font_semibold().child(i18n::tr(
                                        language,
                                        "文件列表",
                                        "Files",
                                    )))
                                    .child(div().text_xs().text_color(muted).child(i18n::tr(
                                        language,
                                        "拖拽导入",
                                        "Drag to import",
                                    ))),
                            )
                            .child(list),
                    ),
            )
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
                let selected = self.cloud.is_none() && self.export.is_none() && tab == self.tab;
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
                        this.export = None;
                        this.cloud = None;
                        this.tab = tab;
                        cx.notify();
                    }))
                    .into_any_element()
            }))
            .into_any_element()
    }
    fn scope_selector(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.current() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let language = self.language;
        let all_selected = self.scope.is_none();
        let mut children = vec![div()
            .id("scope-all")
            .role(Role::Button)
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .text_xs()
            .font_semibold()
            .bg(if all_selected {
                theme::hex(theme::ACCENT).opacity(0.16)
            } else {
                transparent_black()
            })
            .text_color(if all_selected {
                theme::hex(theme::ACCENT)
            } else {
                muted
            })
            .child(i18n::tr(language, "全部", "All"))
            .on_click(cx.listener(|this, _event: &ClickEvent, window, cx| {
                this.select_scope(None, window, cx)
            }))
            .into_any_element()];
        for segment in &session.segments {
            let index = segment.index;
            let selected = self.scope == Some(index);
            let mut label = format!(
                "S{} · {}",
                index + 1,
                i18n::sport_label(language, segment.sport)
            );
            if let Some(sub_sport) = &segment.sub_sport {
                if !sub_sport.eq_ignore_ascii_case(segment.sport.label()) {
                    label.push_str(&format!(" {sub_sport}"));
                }
            }
            children.push(
                div()
                    .id(("scope-session", index))
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_xs()
                    .font_semibold()
                    .bg(if selected {
                        theme::hex(theme::ALTITUDE).opacity(0.18)
                    } else {
                        transparent_black()
                    })
                    .text_color(if selected {
                        theme::hex(theme::ALTITUDE)
                    } else {
                        muted
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _event: &ClickEvent, window, cx| {
                        this.select_scope(Some(index), window, cx)
                    }))
                    .into_any_element(),
            );
        }
        h_flex()
            .id("scope-selector")
            .items_center()
            .gap_1()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background.opacity(0.55))
            .child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(muted)
                    .child(i18n::tr(language, "范围", "Scope")),
            )
            .child(
                h_flex()
                    .max_w(px(360.))
                    .overflow_x_scrollbar()
                    .gap_1()
                    .children(children),
            )
            .into_any_element()
    }
    fn chart_zoomed(&self) -> bool {
        self.current().is_some_and(|session| {
            let (start, end) = self
                .current_segment()
                .map(|segment| (segment.start_t, segment.end_t.max(segment.start_t + 1.0)))
                .unwrap_or((0.0, session.duration.max(1.0)));
            (self.range.0 - start).abs() > 0.5 || (self.range.1 - end).abs() > 0.5
        })
    }

    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let zoomed = self.chart_zoomed() || self.map.manual;
        let has_multiple_segments = self
            .current()
            .is_some_and(|session| session.segments.len() > 1);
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
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3()
                    .child(self.tab_bar(cx))
                    .when(has_multiple_segments && self.cloud.is_none(), |this| {
                        this.child(self.scope_selector(cx))
                    }),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when(
                        zoomed && self.export.is_none() && self.cloud.is_none(),
                        |this| {
                            this.child(
                                Button::new("reset-zoom-header")
                                    .label(i18n::tr(self.language, "重置缩放", "Reset zoom"))
                                    .outline()
                                    .small()
                                    .on_click(cx.listener(
                                        |this, _event: &ClickEvent, _window, cx| {
                                            this.reset_zoom(cx)
                                        },
                                    )),
                            )
                        },
                    )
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
                            .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                                this.language = this.language.toggle();
                                cx.notify();
                            })),
                    )
                    .when(self.current().is_some() && self.cloud.is_none(), |row| {
                        row.child(
                            Button::new("export-toggle")
                                .small()
                                .outline()
                                .label(if self.export.is_some() {
                                    i18n::tr(self.language, "返回", "Back")
                                } else {
                                    i18n::tr(self.language, "导出", "Export")
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if this.export.take().is_none() {
                                        this.open_export(window, cx);
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }
    fn overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let top_height = self.overview_top_height;
        v_flex()
            .id("overview-root")
            .flex_1()
            .min_h_0()
            .p_3()
            // Keep receiving moves and the release while the pointer is over
            // either panel, not only while it remains inside the 10 px handle.
            .on_mouse_move(cx.listener(
                |this, event: &MouseMoveEvent, window, cx| {
                    this.on_overview_split_move(event, window, cx)
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.on_overview_split_up(event, cx)
                }),
            )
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
                            .child(self.insight_cards(cx))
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
        let mut scalar_ids = Vec::new();
        let mut hrv_ids = Vec::new();
        let scope_bounds = self
            .current_segment()
            .map(|segment| (segment.start_t, segment.end_t));
        if let Some(session) = self.current() {
            for series in &session.series {
                if !series.has_samples(scope_bounds) {
                    continue;
                }
                if series.source == ChannelSource::Hrv {
                    hrv_ids.push(series.id.as_str());
                } else {
                    scalar_ids.push(series.id.as_str());
                }
            }
        }
        let has_scalar = !scalar_ids.is_empty();
        let has_hrv = !hrv_ids.is_empty();
        div()
            .id("analysis-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .child(
                v_flex()
                    .gap_4()
                    .child(self.field_controls(cx))
                    .child(self.readout(cx))
                    .when(has_scalar, |this| {
                        this.child(self.chart_section(
                            &scalar_ids,
                            186.0,
                            i18n::tr(self.language, "通道时间轴", "Channel timeline"),
                            i18n::tr(
                                self.language,
                                "通道标注数据来源 · 十字准星联动",
                                "Channel sources · synced crosshair",
                            ),
                            cx,
                        ))
                    })
                    .when(has_hrv, |this| {
                        this.child(self.chart_section(
                            &hrv_ids,
                            158.0,
                            i18n::tr(self.language, "HRV 独立轨道", "Separate HRV track"),
                            i18n::tr(
                                self.language,
                                "RR 间期逐拍展开 · 独立于 record 标量通道 · 仅共享绝对时间位置",
                                "RR intervals expanded beat-by-beat · separate from scalar record channels · shared clock only",
                            ),
                            cx,
                        ))
                    }),
            )
            .into_any_element()
    }
    fn compare_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let language = self.language;
        let muted = cx.theme().muted_foreground;
        let Some(index_a) = self.selected else {
            return div().into_any_element();
        };
        let Some(index_b) = self.comparison_index() else {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p_8()
                .child(
                    v_flex()
                        .max_w(px(520.))
                        .items_center()
                        .gap_3()
                        .p_6()
                        .rounded_lg()
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().tab_bar)
                        .child(div().text_lg().font_semibold().child(i18n::tr(
                            language,
                            "至少加载两个 FIT 文件才能对比",
                            "Load at least two FIT files to compare",
                        )))
                        .child(div().text_sm().text_color(muted).child(i18n::tr(
                            language,
                            "左侧项目面板会保留已加载活动，导入第二个文件后即可叠加曲线和指标差。",
                            "Your Project panel keeps loaded activities; import a second file to overlay curves and compare deltas.",
                        )))
                        .child(
                            Button::new("compare-import")
                                .label(i18n::tr(language, "选择 FIT 文件", "Choose FIT files"))
                                .primary()
                                .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                                    this.open_dialog(cx)
                                })),
                        ),
                )
                .into_any_element();
        };
        let a = &self.sessions[index_a];
        let b = &self.sessions[index_b];
        let segment_a = self.current_segment();
        let summary_a = segment_a
            .map(|segment| &segment.summary)
            .unwrap_or(&a.summary);
        let records_a = segment_a
            .map(|segment| {
                a.activity
                    .records
                    .get(segment.record_start..segment.record_end)
                    .unwrap_or(&[])
            })
            .unwrap_or(&a.activity.records);
        let a_display = segment_a
            .map(|segment| format!("{} · S{}", a.title(), segment.index + 1))
            .unwrap_or_else(|| a.title());
        let b_display = b.title();
        let metrics = compare_metrics(summary_a, &b.summary);
        let mut metric_rows = Vec::new();
        let mut row = Vec::new();
        for metric in &metrics {
            let (a_value, a_unit) = compare_metric_value(metric.key, metric.a);
            let (b_value, b_unit) = compare_metric_value(metric.key, metric.b);
            let delta = metric
                .delta
                .map(|value| compare_metric_delta(metric.key, value))
                .unwrap_or_else(|| "--".to_string());
            let percent = metric
                .percent
                .map(|value| signed_percent(value))
                .unwrap_or_else(|| "--".to_string());
            row.push(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().tab_bar)
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(i18n::compare_metric_label(language, metric.key)),
                    )
                    .child(
                        h_flex()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(
                                h_flex()
                                    .items_baseline()
                                    .gap_1()
                                    .child(
                                        div()
                                            .w(px(14.))
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(theme::hex(theme::ACCENT))
                                            .child("A"),
                                    )
                                    .child(
                                        div().text_lg().font_semibold().truncate().child(a_value),
                                    )
                                    .when(!a_unit.is_empty(), |this| {
                                        this.child(div().text_xs().text_color(muted).child(a_unit))
                                    }),
                            )
                            .child(
                                h_flex()
                                    .items_baseline()
                                    .gap_1()
                                    .child(
                                        div()
                                            .w(px(14.))
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(theme::hex(theme::SPEED))
                                            .child("B"),
                                    )
                                    .child(
                                        div().text_lg().font_semibold().truncate().child(b_value),
                                    )
                                    .when(!b_unit.is_empty(), |this| {
                                        this.child(div().text_xs().text_color(muted).child(b_unit))
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(theme::hex(theme::ACCENT).opacity(0.12))
                                    .text_xs()
                                    .font_semibold()
                                    .child(format!("A − B  {delta}")),
                            )
                            .child(div().text_xs().text_color(muted).child(percent)),
                    )
                    .into_any_element(),
            );
            if row.len() == 3 {
                metric_rows.push(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_stretch()
                        .children(row)
                        .into_any_element(),
                );
                row = Vec::new();
            }
        }
        if !row.is_empty() {
            while row.len() < 3 {
                row.push(div().flex_1().min_w_0().into_any_element());
            }
            metric_rows.push(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_stretch()
                    .children(row)
                    .into_any_element(),
            );
        }

        let aligned = align_channel(
            records_a,
            &b.activity.records,
            self.compare_channel,
            self.compare_alignment,
            240,
        );
        let divergence = largest_divergence(&aligned);
        let channel_label = i18n::compare_channel_label(language, self.compare_channel);
        let channel_unit = i18n::compare_channel_unit(language, self.compare_channel);
        let alignment_label = i18n::compare_alignment_label(language, self.compare_alignment);
        let spec = CompareChartSpec {
            channel: self.compare_channel,
            points: Arc::new(aligned.points.clone()),
            cursor: self.compare_cursor,
            color_a: theme::hex(theme::ACCENT),
            color_b: theme::hex(theme::SPEED),
            colors: ChartColors::dark(),
            show_x_axis: true,
            pace: false,
            empty_label: i18n::tr(language, "无数据", "No data"),
        };
        let spec_for_paint = spec.clone();

        let mut alignment_controls = Vec::new();
        for alignment in [Alignment::ElapsedTime, Alignment::Distance] {
            let selected = alignment == self.compare_alignment;
            alignment_controls.push(
                div()
                    .id(("compare-alignment", alignment as usize))
                    .role(Role::Button)
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_xs()
                    .font_semibold()
                    .bg(if selected {
                        theme::hex(theme::ACCENT).opacity(0.18)
                    } else {
                        cx.theme().muted
                    })
                    .text_color(if selected {
                        theme::hex(theme::ACCENT)
                    } else {
                        muted
                    })
                    .child(i18n::compare_alignment_label(language, alignment))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.compare_alignment = alignment;
                        this.compare_cursor = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let mut channel_controls = Vec::new();
        for (position, channel) in CompareChannel::ALL.iter().copied().enumerate() {
            let selected = channel == self.compare_channel;
            channel_controls.push(
                div()
                    .id(("compare-channel", position))
                    .role(Role::Button)
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_xs()
                    .font_semibold()
                    .bg(if selected {
                        theme::hex(theme::SPEED).opacity(0.16)
                    } else {
                        cx.theme().muted
                    })
                    .text_color(if selected {
                        theme::hex(theme::SPEED)
                    } else {
                        muted
                    })
                    .child(i18n::compare_channel_label(language, channel))
                    .on_click(cx.listener(move |this, _event: &ClickEvent, _window, cx| {
                        this.compare_channel = channel;
                        this.compare_cursor = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let divergence_text = divergence
            .map(|window| {
                if language == Language::Chinese {
                    format!(
                        "最大分歧窗口 {:.0}%–{:.0}% · 归一化平均差 {:.0}%",
                        window.start_progress * 100.0,
                        window.end_progress * 100.0,
                        window.mean_difference * 100.0
                    )
                } else {
                    format!(
                        "Largest divergence {:.0}%–{:.0}% · normalised mean gap {:.0}%",
                        window.start_progress * 100.0,
                        window.end_progress * 100.0,
                        window.mean_difference * 100.0
                    )
                }
            })
            .unwrap_or_else(|| {
                i18n::tr(
                    language,
                    "两个活动在该通道没有足够的重叠样本，曲线保持断点",
                    "Not enough overlapping samples for this channel; gaps stay visible",
                )
                .to_string()
            });
        let divergence_mid =
            divergence.map(|window| (window.start_progress + window.end_progress) * 0.5);
        let cursor_text = self.compare_cursor.and_then(|cursor| {
            let point = aligned.points.iter().min_by(|a, b| {
                (a.progress - cursor)
                    .abs()
                    .partial_cmp(&(b.progress - cursor).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
            let a_value = point
                .a
                .map(|value| chart::compare_value_label(self.compare_channel, value, false))
                .unwrap_or_else(|| "--".to_string());
            let b_value = point
                .b
                .map(|value| chart::compare_value_label(self.compare_channel, value, false))
                .unwrap_or_else(|| "--".to_string());
            Some(if language == Language::Chinese {
                format!(
                    "光标 {:.0}% · A {a_value} · B {b_value}",
                    point.progress * 100.0
                )
            } else {
                format!(
                    "Cursor {:.0}% · A {a_value} · B {b_value}",
                    point.progress * 100.0
                )
            })
        });

        div()
            .id("compare-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .child(
                v_flex()
                    .w_full()
                    .gap_4()
                    .child(
                        v_flex()
                            .w_full()
                            .gap_2()
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .child(
                                        v_flex()
                                            .gap_1()
                                            .child(div().text_lg().font_semibold().child(i18n::tr(language, "活动对比", "Activity compare")))
                                            .child(div().text_xs().text_color(muted).child(i18n::tr(
                                                language,
                                                "按耗时或记录距离归一化；缺失值保留断点，不补 0",
                                                "Normalised by elapsed time or recorded distance; gaps are never zero-filled",
                                            ))),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .px_3()
                                                    .py_2()
                                                    .rounded_md()
                                                    .border_1()
                                                    .border_color(theme::hex(theme::ACCENT).opacity(0.35))
                                                    .bg(theme::hex(theme::ACCENT).opacity(0.10))
                                                    .child(
                                                        h_flex().gap_2().items_center()
                                                            .child(div().text_xs().font_semibold().text_color(theme::hex(theme::ACCENT)).child("A"))
                                                            .child(div().max_w(px(220.)).text_xs().truncate().child(a_display.clone())),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("compare-b-switch")
                                                    .role(Role::Button)
                                                    .px_3()
                                                    .py_2()
                                                    .rounded_md()
                                                    .border_1()
                                                    .border_color(theme::hex(theme::SPEED).opacity(0.35))
                                                    .bg(theme::hex(theme::SPEED).opacity(0.10))
                                                    .cursor_pointer()
                                                    .child(
                                                        h_flex().gap_2().items_center()
                                                            .child(div().text_xs().font_semibold().text_color(theme::hex(theme::SPEED)).child("B"))
                                                            .child(div().max_w(px(220.)).text_xs().truncate().child(b_display.clone()))
                                                            .child(div().text_xs().text_color(muted).child("↻")),
                                                    )
                                                    .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                                                        this.cycle_comparison(cx)
                                                    })),
                                            ),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_3()
                                    .child(div().text_xs().text_color(muted).child(i18n::tr(language, "对齐", "Align")))
                                    .children(alignment_controls),
                            ),
                    )
                    .child(v_flex().w_full().gap_2().children(metric_rows))
                    .child(
                        v_flex()
                            .w_full()
                            .gap_2()
                            .p_3()
                            .rounded_lg()
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().tab_bar)
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        v_flex()
                                            .gap_1()
                                            .child(div().text_sm().font_semibold().child(format!(
                                                "{} · {} · {channel_unit}",
                                                channel_label, alignment_label
                                            )))
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(
                                                        h_flex().gap_1().items_center()
                                                            .child(div().w(px(14.)).h(px(3.)).rounded_full().bg(theme::hex(theme::ACCENT)))
                                                            .child(div().text_xs().text_color(muted).child("A")),
                                                    )
                                                    .child(
                                                        h_flex().gap_1().items_center()
                                                            .child(div().w(px(14.)).h(px(3.)).rounded_full().bg(theme::hex(theme::SPEED)))
                                                            .child(div().text_xs().text_color(muted).child("B")),
                                                    ),
                                            ),
                                    )
                                    .child(h_flex().gap_1().children(channel_controls)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(260.))
                                    .on_mouse_move(cx.listener(
                                        |this, event: &MouseMoveEvent, _window, cx| {
                                            let Some(bounds) = this
                                                .compare_plot_bounds
                                                .lock()
                                                .ok()
                                                .and_then(|slot| slot.clone())
                                            else {
                                                return;
                                            };
                                            let plot = chart::plot_bounds(bounds, true);
                                            let left = f32::from(plot.origin.x);
                                            let width = f32::from(plot.size.width);
                                            if width <= 1.0 {
                                                return;
                                            }
                                            let progress = ((f32::from(event.position.x) - left)
                                                / width)
                                                .clamp(0.0, 1.0)
                                                as f64;
                                            this.compare_cursor = Some(progress);
                                            cx.notify();
                                        },
                                    ))
                                    .child(
                                        canvas(
                                            {
                                                let bounds_slot = self.compare_plot_bounds.clone();
                                                move |bounds, _window, _cx| {
                                                    if let Ok(mut slot) = bounds_slot.lock() {
                                                        *slot = Some(chart::plot_bounds(bounds, true));
                                                    }
                                                    bounds
                                                }
                                            },
                                            move |bounds, _state, window, cx| {
                                                chart::paint_compare_chart(&spec_for_paint, bounds, window, cx)
                                            },
                                        )
                                        .size_full(),
                                    ),
                            )
                            .child(
                                div()
                                    .id("compare-divergence")
                                    .text_xs()
                                    .text_color(muted)
                                    .when(divergence_mid.is_some(), |this| {
                                        this.cursor_pointer().on_click(cx.listener(
                                            move |this, _event: &ClickEvent, _window, cx| {
                                                if let Some(cursor) = divergence_mid {
                                                    this.compare_cursor = Some(cursor);
                                                    cx.notify();
                                                }
                                            },
                                        ))
                                    })
                                    .child(divergence_text),
                            )
                            .when(cursor_text.is_some(), |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(theme::hex(theme::SPEED))
                                        .child(cursor_text.unwrap_or_default()),
                                )
                            }),
                    ),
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
                            .child(div().text_sm().font_semibold().child(i18n::tr(
                                self.language,
                                "路线回放",
                                "Route playback",
                            )))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child({
                                        let count = self
                                            .current_segment()
                                            .map(|segment| segment.track.len())
                                            .or_else(|| {
                                                self.current().map(|session| session.track.len())
                                            })
                                            .unwrap_or(0);
                                        let tile_state = if !self.map.pending.is_empty() {
                                            i18n::tr(self.language, "地图加载中", "Loading map")
                                                .to_string()
                                        } else if !self.map.failed.is_empty() {
                                            i18n::tr(
                                                self.language,
                                                "部分瓦片暂不可用",
                                                "Some map tiles are unavailable",
                                            )
                                            .to_string()
                                        } else {
                                            if self.language == Language::Chinese {
                                                format!("{} 个瓦片已缓存", self.map.tiles.len())
                                            } else {
                                                format!("{} tiles cached", self.map.tiles.len())
                                            }
                                        };
                                        if self.language == Language::Chinese {
                                            format!(
                                                "{count} 个定位点 · zoom {} · {tile_state}",
                                                self.map.zoom
                                            )
                                        } else {
                                            format!(
                                                "{count} GPS points · zoom {} · {tile_state}",
                                                self.map.zoom
                                            )
                                        }
                                    }),
                            ),
                    )
                    .child(self.map_toolbar(cx)),
            )
            .child(self.map_element("map-full", None, cx))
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
                            .child(div().text_xs().font_semibold().child(i18n::tr(
                                self.language,
                                "活动概览",
                                "Activity overview",
                            ))),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(div().text_lg().font_semibold().child(i18n::tr(
                                self.language,
                                "加载活动后显示地图、数据概览与时间轴",
                                "Load an activity to view maps, metrics, and timeline charts",
                            )))
                            .child(div().text_xs().text_color(muted).child(i18n::tr(
                                self.language,
                                "支持拖拽 FIT 文件到窗口，或点击项目面板右上角 +",
                                "Drag a FIT file into the window or click + in the Project panel",
                            )))
                            .child(self.cloud_button("empty-cloud", cx)),
                    ),
            )
            .into_any_element()
    }
    fn main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = if let Some(panel) = &self.cloud {
            panel.render(self.language, self.tz_offset, cx)
        } else if self.current().is_none() {
            self.empty_state(cx)
        } else if let Some(panel) = &self.export {
            panel.render(self.language, cx)
        } else {
            match self.tab {
                Tab::Overview => self.overview(cx),
                Tab::Analysis => self.analysis(cx),
                Tab::Compare => self.compare_tab(cx),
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

fn distance_label(s: &fitbox_core::metrics::Summary) -> String {
    if s.has_distance {
        format::distance_km(s.distance)
    } else {
        "--".into()
    }
}

fn moving_label(s: &fitbox_core::metrics::Summary) -> String {
    if s.has_motion {
        format::duration(s.moving_time)
    } else {
        "--".into()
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

fn health_issue_detail(language: Language, issue: &HealthIssue, health: &DataHealth) -> String {
    let gap_threshold = health
        .median_interval
        .map(|median| (median * 5.0).max(10.0))
        .unwrap_or(10.0);
    match issue.code {
        "no_records" => i18n::tr(
            language,
            "未发现 record 消息",
            "No record messages were found",
        )
        .to_string(),
        "low_coverage" => {
            if language == Language::Chinese {
                format!("有数据通道平均覆盖 {:.0}%", health.average_coverage * 100.0)
            } else {
                format!(
                    "Present record channels cover {:.0}% of samples",
                    health.average_coverage * 100.0
                )
            }
        }
        "sampling_gaps" => {
            if language == Language::Chinese {
                format!(
                    "{} 处采样间隔超过 {:.1} 秒",
                    issue.affected_samples, gap_threshold
                )
            } else {
                let noun = if issue.affected_samples == 1 {
                    "gap"
                } else {
                    "gaps"
                };
                format!(
                    "{} sampling {} exceeded {:.1}s",
                    issue.affected_samples, noun, gap_threshold
                )
            }
        }
        "power_spikes" => {
            if language == Language::Chinese {
                format!("{} 个功率样本超出 0–2500 W", issue.affected_samples)
            } else {
                format!(
                    "{} power samples were outside 0–2500 W",
                    issue.affected_samples
                )
            }
        }
        "gps_jumps" => {
            if language == Language::Chinese {
                format!("{} 组相邻 GPS 定位点速度异常", issue.affected_samples)
            } else {
                format!(
                    "{} consecutive GPS pairs implied impossible speed",
                    issue.affected_samples
                )
            }
        }
        _ => issue.detail.clone(),
    }
}

fn compare_metric_value(key: &str, value: Option<f64>) -> (String, &'static str) {
    let unit = match key {
        "distance" => "km",
        "moving_time" => "",
        "avg_speed" => "km/h",
        "avg_power" | "normalized_power" => "W",
        "avg_heart_rate" => "bpm",
        "ascent" => "m",
        "intensity_factor" => "",
        "tss" => "TSS",
        _ => "",
    };
    let text = match (key, value) {
        (_, None) => "--".to_string(),
        ("distance", Some(value)) => format::distance_km(value),
        ("moving_time", Some(value)) => format::duration(value),
        ("avg_speed", Some(value)) => format::speed(value),
        ("avg_power" | "normalized_power", Some(value)) => format::integer(value),
        ("avg_heart_rate" | "ascent", Some(value)) => format::integer(value),
        ("intensity_factor", Some(value)) => format!("{value:.2}"),
        ("tss", Some(value)) => format::integer(value),
        (_, Some(value)) => format::one_decimal(value),
    };
    (text, unit)
}

fn compare_metric_delta(key: &str, delta: f64) -> String {
    let sign = if delta >= 0.0 { "+" } else { "−" };
    let magnitude = delta.abs();
    match key {
        "distance" => format!("{sign}{:.2} km", magnitude / 1000.0),
        "moving_time" => format!("{sign}{}", format::duration(magnitude)),
        "avg_speed" => format!("{sign}{:.1} km/h", magnitude * 3.6),
        "avg_power" | "normalized_power" => format!("{sign}{:.0} W", magnitude),
        "avg_heart_rate" => format!("{sign}{:.0} bpm", magnitude),
        "ascent" => format!("{sign}{:.0} m", magnitude),
        "intensity_factor" => format!("{sign}{magnitude:.2}"),
        "tss" => format!("{sign}{magnitude:.0} TSS"),
        _ => format!("{sign}{magnitude:.1}"),
    }
}

fn signed_percent(value: f64) -> String {
    let sign = if value >= 0.0 { "+" } else { "−" };
    format!("{sign}{:.1}%", value.abs() * 100.0)
}
impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_search_input(window, cx);
        if self.export.is_none() && self.cloud.is_none() {
            self.request_map_tiles(cx);
        }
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
