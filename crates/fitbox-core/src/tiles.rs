//! Map tile loading with an on-disk cache.
//!
//! Tiles come from a public raster basemap; a downloaded tile is kept on disk
//! so that reopening an activity does not hit the network again.

use std::path::{Path, PathBuf};

/// Address of one tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileKey {
    pub z: u32,
    pub x: i32,
    pub y: i32,
}

/// Why a tile could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum TileError {
    #[error("请求瓦片失败: {0}")]
    Http(String),
    #[error("HTTP 状态 {0}")]
    Status(u16),
    #[error("瓦片内容不是有效 PNG")]
    InvalidImage,
    #[error("写入缓存失败: {0}")]
    Io(#[from] std::io::Error),
}

/// Where tiles are fetched from and cached.
#[derive(Debug, Clone)]
pub struct TileSource {
    /// URL with `{z}`, `{x}`, and `{y}` placeholders.
    pub url_template: String,
    /// Optional no-key fallback, used when the primary provider is unreachable.
    pub fallback_url_template: Option<String>,
    pub cache_dir: PathBuf,
    pub user_agent: String,
    /// Highest zoom at which the primary source can return real map detail.
    /// Providers often answer unsupported zooms with a placeholder image, so
    /// the map must cap interaction before requesting those tiles.
    pub max_zoom: u32,
}

impl TileSource {
    /// Public dark raster tiles. No API key is required.
    ///
    /// Esri's World Dark Gray Base is the primary provider so the route stays
    /// readable on a restrained dark canvas. Standard OpenStreetMap raster
    /// tiles remain a no-key fallback. Set `FITBOX_TILE_URL` to override the
    /// primary template with another XYZ source. A dedicated cache directory
    /// keeps responses from retired providers out of the current cache.
    pub fn public_default() -> TileSource {
        let override_url = std::env::var("FITBOX_TILE_URL").ok();
        // Esri's Dark Gray base returns real detail through z16 and a
        // "Map data not yet available" placeholder at z17+. Standard OSM
        // supports deeper zooms, so explicit overrides keep the wider cap.
        let max_zoom = if override_url.is_some() { 19 } else { 16 };
        let url_template = override_url.unwrap_or_else(|| {
            "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{z}/{y}/{x}"
                .to_string()
        });
        TileSource {
            url_template,
            fallback_url_template: Some(
                "https://tile.openstreetmap.org/{z}/{x}/{y}.png".to_string(),
            ),
            cache_dir: cache_root().join("tiles-esri-dark-v1"),
            user_agent: "FitBox/0.1 (desktop FIT analysis; https://github.com/faaccy/FitBox)"
                .to_string(),
            max_zoom,
        }
    }

    /// Backwards-compatible aliases for the default public basemap.
    pub fn osm_default() -> TileSource {
        Self::public_default()
    }

    pub fn dark_default() -> TileSource {
        Self::public_default()
    }

    fn template_url(template: &str, key: TileKey) -> String {
        template
            .replace("{z}", &key.z.to_string())
            .replace("{x}", &key.x.to_string())
            .replace("{y}", &key.y.to_string())
    }

    /// URL of a tile from the primary provider.
    pub fn url(&self, key: TileKey) -> String {
        Self::template_url(&self.url_template, key)
    }

    /// Cache file for a tile.
    pub fn cache_path(&self, key: TileKey) -> PathBuf {
        self.cache_dir
            .join(key.z.to_string())
            .join(format!("{}_{}.png", key.x, key.y))
    }

    fn fetch(&self, template: &str, key: TileKey) -> Result<Vec<u8>, TileError> {
        let mut response = ureq::get(&Self::template_url(template, key))
            .header("User-Agent", &self.user_agent)
            .call()
            .map_err(|e| TileError::Http(e.to_string()))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(TileError::Status(status));
        }
        let bytes = response
            .body_mut()
            .read_to_vec()
            .map_err(|e| TileError::Http(e.to_string()))?;
        let is_png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
        let is_jpeg = bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
        if !is_png && !is_jpeg {
            return Err(TileError::InvalidImage);
        }
        Ok(bytes)
    }

    /// PNG bytes of a tile, from cache when available.
    pub fn load(&self, key: TileKey) -> Result<Vec<u8>, TileError> {
        let path = self.cache_path(key);
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let bytes = match self.fetch(&self.url_template, key) {
            Ok(bytes) => bytes,
            Err(primary_error) => match &self.fallback_url_template {
                Some(template) => self.fetch(template, key)?,
                None => return Err(primary_error),
            },
        };
        write_cache(&path, &bytes)?;
        Ok(bytes)
    }
}

fn write_cache(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

/// Root directory for FitBox user data.
pub fn cache_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir)
        .join("FitBox")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_source_is_keyless_dark_with_osm_fallback() {
        let source = TileSource::public_default();
        assert!(source
            .fallback_url_template
            .as_deref()
            .is_some_and(|url| url.starts_with("https://tile.openstreetmap.org/")));
        assert!(source.cache_dir.ends_with("tiles-esri-dark-v1"));
        if std::env::var_os("FITBOX_TILE_URL").is_none() {
            assert!(source.url_template.contains("World_Dark_Gray_Base"));
            assert!(source.url_template.contains("/{z}/{y}/{x}"));
            assert_eq!(source.max_zoom, 16, "Esri placeholder tiles start at z17");
        }
    }
}
