//! Geographic helpers: distance, FIT semicircles, and web-mercator tiles.

/// Mean Earth radius in metres.
pub const EARTH_RADIUS_M: f64 = 6_371_000.0;

/// Edge length of one map tile in pixels.
pub const TILE_PX: f64 = 256.0;

/// Convert a FIT semicircle value to degrees.
pub fn semicircles_to_degrees(semicircles: f64) -> f64 {
    semicircles * (180.0 / 2_147_483_648.0)
}

/// Great-circle distance in metres between two WGS84 points.
pub fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let to_rad = std::f64::consts::PI / 180.0;
    let dlat = (lat2 - lat1) * to_rad;
    let dlon = (lon2 - lon1) * to_rad;
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().clamp(0.0, 1.0).asin()
}

/// A latitude/longitude bounding box.
#[derive(Debug, Clone, Copy)]
pub struct GeoBounds {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

impl GeoBounds {
    /// Bounding box of a slice of `(lat, lon)` points.
    pub fn from_points(points: &[(f64, f64)]) -> Option<GeoBounds> {
        let mut iter = points.iter();
        let first = iter.next()?;
        let mut bounds = GeoBounds {
            min_lat: first.0,
            max_lat: first.0,
            min_lon: first.1,
            max_lon: first.1,
        };
        for (lat, lon) in iter {
            bounds.min_lat = bounds.min_lat.min(*lat);
            bounds.max_lat = bounds.max_lat.max(*lat);
            bounds.min_lon = bounds.min_lon.min(*lon);
            bounds.max_lon = bounds.max_lon.max(*lon);
        }
        Some(bounds)
    }

    /// Centre of the box as `(lat, lon)`.
    pub fn center(&self) -> (f64, f64) {
        (
            (self.min_lat + self.max_lat) / 2.0,
            (self.min_lon + self.max_lon) / 2.0,
        )
    }
}

/// World pixel coordinates of a point at an integer zoom level.
///
/// The origin is the north-west corner of the world; one tile is TILE_PX
/// pixels wide.
pub fn world_xy(lat: f64, lon: f64, zoom: f64) -> (f64, f64) {
    let scale = TILE_PX * 2f64.powi(zoom.floor() as i32);
    let x = (lon + 180.0) / 360.0 * scale;
    let lat_rad = lat.clamp(-85.0511, 85.0511).to_radians();
    let y = (1.0 - lat_rad.tan().asinh() / std::f64::consts::PI) / 2.0 * scale;
    (x, y)
}

/// Inverse of `world_xy` at an integer zoom level.
pub fn lat_lon(world_x: f64, world_y: f64, zoom: u32) -> (f64, f64) {
    let scale = TILE_PX * 2f64.powi(zoom as i32);
    let lon = world_x / scale * 360.0 - 180.0;
    let n = std::f64::consts::PI - 2.0 * std::f64::consts::PI * world_y / scale;
    let lat = n.sinh().atan().to_degrees();
    (lat, lon)
}

/// Tile indices covering a point at an integer zoom level.
pub fn tile_index(lat: f64, lon: f64, zoom: u32) -> (i32, i32) {
    let (x, y) = world_xy(lat, lon, zoom as f64);
    let n = 2i32.pow(zoom);
    (
        (x / TILE_PX).floor().clamp(0.0, (n - 1) as f64) as i32,
        (y / TILE_PX).floor().clamp(0.0, (n - 1) as f64) as i32,
    )
}

/// Largest integer zoom at which the box fits in a viewport, capped.
pub fn fit_zoom(bounds: &GeoBounds, width_px: f64, height_px: f64, max_zoom: u32) -> u32 {
    let mut zoom = max_zoom;
    while zoom > 1 {
        let (x1, y1) = world_xy(bounds.max_lat, bounds.min_lon, zoom as f64);
        let (x2, y2) = world_xy(bounds.min_lat, bounds.max_lon, zoom as f64);
        if (x2 - x1) <= width_px && (y2 - y1) <= height_px {
            break;
        }
        zoom -= 1;
    }
    zoom
}
