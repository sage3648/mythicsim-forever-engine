//! Totem of the Maelstrom 272432: a landed Lightning Bolt may give a Maelstrom Weapon stack, at
//! half the talent's rate for a minute of the bolt's cast time (docs/mechanics.md).
use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const TOTEM: i32 = 272432;
const BOLT: i32 = 15208;

/// An Enhancement Shaman who casts nothing but Lightning Bolt, for `iterations` fights.
fn request(relic: Option<i32>, iterations: i32) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/class-tuning-20261204/enhancement-shaman.request.json");
    let mut r: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let p = &mut r["raid"]["parties"][0]["players"][0];
    p.as_object_mut().unwrap().remove("itemSwap");
    p["enableItemSwap"] = json!(false);
    let items = p["equipment"]["items"].as_array_mut().unwrap();
    *items.last_mut().unwrap() = relic.map_or(json!({}), |id| json!({ "id": id }));
    p["rotation"]["priorityList"] = json!([
        {"action":{"castSpell":{"spellId":{"spellId":BOLT}}}},
    ]);
    r["encounter"]["duration"] = json!(60);
    r["encounter"]["durationVariation"] = json!(0);
    r["simOptions"]["iterations"] = json!(iterations);
    r["simOptions"]["debug"] = json!(iterations == 1);
    r["simOptions"]["randomSeed"] = json!("42");
    r
}

fn prepare(r: &Value, rules: Rules) -> Value {
    prepare_json_with(r.to_string().as_bytes(), "rust", rules).unwrap_or_else(|e| panic!("{e}"))
}

fn maelstrom(prepared: &Value) -> Value {
    prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "maelstrom_weapon")
        .expect("the fixture has the talent")
        .clone()
}

fn run(prepared: Value) -> Value {
    let p: PreparedV2 = serde_json::from_value(prepared).unwrap();
    check_prepared(&p).unwrap();
    simulate_prepared(&p).unwrap().result
}

#[test]
fn only_the_totem_under_forevers_rules_gives_the_bolt_a_rate() {
    let worn = maelstrom(&prepare(&request(Some(TOTEM), 1), Rules::Forever));
    let rank = worn["bolt_ppm"].as_f64().unwrap() * 2.0;
    assert!((6.0..=10.0).contains(&rank), "{worn}");
    for (relic, rules) in [
        (None, Rules::Forever),
        (Some(23199), Rules::Forever),
        (Some(TOTEM), Rules::GoReference),
    ] {
        let without = maelstrom(&prepare(&request(relic, 1), rules));
        assert!(without.get("bolt_ppm").is_none(), "{relic:?} {without}");
    }
}

/// The stacks the bolts give and the bolts that landed, with the melee chances taken away.
fn stacks(ppm: f64, iterations: i32) -> (f64, f64) {
    let mut prepared = prepare(&request(Some(TOTEM), iterations), Rules::Forever);
    for effect in prepared["effects"].as_array_mut().unwrap() {
        if effect["kind"] == "maelstrom_weapon" {
            effect["chances"] = json!([]);
            effect["bolt_ppm"] = json!(ppm);
        }
    }
    let result = run(prepared);
    let player = &result["raidMetrics"]["parties"][0]["players"][0];
    let bolts: f64 = player["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"]["spellId"] == BOLT && a["id"]["tag"].as_i64().unwrap_or(0) < 6)
        .flat_map(|a| a["targets"].as_array().unwrap())
        .map(|t| t["hits"].as_f64().unwrap_or(0.0) + t["crits"].as_f64().unwrap_or(0.0))
        .sum();
    let procs = player["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == 408505)
        .map_or(0.0, |a| a["procsAvg"].as_f64().unwrap_or(0.0));
    (procs, bolts / f64::from(iterations))
}

#[test]
fn a_landed_bolt_gives_one_stack_and_only_with_the_rate() {
    let (none, bolts) = stacks(0.0, 20);
    assert_eq!(none, 0.0);
    assert!(bolts > 20.0, "{bolts}");
    // Certain: every landed bolt gives a stack, short of the ones still in flight at the end.
    let (all, bolts) = stacks(1e6, 20);
    assert!((bolts - 1.1..=bolts).contains(&all), "{all} of {bolts}");
}

#[test]
fn the_chance_follows_the_cast_time() {
    // Without another source of stacks nearly every bolt is a 2.379 s cast or one a single
    // stack made 20% shorter, so the chance is between the two casts' at 5 a minute.
    let (procs, bolts) = stacks(5.0, 4_000);
    let chance = procs / bolts;
    let full = 5.0 * 2.379 / 60.0;
    assert!(
        (full * 0.8..full).contains(&chance),
        "{chance} against {full}"
    );
}
