//! A minimal FIT writer for test data and trimmed activity copies.
//!
//! It writes the handful of messages FitBox reads (record, lap, session) with
//! raw profile units, so a file produced here is a real FIT file that any
//! other tool can open.

use std::collections::HashMap;

/// Seconds between the Unix epoch and the FIT epoch (1989-12-31 00:00:00Z).
pub const FIT_EPOCH_OFFSET: i64 = 631_065_600;

const CRC_TABLE: [u16; 16] = [
    0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800, 0xB401,
    0x5000, 0x9C01, 0x8801, 0x4400,
];

/// FIT CRC-16 over the given bytes.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in data {
        let mut tmp = CRC_TABLE[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc ^= tmp ^ CRC_TABLE[(byte & 0xF) as usize];
        tmp = CRC_TABLE[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc ^= tmp ^ CRC_TABLE[((byte >> 4) & 0xF) as usize];
    }
    crc
}

/// FIT base types used by the writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Enum,
    Sint8,
    Uint8,
    String,
    Uint16,
    Uint32,
    Sint32,
}

impl Base {
    fn code(self) -> u8 {
        match self {
            Base::Enum => 0x00,
            Base::Sint8 => 0x01,
            Base::Uint8 => 0x02,
            Base::String => 0x07,
            Base::Uint16 => 0x84,
            Base::Uint32 => 0x86,
            Base::Sint32 => 0x85,
        }
    }

    const fn size(self) -> u8 {
        match self {
            Base::Enum | Base::Sint8 | Base::Uint8 | Base::String => 1,
            Base::Uint16 => 2,
            Base::Uint32 | Base::Sint32 => 4,
        }
    }
}

/// One field of a definition message.
#[derive(Debug, Clone, Copy)]
pub struct FieldDef {
    pub num: u8,
    pub base: Base,
    size: u8,
}

impl FieldDef {
    pub const fn new(num: u8, base: Base) -> FieldDef {
        FieldDef {
            num,
            base,
            size: base.size(),
        }
    }

    /// A fixed-size field, used for strings and inline arrays.
    pub const fn sized(num: u8, base: Base, size: u8) -> FieldDef {
        FieldDef { num, base, size }
    }
}

/// One developer field entry appended to a definition message.
#[derive(Debug, Clone, Copy)]
pub struct DevFieldDef {
    pub num: u8,
    pub size: u8,
    pub developer_data_index: u8,
}

impl DevFieldDef {
    pub const fn new(num: u8, size: u8, developer_data_index: u8) -> DevFieldDef {
        DevFieldDef {
            num,
            size,
            developer_data_index,
        }
    }
}

/// Global message numbers used by the writer.
pub mod mesg {
    pub const FILE_ID: u16 = 0;
    pub const SESSION: u16 = 18;
    pub const LAP: u16 = 19;
    pub const RECORD: u16 = 20;
    pub const EVENT: u16 = 21;
    pub const ACTIVITY: u16 = 34;
    pub const HRV: u16 = 78;
    pub const FIELD_DESCRIPTION: u16 = 206;
    pub const DEVELOPER_DATA_ID: u16 = 207;
}

/// Incremental FIT file writer.
struct LocalDef {
    local: u8,
    native_count: usize,
    developer_count: usize,
}

