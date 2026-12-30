//! Forever's rules: a hit the warrior deals to themselves gives no Enrage (docs/mechanics.md,
//! 30 December 2026). The Goblin Sapper Charge's half on its user is the only such hit a
//! warrior's sim has.

use forever_engine::{check_prepared, prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

const ENRAGE: &str = "{SpellID: 12880}";

/// A Fury Warrior nothing attacks, with a Sapper Charge and no other source of damage taken.
fn request() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/mage/prepared-v2/warrior-slayers-crest.request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["raid"]["parties"][0]["players"][0]["talentsString"] =
        json!("30303213102-050530035120100231-2");
    request["simOptions"] =
        json!({"iterations": 200, "randomSeed": "42", "debugFirstIteration": true});
    request
}

fn prepared() -> Value {
    prepare_json_with(request().to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err:?}"))
}

/// Enrage's gains a fight, and whether the Sapper Charge went off.
fn enrages(prepared: &Value) -> (f64, bool) {
    let prepared = serde_json::from_value(prepared.clone()).unwrap();
    check_prepared(&prepared).unwrap();
    let result = simulate_prepared(&prepared).unwrap().result;
    let player = &result["raidMetrics"]["parties"][0]["players"][0];
    let gains = player["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|aura| aura["id"]["spellId"] == 12880)
        .and_then(|aura| aura["procsAvg"].as_f64())
        .unwrap_or(0.0);
    let sapper = result["logs"].as_str().unwrap().contains("{ItemID: 10646}");
    (gains, sapper)
}

#[test]
fn the_sapper_charge_gives_its_own_user_no_enrage() {
    let mut prepared = prepared();
    let (gains, sapper) = enrages(&prepared);
    assert!(sapper, "the Sapper Charge was used");
    assert_eq!(gains, 0.0, "{ENRAGE} gains a fight");

    // Without the rule the same fights do enrage, so the zero above comes from it.
    let enrage = prepared["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|effect| effect["kind"] == "warrior_enrage")
        .unwrap();
    assert_eq!(enrage["ignores_own_hits"], true);
    enrage.as_object_mut().unwrap().remove("ignores_own_hits");
    assert!(enrages(&prepared).0 > 0.1);
}
