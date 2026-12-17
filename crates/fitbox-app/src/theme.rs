//! Colours shared by the custom-drawn charts and the map.

use gpui_kit::{rgb, Hsla};

/// Convert a 0xRRGGBB value into a colour GPUI can paint with.
pub fn hex(color: u32) -> Hsla {
    rgb(color).into()
}

/// Accent used for selection, highlights, and the brand mark.
pub const ACCENT: u32 = 0xFC4C02;

/// Colours for the chart canvas.
#[derive(Clone, Copy)]
pub struct ChartColors {
    pub plot_background: Hsla,
    pub grid: Hsla,
    pub axis_text: Hsla,
    pub crosshair: Hsla,
    pub lap_marker: Hsla,
    pub event_marker: Hsla,
    pub selection: Hsla,
    pub cursor_dot: Hsla,
    pub value_text: Hsla,
}

impl ChartColors {
    pub fn dark() -> ChartColors {
        ChartColors {
            plot_background: hex(0x16181D),
            grid: hex(0x2A2E37),
            axis_text: hex(0x8B93A1),
            crosshair: hex(0xE5E7EB),
            lap_marker: hex(0x4B5563),
            event_marker: hex(0x2DD4BF),
            selection: hex(0xFC4C02).opacity(0.22),
            cursor_dot: hex(0xFFFFFF),
            value_text: hex(0xF3F4F6),
        }
    }
}

/// Per-channel series colours.
pub const ALTITUDE: u32 = 0x8B5CF6;
pub const SPEED: u32 = 0x38BDF8;
pub const POWER: u32 = 0xFACC15;
pub const HEART_RATE: u32 = 0xF87171;
pub const CADENCE: u32 = 0x34D399;
pub const TEMPERATURE: u32 = 0xFB923C;
pub const GRADE: u32 = 0xA3E635;

/// Training zone colours, from easy to maximal.
pub const ZONE_COLORS: [u32; 7] = [
    0x6B7280, 0x3B82F6, 0x22C55E, 0xEAB308, 0xF97316, 0xEF4444, 0xA855F7,
];

/// Colour of a value normalised to 0..1, from slow (blue) to fast (red).
pub fn ramp(t: f64) -> Hsla {
    const STOPS: [u32; 5] = [0x2563EB, 0x22C55E, 0xEAB308, 0xF97316, 0xEF4444];
    let clamped = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f64;
    let index = (clamped.floor() as usize).min(STOPS.len() - 2);
    let fraction = clamped - index as f64;
    let a = rgb(STOPS[index]);
    let b = rgb(STOPS[index + 1]);
    Hsla::from(gpui_kit::Rgba {
        r: a.r + (b.r - a.r) * fraction as f32,
        g: a.g + (b.g - a.g) * fraction as f32,
        b: a.b + (b.b - a.b) * fraction as f32,
        a: 1.0,
    })
}
