//! Custom-drawn time-series chart.
//!
//! One chart is one `canvas` element: the paint callback walks the visible
//! samples, builds a path, and draws axes and the shared crosshair. All charts
//! of a column share the same plot geometry, which is what makes a single
//! pointer position line up across them.

use std::sync::Arc;

use fitbox_core::compare::{AlignedPoint, CompareChannel};
use fitbox_core::format;
use fitbox_core::series;
use gpui_kit::*;

use crate::session::{Series, SeriesKind};
use crate::theme::ChartColors;

/// Space reserved for the value labels on the left.
pub const PLOT_LEFT: f32 = 50.0;
pub const PLOT_RIGHT: f32 = 14.0;
pub const PLOT_TOP: f32 = 8.0;
pub const PLOT_BOTTOM: f32 = 6.0;
/// Extra height at the bottom when the time axis is drawn.
pub const AXIS_HEIGHT: f32 = 22.0;

/// Everything one chart needs to draw a frame.
#[derive(Clone)]
pub struct ChartSpec {
    pub series: Series,
    pub scope_bounds: Option<(f64, f64)>,
    pub x_min: f64,
    pub x_max: f64,
    pub cursor: Option<f64>,
    pub selection: Option<(f64, f64)>,
    pub lap_marks: Arc<Vec<f64>>,
    pub event_marks: Arc<Vec<f64>>,
    /// Time to subtract from axis labels, used when reviewing one FIT session.
    pub time_origin: f64,
    pub colors: ChartColors,
    pub show_x_axis: bool,
    pub pace: bool,
    /// Localised label drawn when the visible range has no finite values.
    pub empty_label: &'static str,
}

/// Two normalized activity curves sharing one 0..=1 axis.
#[derive(Clone)]
pub struct CompareChartSpec {
    pub channel: CompareChannel,
    pub points: Arc<Vec<AlignedPoint>>,
    /// Normalised 0..=1 cursor position on the shared comparison axis.
    pub cursor: Option<f64>,
    pub color_a: Hsla,
    pub color_b: Hsla,
    pub colors: ChartColors,
    pub show_x_axis: bool,
    pub pace: bool,
    pub empty_label: &'static str,
}

/// The rectangle the data is drawn in.
pub fn plot_bounds(bounds: Bounds<Pixels>, show_x_axis: bool) -> Bounds<Pixels> {
    let bottom = if show_x_axis {
        AXIS_HEIGHT
    } else {
        PLOT_BOTTOM
    };
    let width = (f32::from(bounds.size.width) - PLOT_LEFT - PLOT_RIGHT).max(1.0);
    let height = (f32::from(bounds.size.height) - PLOT_TOP - bottom).max(1.0);
    Bounds::new(
        point(
            bounds.origin.x + px(PLOT_LEFT),
            bounds.origin.y + px(PLOT_TOP),
        ),
        size(px(width), px(height)),
    )
}

/// Window x position of a time value.
pub fn x_to_px(plot: &Bounds<Pixels>, x_min: f64, x_max: f64, value: f64) -> f32 {
    let left = f32::from(plot.origin.x);
    let width = f32::from(plot.size.width);
    if x_max <= x_min {
        return left;
    }
    left + ((value - x_min) / (x_max - x_min)) as f32 * width
}

/// Time value at a window x position.
pub fn px_to_x(plot: &Bounds<Pixels>, x_min: f64, x_max: f64, x: f32) -> f64 {
    let left = f32::from(plot.origin.x);
    let width = f32::from(plot.size.width).max(1.0);
    x_min + ((x - left) / width) as f64 * (x_max - x_min)
}

fn y_to_px(plot: &Bounds<Pixels>, y_min: f64, y_max: f64, value: f64) -> f32 {
    let top = f32::from(plot.origin.y);
    let height = f32::from(plot.size.height);
    if y_max <= y_min {
        return top + height / 2.0;
    }
    top + (1.0 - (value - y_min) / (y_max - y_min)) as f32 * height
}

pub fn compare_value_label(channel: CompareChannel, value: f64, pace: bool) -> String {
    match channel {
        CompareChannel::Speed if pace => format::pace(value),
        CompareChannel::Speed => format::speed(value),
        CompareChannel::Power | CompareChannel::HeartRate => format::integer(value),
        CompareChannel::Altitude => format::elevation(value),
    }
}