pub struct Writer {
    data: Vec<u8>,
    locals: HashMap<u16, LocalDef>,
    next_local: u8,
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Writer {
    pub fn new() -> Writer {
        Writer {
            data: Vec::new(),
            locals: HashMap::new(),
            next_local: 0,
        }
    }

    /// Emit a definition message for a global message number.
    pub fn define(&mut self, global: u16, fields: &[FieldDef]) {
        self.define_with_developer(global, fields, &[]);
    }

    /// Define a message that also carries developer fields.
    pub fn define_with_developer(
        &mut self,
        global: u16,
        fields: &[FieldDef],
        developer_fields: &[DevFieldDef],
    ) {
        let local = self.next_local;
        self.next_local += 1;
        let header = if developer_fields.is_empty() {
            0x40 | local
        } else {
            0x60 | local
        };
        self.data.push(header);
        self.data.push(0);
        self.data.push(0); // little endian
        self.data.extend_from_slice(&global.to_le_bytes());
        self.data.push(fields.len() as u8);
        for field in fields {
            self.data.push(field.num);
            self.data.push(field.size);
            self.data.push(field.base.code());
        }
        if !developer_fields.is_empty() {
            self.data.push(developer_fields.len() as u8);
            for field in developer_fields {
                self.data.push(field.num);
                self.data.push(field.size);
                self.data.push(field.developer_data_index);
            }
        }
        self.locals.insert(
            global,
            LocalDef {
                local,
                native_count: fields.len(),
                developer_count: developer_fields.len(),
            },
        );
    }

    /// Emit a data message; the global number must already be defined.
    pub fn write(&mut self, global: u16, values: &[Vec<u8>]) {
        self.write_with_developer(global, values, &[]);
    }

    /// Emit a data message with native followed by developer field values.
    pub fn write_with_developer(
        &mut self,
        global: u16,
        values: &[Vec<u8>],
        developer_values: &[Vec<u8>],
    ) {
        let definition = self
            .locals
            .get(&global)
            .expect("definition must be written first");
        assert_eq!(
            values.len(),
            definition.native_count,
            "value count must match the definition"
        );
        assert_eq!(
            developer_values.len(),
            definition.developer_count,
            "developer value count must match the definition"
        );
        self.data.push(definition.local);
        for value in values.iter().chain(developer_values) {
            self.data.extend_from_slice(value);
        }
    }

    /// Close the file with its header and trailing CRC.
    pub fn finish(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + 16);
        out.push(14); // header size
        out.push(0x20); // protocol version 2.0
        out.extend_from_slice(&2132u16.to_le_bytes()); // profile 21.32
        out.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        out.extend_from_slice(b".FIT");
        let header_crc = crc16(&out);
        out.extend_from_slice(&header_crc.to_le_bytes());
        out.extend_from_slice(&self.data);
        let file_crc = crc16(&out);
        out.extend_from_slice(&file_crc.to_le_bytes());
        out
    }
}

/// Little-endian field value helpers.
pub fn u8v(v: u8) -> Vec<u8> {
    vec![v]
}

pub fn i8v(v: i8) -> Vec<u8> {
    vec![v as u8]
}

pub fn u16v(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

pub fn u32v(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

/// Fixed-size UTF-8/ASCII string field, zero-padded.
pub fn stringv(text: &str, size: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; size];
    let source = text.as_bytes();
    let copy_len = source.len().min(size);
    bytes[..copy_len].copy_from_slice(&source[..copy_len]);
    bytes
}

/// Array of scaled little-endian `UInt16` values.
pub fn u16_values(values: &[f64], scale: f64) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 2);
    for value in values {
        let scaled = (value * scale).round().clamp(0.0, u16::MAX as f64) as u16;
        bytes.extend_from_slice(&scaled.to_le_bytes());
    }
    bytes
}

pub fn i32v(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

/// Position in semicircles for a degree value.
pub fn semicircles(degrees: f64) -> Vec<u8> {
    i32v((degrees * (2_147_483_648.0 / 180.0)).round() as i32)
}

/// FIT timestamp value for a Unix timestamp.
pub fn timestamp(unix: i64) -> Vec<u8> {
    u32v((unix - FIT_EPOCH_OFFSET) as u32)
}

/// Altitude field value (profile scale 5, offset 500).
pub fn altitude(metres: f64) -> Vec<u8> {
    u16v(((metres + 500.0) * 5.0).round().clamp(0.0, 65535.0) as u16)
}

/// Distance field value (profile scale 100).
pub fn distance(metres: f64) -> Vec<u8> {
    u32v((metres * 100.0).round().clamp(0.0, u32::MAX as f64) as u32)
}

/// Speed field value (profile scale 1000).
pub fn speed(metres_per_second: f64) -> Vec<u8> {
    u16v((metres_per_second * 1000.0).round().clamp(0.0, 65535.0) as u16)
}

/// Duration field value (profile scale 1000).
pub fn seconds(value: f64) -> Vec<u8> {
    u32v((value * 1000.0).round().clamp(0.0, u32::MAX as f64) as u32)
}

/// Which kind of sample activity to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleSport {
    /// One hour of interval riding with power, cadence, and altitude.
    Ride,
    /// Forty minutes of steady running with heart rate and pace.
    Run,
}

