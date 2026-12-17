//! Slippy map: raster tiles plus a metric-coloured track, drawn in one canvas.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use fitbox_core::geo::{self, GeoBounds, TILE_PX};
use fitbox_core::tiles::{TileKey, TileSource};
use gpui_kit::*;

use crate::session::TrackPoint;
use crate::theme;

/// Colours used by the map painter.
#[derive(Clone, Copy)]
pub struct MapColors {
    pub shade: Hsla,
    pub track_outline: Hsla,
    pub marker: Hsla,
    pub cursor: Hsla,
    pub start: Hsla,
    pub end: Hsla,
}

impl MapColors {
    pub fn dark() -> MapColors {
        MapColors {
            shade: theme::hex(0x0B0C0F).opacity(0.16),
            track_outline: theme::hex(0x0B0C0F),
            marker: theme::hex(0xE5E7EB),
            cursor: theme::hex(0xFFFFFF),
            start: theme::hex(0x22C55E),
            end: theme::hex(0xEF4444),
        }
    }
}

/// Viewport and tile cache for one map instance.
pub struct MapState {
    pub zoom: u32,
    /// Centre as `(lat, lon)`.
    pub center: (f64, f64),
    pub tiles: HashMap<TileKey, Arc<RenderImage>>,
    pub pending: HashSet<TileKey>,
    pub failed: HashSet<TileKey>,
    pub source: TileSource,
    /// Session index the view was last fitted to.
    pub fitted: Option<usize>,
    /// Viewport size used for the last automatic track fit.
    pub fitted_size: Option<(f32, f32)>,
    /// True after the user pans or zooms away from the fitted route.
    pub manual: bool,
    /// Pointer position and map centre at the start of a drag.
    pub drag: Option<(Point<Pixels>, (f64, f64))>,
    pub moved: bool,
}

impl MapState {
    pub fn new() -> MapState {
        MapState {
            zoom: 13,
            center: (31.2304, 121.4737),
            tiles: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            source: TileSource::public_default(),
            fitted: None,
            fitted_size: None,
            manual: false,
            drag: None,
            moved: false,
        }
    }

    /// Frame a track in a viewport of the given size.
    pub fn fit(
        &mut self,
        session_index: usize,
        bounds: Option<GeoBounds>,
        width: f32,
        height: f32,
    ) {
        if let Some(bounds) = bounds {
            self.zoom = geo::fit_zoom(
                &bounds,
                width as f64 * 0.86,
                height as f64 * 0.86,
                self.source.max_zoom,
            );
            self.center = bounds.center();
        }
        self.fitted = Some(session_index);
        self.fitted_size = Some((width, height));
        self.manual = false;
    }

    /// World pixel coordinates of the viewport's top-left corner.
    pub fn origin(&self, width: f32, height: f32) -> (f64, f64) {
        viewport_origin(self.center, self.zoom, width, height)
    }

    /// Tiles overlapping the viewport.
    pub fn visible_tiles(&self, width: f32, height: f32) -> Vec<TileKey> {
        visible_tiles(self.zoom, self.center, width, height)
    }

    /// Move the view by a screen delta.
    pub fn pan(&mut self, dx: f32, dy: f32, width: f32, height: f32) {
        let (ox, oy) = self.origin(width, height);
        let (lat, lon) = geo::lat_lon(
            ox + width as f64 / 2.0 - dx as f64,
            oy + height as f64 / 2.0 - dy as f64,
            self.zoom,
        );
        self.center = (lat, lon);
    }

    /// Change zoom while keeping the point under `anchor` fixed.
    pub fn zoom_by(&mut self, delta: i32, anchor: (f32, f32), width: f32, height: f32) {
        let max_zoom = self.source.max_zoom.max(2) as i32;
        let target = (self.zoom as i32 + delta).clamp(2, max_zoom) as u32;
        if target == self.zoom {
            return;
        }
        let (ox, oy) = self.origin(width, height);
        let (lat, lon) = geo::lat_lon(ox + anchor.0 as f64, oy + anchor.1 as f64, self.zoom);
        self.zoom = target;
        let (nx, ny) = geo::world_xy(lat, lon, self.zoom as f64);
        let center_x = nx - anchor.0 as f64 + width as f64 / 2.0;
        let center_y = ny - anchor.1 as f64 + height as f64 / 2.0;
        let (clat, clon) = geo::lat_lon(center_x, center_y, self.zoom);
        self.center = (clat, clon);
    }
}

