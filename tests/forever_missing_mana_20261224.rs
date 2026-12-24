//! `Player.missing_mana_percent`, a Rust-only field: every fight starts that much of the maximum
//! mana short, so a player can see how a rotation plays once mana runs low.

use forever_engine::{prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

const SHAMAN: &str = "class-tuning-20261204/enhancement-shaman";

fn request(missing: Option<f64>) -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fixtures/{SHAMAN}.request.json"));
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(50);
    if let Some(missing) = missing {
        request["raid"]["parties"][0]["players"][0]["missingManaPercent"] = json!(missing);
    }
    serde_json::to_vec(&request).unwrap()
}

fn prepared(missing: Option<f64>) -> Value {
    prepare_json_with(&request(missing), "missing-mana", Rules::Forever).unwrap()
}

fn dps(missing: Option<f64>) -> f64 {
    let prepared = serde_json::from_value(prepared(missing)).unwrap();
    let report = simulate_prepared(&prepared).unwrap();
    report.result["raidMetrics"]["dps"]["avg"].as_f64().unwrap()
}

#[test]
fn a_full_start_is_the_request_without_the_field() {
    let mut full = prepared(Some(0.0));
    let absent = prepared(None);
    assert!(absent["player"]["mana"].get("missing_at_start").is_none());
    full["request_sha256"] = absent["request_sha256"].clone();
    assert_eq!(full, absent);
    assert_eq!(dps(Some(0.0)), dps(None));
}

#[test]
fn less_mana_at_the_start_costs_damage() {
    assert_eq!(
        prepared(Some(80.0))["player"]["mana"]["missing_at_start"],
        json!(0.8)
    );
    let (full, low, empty) = (dps(None), dps(Some(80.0)), dps(Some(100.0)));
    assert!(empty < low && low < full, "{empty} {low} {full}");
}

#[test]
fn a_percent_out_of_range_is_refused() {
    for missing in [-1.0, 100.5] {
        assert!(
            prepare_json_with(&request(Some(missing)), "missing-mana", Rules::Forever).is_err()
        );
    }
}