/// Options for the sample generator.
#[derive(Debug, Clone, Copy)]
pub struct SampleOptions {
    pub sport: SampleSport,
    /// Start time as a Unix timestamp.
    pub start_unix: i64,
}

impl Default for SampleOptions {
    fn default() -> Self {
        SampleOptions {
            sport: SampleSport::Ride,
            start_unix: 1_763_000_000,
        }
    }
}

/// Deterministic pseudo-random value between -1 and 1 for a sample index.
fn wobble(i: u64, salt: u64) -> f64 {
    let x = (i as f64 * 12.9898 + salt as f64 * 78.233).sin() * 43758.5453;
    (x - x.floor()) * 2.0 - 1.0
}

/// Build a realistic sample FIT file, including the generated lap messages.
pub fn sample_file(options: SampleOptions) -> Vec<u8> {
    sample_file_with_laps(options, true)
}

/// Build a realistic sample FIT file without lap messages.
///
/// Used by the smoke-test suite and empty-state checks so a session can still
/// contain records, GPS, heart rate, and a summary without inventing laps.
pub fn sample_file_without_laps(options: SampleOptions) -> Vec<u8> {
    sample_file_with_laps(options, false)
}

fn sample_file_with_laps(options: SampleOptions, write_laps: bool) -> Vec<u8> {
    use mesg::{LAP, RECORD, SESSION};
    use Base::{Enum, Sint32, Sint8, Uint16, Uint32, Uint8};

    let ride = options.sport == SampleSport::Ride;
    let total = if ride { 3600u64 } else { 2400u64 };
    let start = options.start_unix;

    let mut writer = Writer::new();
    writer.define(
        RECORD,
        &[
            FieldDef::new(253, Uint32),
            FieldDef::new(0, Sint32),
            FieldDef::new(1, Sint32),
            FieldDef::new(2, Uint16),
            FieldDef::new(3, Uint8),
            FieldDef::new(4, Uint8),
            FieldDef::new(5, Uint32),
            FieldDef::new(6, Uint16),
            FieldDef::new(7, Uint16),
            FieldDef::new(13, Sint8),
        ],
    );
    writer.define(
        LAP,
        &[
            FieldDef::new(253, Uint32),
            FieldDef::new(2, Uint32),
            FieldDef::new(7, Uint32),
            FieldDef::new(9, Uint32),
            FieldDef::new(24, Enum),
            FieldDef::new(25, Enum),
        ],
    );
    writer.define(
        SESSION,
        &[
            FieldDef::new(253, Uint32),
            FieldDef::new(2, Uint32),
            FieldDef::new(5, Enum),
            FieldDef::new(7, Uint32),
            FieldDef::new(9, Uint32),
            FieldDef::new(11, Uint16),
            FieldDef::new(22, Uint16),
        ],
    );

    let mut distance_m = 0.0;
    let mut lat = 31.2304;
    let mut lon = 121.4737;
    let mut heading = 0.6;
    let mut heart_rate = if ride { 96.0 } else { 118.0 };
    let mut power_smooth = if ride { 150.0 } else { 0.0 };
    let mut ascent = 0.0;
    let mut previous_altitude: Option<f64> = None;
    let mut calories = 0.0;
    let mut lap_start = 0u64;
    let mut lap_distance = 0.0;
    let lap_every = 300u64;

    for i in 0..total {
        let t = i as f64;
        let altitude_m = 120.0 + 45.0 * (t / 520.0).sin() + 14.0 * (t / 97.0).sin();
        let target_power = if ride {
            let phase = i % 360;
            let base = if i < 600 {
                150.0
            } else if phase < 240 {
                255.0
            } else {
                125.0
            };
            base + 12.0 * wobble(i, 1)
        } else {
            0.0
        };
        power_smooth += (target_power - power_smooth) / 20.0;
        let power = if ride { power_smooth.max(0.0) } else { 0.0 };

        let speed_ms = if ride {
            (5.2 + power / 85.0 + 0.25 * wobble(i, 2)).max(2.0)
        } else {
            let block = (i / 240) % 4;
            let base = if block == 3 { 2.7 } else { 3.5 };
            (base + 0.15 * wobble(i, 3) + 0.2 * (t / 180.0).sin()).max(1.8)
        };
        distance_m += speed_ms;

        let target_hr = if ride {
            92.0 + power * 0.26
        } else {
            118.0 + (speed_ms - 2.7) * 34.0
        };
        heart_rate += (target_hr - heart_rate) / 28.0;

        let cadence = if ride {
            (82.0 + (power - 150.0) / 9.0 + 3.0 * wobble(i, 4)).clamp(60.0, 115.0)
        } else {
            (168.0 + (speed_ms - 3.0) * 9.0 + 3.0 * wobble(i, 5)).clamp(150.0, 190.0)
        };
        let temperature = 17.0 + (t / 3600.0) * 4.0;

        if let Some(previous) = previous_altitude {
            let gain = altitude_m - previous;
            if gain > 0.0 {
                ascent += gain;
            }
        }
        previous_altitude = Some(altitude_m);

        heading += 0.002 * (t / 300.0).sin();
        lat += (speed_ms / 6_371_000.0).to_degrees() * heading.cos();
        lon += (speed_ms / 6_371_000.0).to_degrees() * heading.sin() / lat.to_radians().cos();
        calories += if ride {
            power / 1000.0 * 1.1
        } else {
            speed_ms * 0.045
        };

        writer.write(
            RECORD,
            &[
                timestamp(start + i as i64),
                semicircles(lat),
                semicircles(lon),
                altitude(altitude_m),
                u8v(heart_rate.round().clamp(40.0, 220.0) as u8),
                u8v(cadence.round().clamp(0.0, 254.0) as u8),
                distance(distance_m),
                speed(speed_ms),
                // A run carries no power meter: the FIT "invalid" sentinel
                // keeps the field in the definition but empty in the data.
                u16v(if ride {
                    power.round().clamp(0.0, 65534.0) as u16
                } else {
                    0xFFFF
                }),
                i8v(temperature.round() as i8),
            ],
        );

        let is_last = i + 1 == total;
        if write_laps && ((i + 1 - lap_start) >= lap_every || is_last) {
            let lap_end = i;
            writer.write(
                LAP,
                &[
                    timestamp(start + lap_end as i64),
                    timestamp(start + lap_start as i64),
                    seconds((lap_end - lap_start) as f64),
                    distance(distance_m - lap_distance),
                    u8v(1), // distance trigger
                    u8v(if ride { 2 } else { 1 }),
                ],
            );
            lap_start = i + 1;
            lap_distance = distance_m;
        }
    }

    writer.write(
        SESSION,
        &[
            timestamp(start + total as i64 - 1),
            timestamp(start),
            u8v(if ride { 2 } else { 1 }),
            seconds((total - 1) as f64),
            distance(distance_m),
            u16v(calories.round().clamp(0.0, 65534.0) as u16),
            u16v(ascent.round().clamp(0.0, 65534.0) as u16),
        ],
    );

    writer.finish()
}
