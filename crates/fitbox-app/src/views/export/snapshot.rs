//! Offline activity snapshot. Render just the chosen data, never the desktop,
//! the library or cached map tiles from outside the selection.
use std::fmt::Write;
use std::io;
use std::sync::{Arc, OnceLock};

use fitbox_core::{format, series, Activity, Record};
use resvg::{tiny_skia, usvg};

use crate::theme;

type Channel = (&'static str, &'static str, u32, fn(&Record) -> Option<f64>);

pub(super) fn render(activity: &Activity) -> io::Result<Vec<u8>> {
    let channels: [Channel; 6] = [
        ("Power", "W", theme::POWER, |r| r.power),
        ("Heart rate", "bpm", theme::HEART_RATE, |r| r.heart_rate),
        ("Speed", "km/h", theme::SPEED, |r| r.speed.map(|v| v * 3.6)),
        ("Elevation", "m", theme::ALTITUDE, |r| r.altitude),
        ("Cadence", "rpm", theme::CADENCE, |r| r.cadence),
        ("Temperature", "°C", theme::TEMPERATURE, |r| r.temperature),
    ];
    let duration = activity.elapsed_time();
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="800">
        <rect width="1280" height="800" fill="#14161b"/>
        <g font-family="Segoe UI, Arial, DejaVu Sans, Liberation Sans, sans-serif" fill="#ebedf1">
        <rect x="52" y="46" width="7" height="32" fill="#fc4c02"/>
        <text x="78" y="73" font-weight="bold" font-size="34">FitBox</text>"##,
    );
    let start = activity
        .start_time
        .map(|t| t.format("%Y-%m-%d  %H:%M:%S UTC").to_string())
        .unwrap_or_default();
    let _ = write!(
        svg,
        r##"<text x="1228" y="71" text-anchor="end" fill="#b2bbca" font-size="21">{start}</text>
        <text x="52" y="137" font-size="30" font-weight="bold">{} elapsed</text>
        <text x="1228" y="137" font-size="23" text-anchor="end">{} records</text>"##,
        format::duration(duration),
        activity.records.len()
    );

    let available: Vec<_> = channels
        .into_iter()
        .filter(|(_, _, _, get)| activity.records.iter().any(|r| get(r).is_some()))
        .collect();
    let height = 540. / available.len().max(1) as f64;
    if available.is_empty() {
        svg.push_str(
            r#"<text x="52" y="380" font-size="24">No chart channels in this range</text>"#,
        );
    }
    for (i, (name, unit, color, get)) in available.into_iter().enumerate() {
        let top = 181. + height * i as f64;
        let bottom = top + height - 15.;
        let points = series::extract(&activity.records, get);
        let Some((min, max)) = series::value_range(&points) else {
            continue;
        };
        let _ = write!(
            svg,
            r##"<rect x="260" y="{top}" width="968" height="{}" rx="6" fill="#1e222b"/>
            <text x="52" y="{}" font-size="20" fill="#{color:06x}">{name}</text>
            <text x="52" y="{}" font-size="16" fill="#b2bbca">{min:.1} – {max:.1} {unit}</text>"##,
            height - 15.,
            top + 28.,
            top + 55.
        );
        for tick in 1..4 {
            let x = 260 + tick * 242;
            let _ = write!(svg, r##"<path d="M{x} {top}V{bottom}" stroke="#353b47"/>"##);
        }
        // Downsample each contiguous run separately to preserve sensor gaps.
        let mut path = String::new();
        for run in activity
            .records
            .split(|r| get(r).is_none())
            .filter(|s| !s.is_empty())
        {
            let data = series::extract(run, get);
            for (j, (t, v)) in series::downsample(&data, 1936).iter().enumerate() {
                let x = 260. + 968. * t / duration.max(1.);
                let ratio = if max > min {
                    (v - min) / (max - min)
                } else {
                    0.5
                };
                let y = bottom - 8. - ratio * (bottom - top - 16.);
                let command = if j == 0 { 'M' } else { 'L' };
                let _ = write!(path, "{command}{x:.1} {y:.1}");
            }
            if run.len() == 1 {
                path.push_str("h0.1");
            }
        }
        let _ = write!(
            svg,
            r##"<path d="{path}" fill="none" stroke="#{color:06x}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"##
        );
    }
    for i in 0..=4 {
        let _ = write!(
            svg,
            r##"<text x="{}" y="758" fill="#b2bbca" font-size="17" text-anchor="middle">{}</text>"##,
            260 + i * 242,
            format::duration(duration * i as f64 / 4.)
        );
    }
    svg.push_str("</g></svg>");

    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let fontdb = FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone();
    let options = usvg::Options {
        fontdb,
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &options).map_err(io::Error::other)?;
    let mut canvas = tiny_skia::Pixmap::new(1280, 800).ok_or(io::ErrorKind::OutOfMemory)?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut canvas.as_mut());
    canvas.encode_png().map_err(io::Error::other)
}