impl Default for MapState {
    fn default() -> Self {
        Self::new()
    }
}

/// Decode a PNG tile into an image GPUI can paint.
pub fn decode_tile(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    // Public raster providers may return PNG (OSM) or JPEG (Esri dark base).
    let decoded = image::load_from_memory(bytes).ok()?;
    let mut data = decoded.into_rgba8();
    // GPUI stores frames in BGRA.
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(data)])))
}

/// One frame of map input.
#[derive(Clone)]
pub struct MapSpec {
    pub zoom: u32,
    /// Centre as `(lat, lon)`. Projection is resolved against the actual
    /// canvas bounds in the paint phase, never against a stale layout guess.
    pub center: (f64, f64),
    pub tiles: Arc<HashMap<TileKey, Arc<RenderImage>>>,
    pub track: Arc<Vec<TrackPoint>>,
    /// Normalised 0..1 colour value per track point.
    pub values: Arc<Vec<f32>>,
    /// Track indices where laps start.
    pub lap_starts: Arc<Vec<usize>>,
    pub cursor_index: Option<usize>,
    pub colors: MapColors,
}

impl MapSpec {
    /// Screen position of a geographic point inside a viewport of this size.
    pub fn project_point(&self, lat: f64, lon: f64, width: f32, height: f32) -> (f32, f32) {
        let (ox, oy) = viewport_origin(self.center, self.zoom, width, height);
        let (x, y) = geo::world_xy(lat, lon, self.zoom as f64);
        ((x - ox) as f32, (y - oy) as f32)
    }

    fn visible_tiles(&self, width: f32, height: f32) -> Vec<TileKey> {
        visible_tiles(self.zoom, self.center, width, height)
    }
}

fn viewport_origin(center: (f64, f64), zoom: u32, width: f32, height: f32) -> (f64, f64) {
    let (x, y) = geo::world_xy(center.0, center.1, zoom as f64);
    (x - width as f64 / 2.0, y - height as f64 / 2.0)
}

fn visible_tiles(zoom: u32, center: (f64, f64), width: f32, height: f32) -> Vec<TileKey> {
    let (ox, oy) = viewport_origin(center, zoom, width, height);
    let limit = 2i32.pow(zoom) - 1;
    // Request one tile of margin so fractional viewport edges never leave a
    // blank strip while panning or while a layout resize settles.
    let padded_width = width as f64 + TILE_PX * 2.0;
    let padded_height = height as f64 + TILE_PX * 2.0;
    let x0 = (((ox - TILE_PX) / TILE_PX).floor() as i32).clamp(0, limit);
    let x1 = (((ox - TILE_PX + padded_width) / TILE_PX).floor() as i32).clamp(0, limit);
    let y0 = (((oy - TILE_PX) / TILE_PX).floor() as i32).clamp(0, limit);
    let y1 = (((oy - TILE_PX + padded_height) / TILE_PX).floor() as i32).clamp(0, limit);
    let mut keys = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            keys.push(TileKey { z: zoom, x, y });
        }
    }
    keys
}

fn dot(window: &mut Window, x: f32, y: f32, radius: f32, fill_color: Hsla, ring: Hsla) {
    window.paint_quad(quad(
        Bounds::new(
            point(px(x - radius), px(y - radius)),
            size(px(radius * 2.0), px(radius * 2.0)),
        ),
        Corners::all(px(radius)),
        fill_color,
        px(2.),
        ring,
        BorderStyle::Solid,
    ));
}

/// Draw the basemap and the route into one canvas using the real layout bounds.
///
/// Keeping image placement inside the canvas avoids the old ordering bug where
/// tile elements were positioned from a previous frame's viewport while the
/// canvas painted at the real one.
pub fn paint_map(spec: &MapSpec, bounds: Bounds<Pixels>, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width < 8.0 || height < 8.0 {
        return;
    }

    let origin = viewport_origin(spec.center, spec.zoom, width, height);
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    for key in spec.visible_tiles(width, height) {
        let Some(image) = spec.tiles.get(&key) else {
            continue;
        };
        let left = (key.x as f64 * TILE_PX - origin.0) as f32;
        let top = (key.y as f64 * TILE_PX - origin.1) as f32;
        let tile_bounds = Bounds::new(
            point(px(origin_x + left), px(origin_y + top)),
            size(px(TILE_PX as f32), px(TILE_PX as f32)),
        );
        let _ = window.paint_image(
            bounds,
            tile_bounds,
            Corners::all(px(0.)),
            image.clone(),
            0,
            false,
        );
    }

    window.paint_quad(fill(bounds, spec.colors.shade));
    paint_track(spec, bounds, window);
}

