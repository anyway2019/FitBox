use fitbox_core::{
    export::{export_csv_with_fields, export_json_with_fields},
    parse_activity, synth, valid_expression, DerivedFieldRegistry, DeveloperSample, Formula,
    FormulaError,
};

#[test]
fn grammar_is_bounded_and_rejects_unsupported_input() {
    for bad in [
        "",
        "pwoer",
        "hrv",
        "power()",
        "1e9",
        "call(1)",
        "1;2",
        "1.0.2",
        "dev(0,256)",
        "grade(0m)",
        "(power",
        "power+",
        "power.x",
        "power + 体重",
        "power / / 5",
    ] {
        assert!(!valid_expression(bad), "{bad}");
    }
    assert!(!valid_expression(&"-".repeat(161)));
    assert!(!valid_expression(&format!("{}power", "-".repeat(28))));
    assert!("=power".parse::<Formula>().is_err());
    assert!("x[,] = power".parse::<Formula>().is_err());
    assert!("=bad, CSV=power".parse::<Formula>().is_err());
    let mut fields = Vec::new();
    let formula = "p[W]=power".parse::<Formula>().unwrap();
    formula.clone().add_to(&mut fields).unwrap();
    assert_eq!(formula.add_to(&mut fields), Err(FormulaError::Duplicate));
    let mut registry = DerivedFieldRegistry::builtin();
    let mut duplicate = registry.get("power_to_weight").unwrap().clone();
    duplicate.expression = "power + 2".into();
    assert!(!registry.register(duplicate));
    assert_eq!(
        registry.get("power_to_weight").unwrap().expression,
        "power / weight_kg"
    );
}

#[test]
fn formulas_align_with_records_and_preserve_gaps_zeroes_and_developer_ids() {
    let mut a = parse_activity("ride.fit".into(), &synth::sample_file(Default::default())).unwrap();
    a.records.truncate(3);
    a.records[1].t = 7.;
    a.records[2].t = 21.;
    for (r, p) in a.records.iter_mut().zip([Some(210.), None, Some(0.)]) {
        r.power = p;
    }
    a.weight_kg = None;
    let ratio = "wkg[W/kg]=power / weight_kg".parse::<Formula>().unwrap();
    assert_eq!(ratio.evaluate(&a), vec![None; 3]);
    a.weight_kg = Some(70.);
    assert_eq!(ratio.evaluate(&a), [Some(3.), None, Some(0.)]);
    let run = |s: &str| format!("test={s}").parse::<Formula>().unwrap().evaluate(&a);
    assert_eq!(
        run("2 + 3 * (power - 10) / 2"),
        [Some(302.), None, Some(-13.)]
    );
    assert_eq!(run("8 / 4 / 2"), [Some(1.); 3]);
    assert_eq!(run("-1/power")[2], None);
    for index in [0, 1] {
        a.records[0].developer_fields.push(DeveloperSample {
            name: "a".into(),
            value: 5. + index as f64,
            developer_data_index: Some(index),
            field_definition_number: Some(2),
        });
    }
    assert_eq!(
        "d=dev(1,2)-dev(0,2)"
            .parse::<Formula>()
            .unwrap()
            .evaluate(&a),
        [Some(1.), None, None]
    );
    let fields = [ratio];
    let csv = export_csv_with_fields(&a, &fields);
    assert_eq!(
        csv.lines()
            .map(|line| line.rsplit(',').next().unwrap())
            .collect::<Vec<_>>(),
        ["derived:wkg", "3", "", "0"]
    );
    let json: serde_json::Value =
        serde_json::from_str(&export_json_with_fields(&a, &fields).unwrap()).unwrap();
    let field = &json["derived_fields"][0];
    assert_eq!(field["source"], "Derived");
    assert_eq!(field["unit"], "W/kg");
    assert_eq!(field["sample_count"], 2);
    assert_eq!(field["min"], 0.);
    assert_eq!(field["max"], 3.);
}

#[test]
fn grade_and_thresholds_respect_session_edges_and_available_duration() {
    use fitbox_core::metrics::{estimate_ftp, ftp_estimate_basis, power_curve};
    let mut a = parse_activity("ride.fit".into(), &synth::sample_file(Default::default())).unwrap();
    for (i, r) in a.records.iter_mut().enumerate() {
        r.power = Some(200.);
        r.distance = Some(i as f64 * 10.);
        r.altitude = Some(i as f64);
    }
    for (seconds, factor) in [(300, 0.85), (600, 0.9), (1200, 0.95)] {
        let records = &a.records[..seconds + 1];
        let efforts = power_curve(records);
        let (basis, scale) = ftp_estimate_basis(&efforts).unwrap();
        assert_eq!(basis.seconds, seconds as u32);
        assert_eq!(factor, scale);
        assert_eq!(estimate_ftp(records), Some(200. * factor));
    }
    a.records.truncate(24);
    a.sessions = vec![
        fitbox_core::Session {
            record_start: 0,
            record_end: 12,
            ..Default::default()
        },
        fitbox_core::Session {
            record_start: 12,
            record_end: 24,
            ..Default::default()
        },
    ];
    let grade = "slope[%]=grade(30m)"
        .parse::<Formula>()
        .unwrap()
        .evaluate(&a);
    assert_eq!(grade[5], Some(10.));
    assert_eq!(grade[11], None);
    assert_eq!(grade[12], None);
    assert_eq!(grade[17], Some(10.));
}

#[test]
fn a_ninth_field_is_rejected_before_evaluation() {
    let mut fields = Vec::new();
    for i in 0..8 {
        format!("p{i}=power")
            .parse::<Formula>()
            .unwrap()
            .add_to(&mut fields)
            .unwrap();
    }
    assert_eq!(
        "extra=power"
            .parse::<Formula>()
            .unwrap()
            .add_to(&mut fields),
        Err(FormulaError::Limit)
    );
    assert_eq!(fields.len(), 8);
}
