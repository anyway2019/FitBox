use std::{fs, path::PathBuf};

use fitbox_core::synth::{
    self, distance, sample_file, sample_file_without_laps, seconds, semicircles, speed, stringv,
    timestamp, u16_values, u16v, u32v, u8v, Base, DevFieldDef, FieldDef, SampleOptions,
    SampleSport, Writer,
};

fn multisport_with_hrv_and_developer() -> Vec<u8> {
    use synth::mesg::{DEVELOPER_DATA_ID, EVENT, FIELD_DESCRIPTION, HRV, LAP, RECORD, SESSION};
    use Base::{Enum, Sint32, Sint8, Uint16, Uint32, Uint8};

    let start = 1_765_000_000i64;
    let mut writer = Writer::new();
    writer.define(
        DEVELOPER_DATA_ID,
        &[
            FieldDef::new(2, Enum),
            FieldDef::new(3, Uint8),
            FieldDef::new(4, Uint32),
        ],
    );
    writer.write(DEVELOPER_DATA_ID, &[u8v(1), u8v(0), u32v(7)]);
    writer.define(
        FIELD_DESCRIPTION,
        &[
            FieldDef::new(0, Uint8),
            FieldDef::new(1, Uint8),
            FieldDef::new(2, Enum),
            FieldDef::sized(3, Base::String, 28),
            FieldDef::new(6, Uint8),
            FieldDef::new(7, Base::Sint8),
            FieldDef::sized(8, Base::String, 12),
        ],
    );
    writer.write(
        FIELD_DESCRIPTION,
        &[
            u8v(0),
            u8v(0),
            u8v(132),
            stringv("running_dynamics_balance", 28),
            u8v(1),
            synth::i8v(0),
            stringv("rpm", 12),
        ],
    );
    writer.define_with_developer(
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
        &[DevFieldDef::new(0, 2, 0)],
    );
    writer.define(HRV, &[FieldDef::sized(0, Uint16, 8)]);

    let mut cumulative_distance = 0.0;
    let mut emit_record = |index: u64, unix: i64, run: bool, cumulative_distance: &mut f64| {
        let elapsed = index as f64;
        let speed_ms = if run {
            3.0 + 0.18 * (elapsed / 7.0).sin()
        } else {
            8.2 + 0.7 * (elapsed / 11.0).sin()
        };
        *cumulative_distance += speed_ms;
        let lat = 31.2304 + index as f64 * 0.000018;
        let lon = 121.4737 + index as f64 * 0.000024;
        let hr = if run {
            132 + (index % 18) as u8
        } else {
            142 + (index % 24) as u8
        };
        let cadence = if run {
            172 + (index % 7) as u8
        } else {
            86 + (index % 5) as u8
        };
        let altitude_m = 18.0 + (elapsed / 13.0).sin() * 7.0 + if run { 0.0 } else { 6.0 };
        writer.write_with_developer(
            RECORD,
            &[
                timestamp(unix),
                semicircles(lat),
                semicircles(lon),
                synth::altitude(altitude_m),
                u8v(hr),
                u8v(cadence),
                distance(*cumulative_distance),
                speed(speed_ms),
                u16v(if run {
                    0xFFFF
                } else {
                    (190 + index % 70) as u16
                }),
                synth::i8v((18.0 + (index % 7) as f64) as i8),
            ],
            &[u16v((49 + index % 8) as u16)],
        );
        if index % 10 == 9 {
            writer.write(HRV, &[u16_values(&[0.78, 0.82, 0.80, 0.84], 1000.0)]);
        }
    };

    for i in 0..70u64 {
        emit_record(i, start + i as i64, true, &mut cumulative_distance);
    }
    let ride_start = start + 150;
    for i in 0..110u64 {
        emit_record(
            i + 70,
            ride_start + i as i64,
            false,
            &mut cumulative_distance,
        );
    }

    // Device-style timer events and lap summaries let the UI exercise event
    // markers, session-scoped markers, and the lap table with readable FIT
    // profile enum labels (timer/start, lap/marker, distance, trail/road).
    writer.define(
        EVENT,
        &[
            FieldDef::new(253, Uint32),
            FieldDef::new(0, Enum),
            FieldDef::new(1, Enum),
            FieldDef::new(4, Uint8),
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
            FieldDef::new(39, Enum),
        ],
    );

    // Run timer start/stop, two run laps, then ride timer start/stop and two
    // ride laps. FIT event codes: timer=0, lap=9; start=0, stop=1, marker=3.
    writer.write(EVENT, &[timestamp(start), u8v(0), u8v(0), u8v(0)]);
    writer.write(
        LAP,
        &[
            timestamp(start + 34),
            timestamp(start),
            seconds(34.0),
            distance(102.0),
            u8v(1),
            u8v(1),
            u8v(3),
        ],
    );
    writer.write(EVENT, &[timestamp(start + 34), u8v(9), u8v(3), u8v(0)]);
    writer.write(
        LAP,
        &[
            timestamp(start + 69),
            timestamp(start + 35),
            seconds(34.0),
            distance(108.0),
            u8v(1),
            u8v(1),
            u8v(3),
        ],
    );
    writer.write(EVENT, &[timestamp(start + 69), u8v(0), u8v(1), u8v(0)]);
    writer.write(EVENT, &[timestamp(ride_start), u8v(0), u8v(0), u8v(1)]);
    writer.write(
        LAP,
        &[
            timestamp(ride_start + 54),
            timestamp(ride_start),
            seconds(54.0),
            distance(442.0),
            u8v(2),
            u8v(2),
            u8v(7),
        ],
    );
    writer.write(EVENT, &[timestamp(ride_start + 54), u8v(9), u8v(3), u8v(1)]);
    writer.write(
        LAP,
        &[
            timestamp(ride_start + 109),
            timestamp(ride_start + 55),
            seconds(54.0),
            distance(458.0),
            u8v(2),
            u8v(2),
            u8v(7),
        ],
    );
    writer.write(
        EVENT,
        &[timestamp(ride_start + 109), u8v(0), u8v(1), u8v(1)],
    );

    writer.define(
        SESSION,
        &[
            FieldDef::new(253, Uint32),
            FieldDef::new(2, Uint32),
            FieldDef::new(5, Enum),
            FieldDef::new(6, Enum),
            FieldDef::new(7, Uint32),
            FieldDef::new(9, Uint32),
            FieldDef::new(11, Uint16),
            FieldDef::new(22, Uint16),
        ],
    );
    writer.write(
        SESSION,
        &[
            timestamp(start + 69),
            timestamp(start),
            u8v(1),
            u8v(3),
            seconds(69.0),
            distance(210.0),
            u16v(38),
            u16v(9),
        ],
    );
    writer.write(
        SESSION,
        &[
            timestamp(ride_start + 109),
            timestamp(ride_start),
            u8v(2),
            u8v(7),
            seconds(109.0),
            distance(900.0),
            u16v(74),
            u16v(21),
        ],
    );
    writer.finish()
}

fn main() {
    let out = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir_all(&out).unwrap();
    let ride = sample_file(SampleOptions {
        sport: SampleSport::Ride,
        start_unix: 1_763_000_000,
    });
    let run_without_laps = sample_file_without_laps(SampleOptions {
        sport: SampleSport::Run,
        start_unix: 1_766_000_000,
    });
    fs::write(out.join("smoke-ride.fit"), ride).unwrap();
    fs::write(out.join("smoke-run.fit"), run_without_laps).unwrap();
    fs::write(
        out.join("smoke-multisport.fit"),
        multisport_with_hrv_and_developer(),
    )
    .unwrap();
}