/// Draw only the route, markers, and crosshair over the painted basemap.
pub fn paint_track(spec: &MapSpec, bounds: Bounds<Pixels>, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width < 8.0 || height < 8.0 || spec.track.len() < 2 {
        return;
    }

    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let inside = |(x, y): (f32, f32)| {
        x > -3000.0 && x < width + 3000.0 && y > -3000.0 && y < height + 3000.0
    };
    let projected: Vec<(f32, f32)> = spec
        .track
        .iter()
        .map(|p| spec.project_point(p.lat, p.lon, width, height))
        .collect();
    let absolute = |(x, y): (f32, f32)| point(px(origin_x + x), px(origin_y + y));

    // Dark outline so the coloured track stays readable on any basemap.
    let mut outline = PathBuilder::stroke(px(6.));
    let mut started = false;
    for track_point in &projected {
        if !inside(*track_point) {
            started = false;
            continue;
        }
        if started {
            outline.line_to(absolute(*track_point));
        } else {
            outline.move_to(absolute(*track_point));
            started = true;
        }
    }
    if let Ok(path) = outline.build() {
        window.paint_path(path, spec.colors.track_outline.opacity(0.75));
    }

    // Coloured segments, grouped into runs that share a colour bucket.
    const BUCKETS: usize = 24;
    let mut builder: Option<PathBuilder> = None;
    let mut current: Option<usize> = None;
    let mut previous: Option<(f32, f32)> = None;
    for (index, track_point) in projected.iter().enumerate() {
        let bucket = (spec.values.get(index).copied().unwrap_or(0.5) * (BUCKETS - 1) as f32).round()
            as usize;
        let visible = inside(*track_point) && previous.is_some_and(inside);
        if !visible {
            if let Some(path) = builder.take() {
                if let Ok(path) = path.build() {
                    let previous_bucket = current.unwrap_or(BUCKETS / 2);
                    let color = theme::ramp(previous_bucket as f64 / (BUCKETS - 1) as f64);
                    window.paint_path(path, color);
                }
            }
            current = None;
            previous = if inside(*track_point) {
                Some(*track_point)
            } else {
                None
            };
            continue;
        }
        if current != Some(bucket) {
            if let Some(path) = builder.take() {
                if let Ok(path) = path.build() {
                    let previous_bucket = current.unwrap_or(BUCKETS / 2);
                    let color = theme::ramp(previous_bucket as f64 / (BUCKETS - 1) as f64);
                    window.paint_path(path, color);
                }
            }
            let mut next = PathBuilder::stroke(px(3.4));
            if let Some(start) = previous {
                next.move_to(absolute(start));
                next.line_to(absolute(*track_point));
            }
            builder = Some(next);
            current = Some(bucket);
        } else if let Some(path) = builder.as_mut() {
            path.line_to(absolute(*track_point));
        }
        previous = Some(*track_point);
    }
    if let Some(path) = builder.take() {
        if let Ok(path) = path.build() {
            let bucket = current.unwrap_or(BUCKETS / 2);
            let color = theme::ramp(bucket as f64 / (BUCKETS - 1) as f64);
            window.paint_path(path, color);
        }
    }

    // Lap starts.
    for index in spec.lap_starts.iter() {
        if let Some(point) = projected.get(*index) {
            if inside(*point) {
                dot(
                    window,
                    origin_x + point.0,
                    origin_y + point.1,
                    3.0,
                    spec.colors.marker,
                    spec.colors.track_outline,
                );
            }
        }
    }

    // Start and finish.
    if let Some(first) = projected.first() {
        if inside(*first) {
            dot(
                window,
                origin_x + first.0,
                origin_y + first.1,
                5.0,
                spec.colors.start,
                spec.colors.track_outline,
            );
        }
    }
    if let Some(last) = projected.last() {
        if inside(*last) {
            dot(
                window,
                origin_x + last.0,
                origin_y + last.1,
                5.0,
                spec.colors.end,
                spec.colors.track_outline,
            );
        }
    }

    // Cursor.
    if let Some(index) = spec.cursor_index {
        if let Some(point) = projected.get(index) {
            if inside(*point) {
                dot(
                    window,
                    origin_x + point.0,
                    origin_y + point.1,
                    6.0,
                    spec.colors.cursor,
                    spec.colors.track_outline,
                );
            }
        }
    }
}
