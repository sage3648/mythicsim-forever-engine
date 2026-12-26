//! Teebu's Blazing Longsword (1728): "Chance on hit: Blasts a target for 140 Fire damage." Its
//! client row states no rate, so it rolled the 1.08 procs a minute assumed for such a chance on
//! hit. Public Forever logs of 1 to 24 December 2026 count 1.95 a minute of the sword's own speed
//! (8,196 procs on 87,104 landed hits of 28 wearers, `MEASURED_CHANCE_ON_HIT_PPM`).

use forever_engine::{prepare_json_with, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

const TEEBUS: i64 = 1728;
const IRONFOE: i64 = 11684;

/// The Combat Rogue board request of 4 December 2026 with the sword in place of Ironfoe.
fn request() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/rogue-tuning-20261204/combat-rogue.request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let items = request["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    let main_hand = items
        .iter_mut()
        .find(|item| item["id"] == IRONFOE)
        .expect("the request wears Ironfoe");
    *main_hand = json!({ "id": TEEBUS });
    request
}

/// The sword rolls 1.95 procs a minute of its own 2.9 second speed on every hit it can proc from.
#[test]
fn teebus_blazing_longsword_rolls_its_measured_rate() {
    let prepared = prepare_json_with(request().to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err:?}"));
    let proc = prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| {
            effect["trigger_aura"]
                .as_str()
                .is_some_and(|aura| aura.contains("Teebu's Blazing Longsword"))
        })
        .expect("the sword's chance on hit");
    let chances = proc["chances"].as_array().unwrap();
    assert!(!chances.is_empty());
    for chance in chances {
        let chance = chance["chance"].as_f64().unwrap();
        assert!(
            (chance - 1.95 * 2.9 / 60.0).abs() < 1e-9,
            "{chance} is not 1.95 a minute of 2.9 s"
        );
    }
}