/// Round tick step for a value range.
fn nice_ticks(min: f64, max: f64, target: usize) -> Vec<f64> {
    if !max.is_finite() || !min.is_finite() || max <= min {
        return vec![min];
    }
    let raw_step = (max - min) / target.max(1) as f64;
    let magnitude = 10f64.powf(raw_step.log10().floor());
    let normalised = raw_step / magnitude;
    let step = magnitude
        * if normalised <= 1.0 {
            1.0
        } else if normalised <= 2.0 {
            2.0
        } else if normalised <= 5.0 {
            5.0
        } else {
            10.0
        };
    let start = (min / step).floor() * step;
    let end = (max / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut value = start;
    while value <= end + step * 1e-6 && ticks.len() < 24 {
        ticks.push(value);
        value += step;
    }
    ticks
}

/// Time-axis step that keeps the label count reasonable.
fn time_ticks(x_min: f64, x_max: f64, width: f32) -> Vec<f64> {
    const STEPS: [f64; 13] = [
        1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
    ];
    let max_labels = ((width / 90.0) as usize).clamp(3, 12);
    let span = (x_max - x_min).max(1.0);
    let step = STEPS
        .iter()
        .copied()
        .find(|s| span / s <= max_labels as f64)
        .unwrap_or(span / max_labels as f64);
    let start = (x_min / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut value = start;
    while value <= x_max && ticks.len() < 32 {
        ticks.push(value);
        value += step;
    }
    ticks
}

/// Value of a series nearest to a time.
pub fn value_at(points: &[(f64, f64)], t: f64) -> Option<f64> {
    if points.is_empty() {
        return None;
    }
    let pos = points.partition_point(|p| p.0 < t);
    if pos == 0 {
        return Some(points[0].1);
    }
    if pos >= points.len() {
        return Some(points[points.len() - 1].1);
    }
    let before = &points[pos - 1];
    let after = &points[pos];
    if (after.0 - t) < (t - before.0) {
        Some(after.1)
    } else {
        Some(before.1)
    }
}

fn draw_text(
    text: &str,
    origin: Point<Pixels>,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let shared: SharedString = text.to_string().into();
    let run = TextRun {
        len: shared.len(),
        font: Font::default(),
        color,
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(shared, px(10.), &[run], None);
    let width = f32::from(line.width());
    let _ = line.paint(origin, px(12.), TextAlign::Left, None, window, cx);
    width
}

fn draw_text_right(
    text: &str,
    right: f32,
    baseline: f32,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let shared: SharedString = text.to_string().into();
    let run = TextRun {
        len: shared.len(),
        font: Font::default(),
        color,
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(shared, px(10.), &[run], None);
    let width = f32::from(line.width());
    let _ = line.paint(
        point(px(right - width), px(baseline)),
        px(12.),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

fn hline(bounds: Bounds<Pixels>, y: f32, color: Hsla, window: &mut Window) {
    window.paint_quad(fill(
        Bounds::new(
            point(bounds.origin.x, px(y)),
            size(bounds.size.width, px(1.0)),
        ),
        color,
    ));
}

fn vline(bounds: Bounds<Pixels>, x: f32, color: Hsla, window: &mut Window) {
    window.paint_quad(fill(
        Bounds::new(
            point(px(x), bounds.origin.y),
            size(px(1.0), bounds.size.height),
        ),
        color,
    ));
}

/// Paint one chart frame into `bounds`.
pub fn paint_chart(spec: &ChartSpec, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let plot = plot_bounds(bounds, spec.show_x_axis);
    let plot_width = f32::from(plot.size.width);
    let plot_height = f32::from(plot.size.height);
    if plot_width < 8.0 || plot_height < 8.0 {
        return;
    }
    let top = f32::from(plot.origin.y);
    let bottom = top + plot_height;
    let left = f32::from(plot.origin.x);
    let right = left + plot_width;

    window.paint_quad(fill(plot, spec.colors.plot_background));

    let scoped = spec.series.scoped_points(spec.scope_bounds);
    let visible = series::clip_range(scoped, spec.x_min, spec.x_max);
    let max_points = (plot_width as usize).clamp(64, 2000);
    // Downsampling across a missing sample could join two unrelated runs.
    let points = if visible.iter().any(|p| !p.1.is_finite()) {
        let mut points = Vec::new();
        for run in visible
            .split(|p| !p.1.is_finite())
            .filter(|r| !r.is_empty())
        {
            if !points.is_empty() {
                points.push((run[0].0, f64::NAN));
            }
            let budget = (max_points * run.len() / visible.len()).max(4);
            points.extend(series::downsample(run, budget));
        }
        points
    } else {
        series::downsample(&visible, max_points)
    };
    let Some((low, high)) = series::value_range(&points) else {
        draw_text(
            spec.empty_label,
            point(px(left + 8.), px(top + 6.)),
            spec.colors.axis_text,
            window,
            cx,
        );
        return;
    };
    let ticks = nice_ticks(low, high, 3);
    let y_min = ticks.first().copied().unwrap_or(low);
    let y_max = ticks.last().copied().unwrap_or(high);

    // Grid and value labels.
    for tick in &ticks {
        let y = y_to_px(&plot, y_min, y_max, *tick);
        hline(plot, y, spec.colors.grid, window);
        draw_text_right(
            &spec.series.format(*tick, spec.pace),
            left - 6.0,
            (y - 5.0).clamp(top, bottom - 8.0),
            spec.colors.axis_text,
            window,
            cx,
        );
    }

    // Lap boundaries.
    for mark in spec.lap_marks.iter() {
        if *mark > spec.x_min && *mark < spec.x_max {
            vline(
                plot,
                x_to_px(&plot, spec.x_min, spec.x_max, *mark),
                spec.colors.lap_marker,
                window,
            );
        }
    }
    for mark in spec.event_marks.iter() {
        if *mark > spec.x_min && *mark < spec.x_max {
            let x = x_to_px(&plot, spec.x_min, spec.x_max, *mark);
            vline(plot, x, spec.colors.event_marker, window);
            window.paint_quad(fill(
                Bounds::new(point(px(x - 2.5), px(top)), size(px(5.0), px(7.0))),
                spec.colors.event_marker,
            ));
        }
    }

    // The series itself: filled area first, then the line on top.
    if points.len() >= 2 {
        if spec.series.kind == SeriesKind::Area && points.iter().all(|p| p.1.is_finite()) {
            let mut area = PathBuilder::fill();
            let first_x = x_to_px(&plot, spec.x_min, spec.x_max, points[0].0);
            let last_x = x_to_px(&plot, spec.x_min, spec.x_max, points[points.len() - 1].0);
            area.move_to(point(px(first_x), px(bottom)));
            for (t, v) in &points {
                let x = x_to_px(&plot, spec.x_min, spec.x_max, *t);
                let y = y_to_px(&plot, y_min, y_max, *v).clamp(top, bottom);
                area.line_to(point(px(x), px(y)));
            }
            area.line_to(point(px(last_x), px(bottom)));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, spec.series.color.opacity(0.2));
            }
        }

        let mut line = PathBuilder::stroke(px(1.6));
        let mut start_run = true;
        for (t, v) in &points {
            if !v.is_finite() {
                start_run = true;
                continue;
            }
            let x = x_to_px(&plot, spec.x_min, spec.x_max, *t);
            let y = y_to_px(&plot, y_min, y_max, *v).clamp(top, bottom);
            if start_run {
                line.move_to(point(px(x), px(y)));
                start_run = false;
            } else {
                line.line_to(point(px(x), px(y)));
            }
        }
        if let Ok(path) = line.build() {
            window.paint_path(path, spec.series.color);
        }
    }

    // Drag selection.
    if let Some((a, b)) = spec.selection {
        let x1 = x_to_px(&plot, spec.x_min, spec.x_max, a.min(b));
        let x2 = x_to_px(&plot, spec.x_min, spec.x_max, a.max(b));
        window.paint_quad(fill(
            Bounds::new(
                point(px(x1), plot.origin.y),
                size(px((x2 - x1).max(1.0)), px(plot_height)),
            ),
            spec.colors.selection,
        ));
    }

    // Crosshair with the value at the cursor.
    if let Some(cursor) = spec.cursor {
        if cursor >= spec.x_min && cursor <= spec.x_max {
            let x = x_to_px(&plot, spec.x_min, spec.x_max, cursor);
            vline(plot, x, spec.colors.crosshair, window);
            if let Some(value) = value_at(scoped, cursor).filter(|v| v.is_finite()) {
                let y = y_to_px(&plot, y_min, y_max, value).clamp(top, bottom);
                window.paint_quad(quad(
                    Bounds::new(point(px(x - 4.), px(y - 4.)), size(px(8.), px(8.))),
                    Corners::all(px(4.)),
                    spec.series.color,
                    px(1.5),
                    spec.colors.cursor_dot,
                    BorderStyle::Solid,
                ));
                let label = format!(
                    "{} {}",
                    spec.series.format(value, spec.pace),
                    spec.series.unit_label(spec.pace)
                );
                let label_x = if x + 8.0 + 90.0 > right {
                    x - 96.0
                } else {
                    x + 8.0
                };
                draw_text(
                    &label,
                    point(px(label_x.max(left + 2.0)), px(top + 2.0)),
                    spec.colors.value_text,
                    window,
                    cx,
                );
            }
        }
    }

    // Time axis.
    if spec.show_x_axis {
        hline(plot, bottom, spec.colors.grid, window);
        for tick in time_ticks(spec.x_min, spec.x_max, plot_width) {
            let x = x_to_px(&plot, spec.x_min, spec.x_max, tick);
            draw_text(
                &format::duration((tick - spec.time_origin).max(0.0)),
                point(px((x - 14.0).clamp(left, right - 30.0)), px(bottom + 5.0)),
                spec.colors.axis_text,
                window,
                cx,
            );
        }
    }
}

/// Paint two comparison curves. Missing values break the line instead of being
/// connected or zero-filled.
pub fn paint_compare_chart(
    spec: &CompareChartSpec,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let plot = plot_bounds(bounds, spec.show_x_axis);
    let plot_width = f32::from(plot.size.width);
    let plot_height = f32::from(plot.size.height);
    if plot_width < 8.0 || plot_height < 8.0 {
        return;
    }
    let top = f32::from(plot.origin.y);
    let bottom = top + plot_height;
    let left = f32::from(plot.origin.x);
    let right = left + plot_width;
    window.paint_quad(fill(plot, spec.colors.plot_background));

    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for point in spec.points.iter() {
        for value in [point.a, point.b]
            .into_iter()
            .flatten()
            .filter(|v| v.is_finite())
        {
            low = low.min(value);
            high = high.max(value);
        }
    }
    if !(low.is_finite() && high.is_finite()) {
        draw_text(
            spec.empty_label,
            point(px(left + 8.), px(top + 6.)),
            spec.colors.axis_text,
            window,
            cx,
        );
        return;
    }
    let ticks = nice_ticks(low, high, 3);
    let y_min = ticks.first().copied().unwrap_or(low);
    let y_max = ticks.last().copied().unwrap_or(high);

    for tick in &ticks {
        let y = y_to_px(&plot, y_min, y_max, *tick);
        hline(plot, y, spec.colors.grid, window);
        draw_text_right(
            &compare_value_label(spec.channel, *tick, spec.pace),
            left - 6.0,
            (y - 5.0).clamp(top, bottom - 8.0),
            spec.colors.axis_text,
            window,
            cx,
        );
    }
    for share in [0.25, 0.5, 0.75] {
        let x = left + plot_width * share;
        vline(plot, x, spec.colors.grid, window);
    }

    paint_aligned_curve(
        &spec.points,
        |point| point.a,
        spec.color_a,
        &plot,
        y_min,
        y_max,
        window,
    );
    paint_aligned_curve(
        &spec.points,
        |point| point.b,
        spec.color_b,
        &plot,
        y_min,
        y_max,
        window,
    );

    if let Some(cursor) = spec.cursor.filter(|value| value.is_finite()) {
        let progress = cursor.clamp(0.0, 1.0) as f32;
        let x = left + plot_width * progress;
        vline(plot, x, spec.colors.crosshair, window);
        if let Some((_, nearest)) = spec.points.iter().enumerate().min_by(|(_, a), (_, b)| {
            (a.progress - cursor)
                .abs()
                .partial_cmp(&(b.progress - cursor).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            for (value, color) in [(nearest.a, spec.color_a), (nearest.b, spec.color_b)] {
                let Some(value) = value.filter(|value| value.is_finite()) else {
                    continue;
                };
                let y = y_to_px(&plot, y_min, y_max, value).clamp(top, bottom);
                window.paint_quad(quad(
                    Bounds::new(point(px(x - 4.), px(y - 4.)), size(px(8.), px(8.))),
                    Corners::all(px(4.)),
                    color,
                    px(1.5),
                    spec.colors.cursor_dot,
                    BorderStyle::Solid,
                ));
            }
        }
    }

    hline(plot, bottom, spec.colors.grid, window);
    if spec.show_x_axis {
        for share in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let x = left + plot_width * share;
            let label = format!("{}%", (share * 100.0).round() as i32);
            let label_x = (x - 10.0).clamp(left, right - 24.0);
            draw_text(
                &label,
                point(px(label_x), px(bottom + 5.0)),
                spec.colors.axis_text,
                window,
                cx,
            );
        }
    }
}

fn paint_aligned_curve(
    points: &[AlignedPoint],
    value_of: impl Fn(&AlignedPoint) -> Option<f64>,
    color: Hsla,
    plot: &Bounds<Pixels>,
    y_min: f64,
    y_max: f64,
    window: &mut Window,
) {
    let top = f32::from(plot.origin.y);
    let bottom = top + f32::from(plot.size.height);
    let left = f32::from(plot.origin.x);
    let plot_width = f32::from(plot.size.width);
    let mut path = PathBuilder::stroke(px(1.9));
    let mut open = false;
    for sample in points {
        let Some(value) = value_of(sample).filter(|value| value.is_finite()) else {
            open = false;
            continue;
        };
        let x = left + sample.progress.clamp(0.0, 1.0) as f32 * plot_width;
        let y = y_to_px(plot, y_min, y_max, value).clamp(top, bottom);
        if open {
            path.line_to(point(px(x), px(y)));
        } else {
            path.move_to(point(px(x), px(y)));
            open = true;
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
