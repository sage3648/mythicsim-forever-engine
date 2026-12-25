//! A swap set weapon with haste of its own (Parallax, a staff with 2% melee, ranged and spell
//! haste) changes the prepared player's cast speed once it is worn. The runtime already moves
//! the cast speed with the weapon's speed aura, as it does the melee speed, but the gate knew
//! only the melee half, so a Manual Crowd Pummeler opener over such a weapon was refused ("an
//! item swap changes /player/cast_speed, which the runtime does not follow"): eight Best Gear
//! runs of Enhancement Shamans between 18 and 25 December 2026.

use forever_engine::{
    contracts::prepared_v2::PreparedV2, prepare_json_with, prepared_coverage, simulate_prepared,
    Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const SWAP: &str = "fixtures/forever-gaps/enhancement-shaman-swap-headmasters-charge.request.json";
const PARALLAX: i64 = 278671;
const MAIN_HAND: usize = 14;
const MULTIPLIER: &str = "/player/pseudo_stats/cast_speed_multiplier";
const CAST_SPEED: &str = "/player/cast_speed";

/// The fixture's Pummeler opener with Parallax as the weapon it swaps to.
fn prepared() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(SWAP);
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(20);
    request["raid"]["parties"][0]["players"][0]["itemSwap"]["items"][MAIN_HAND]["id"] =
        json!(PARALLAX);
    prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err}"))
}

fn swapped(value: &mut Value) -> &mut Vec<Value> {
    value["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|effect| effect["kind"] == "item_swap")
        .expect("an item swap effect")["swapped"]
        .as_array_mut()
        .unwrap()
}

fn change(value: &mut Value, path: &str) -> f64 {
    swapped(value)
        .iter()
        .find(|change| change["path"] == path)
        .unwrap_or_else(|| panic!("the swap changes {path}"))["value"]
        .as_f64()
        .unwrap()
}

fn refusals(value: &Value) -> Vec<String> {
    let prepared: PreparedV2 = serde_json::from_value(value.clone()).unwrap();
    prepared_coverage(&prepared)
}

#[test]
fn a_swap_set_weapon_with_haste_passes_the_gate() {
    let mut value = prepared();
    let reset = value["player"]["pseudo_stats"]["cast_speed_multiplier"]
        .as_f64()
        .unwrap();
    let reset_speed = value["player"]["cast_speed"].as_f64().unwrap();
    // The staff's 2% on what the reset has, and the cast speed that follows from it.
    let worn = change(&mut value, MULTIPLIER);
    assert!(
        (worn - reset * 1.02).abs() < 1e-12,
        "{worn} against {reset}"
    );
    let worn_speed = change(&mut value, CAST_SPEED);
    assert!((worn_speed - reset_speed / 1.02).abs() < 1e-12);
    assert_eq!(refusals(&value), Vec::<String>::new());
    let prepared: PreparedV2 = serde_json::from_value(value).unwrap();
    let result = simulate_prepared(&prepared).unwrap().result;
    let dps = &result["raidMetrics"]["parties"][0]["players"][0]["dps"]["avg"];
    assert!(dps.as_f64().unwrap() > 0.0);
}

/// The global cooldown of a spell is the hasted 1.5 seconds: the reset's cast speed while the
/// Pummeler is in the hand, the staff's once it is worn.
#[test]
fn the_global_cooldown_follows_the_staffs_haste() {
    let mut value = prepared();
    let reset_speed = value["player"]["cast_speed"].as_f64().unwrap();
    let worn_speed = change(&mut value, CAST_SPEED);
    value["sim"]["iterations"] = json!(1);
    value["sim"]["debug_first_iteration"] = json!(true);
    let prepared: PreparedV2 = serde_json::from_value(value).unwrap();
    let report = simulate_prepared(&prepared).unwrap();
    let log = report.result["logs"].as_str().unwrap();
    // The hasted global cooldowns the log prints, before and after the swap to the staff.
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut worn = false;
    for line in log.lines() {
        if line.contains("Item Swap to set Swap1") {
            worn = true;
        }
        let Some(gcd) = line
            .split("GCD = ")
            .nth(1)
            .and_then(|rest| rest.split('s').next())
            .and_then(|seconds| seconds.parse::<f64>().ok())
        else {
            continue;
        };
        // The 1.5 second ones; totems (1 second) and what is off it are left out.
        if gcd > 1.2 {
            if worn { &mut after } else { &mut before }.push(gcd);
        }
    }
    assert!(
        !before.is_empty() && !after.is_empty(),
        "{before:?} {after:?}"
    );
    let near = |gcd: &f64, speed: f64| (gcd - 1.5 * speed).abs() < 0.0006;
    // A melee ability's 1.5 seconds are not hasted (Stormstrike); a spell's are.
    let unhasted = |gcd: &f64| near(gcd, 1.0);
    assert!(worn_speed < reset_speed);
    assert!(
        before
            .iter()
            .all(|gcd| near(gcd, reset_speed) || unhasted(gcd)),
        "{before:?}"
    );
    assert!(
        !before.iter().any(|gcd| near(gcd, worn_speed)),
        "{before:?}"
    );
    assert!(
        after
            .iter()
            .all(|gcd| near(gcd, worn_speed) || unhasted(gcd)),
        "{after:?}"
    );
    assert!(after.iter().any(|gcd| near(gcd, worn_speed)), "{after:?}");
}

/// A cast speed the switched speed auras do not explain is still refused.
#[test]
fn a_cast_speed_the_speed_auras_do_not_explain_is_refused() {
    for path in [MULTIPLIER, CAST_SPEED] {
        let mut value = prepared();
        let entry = swapped(&mut value)
            .iter_mut()
            .find(|change| change["path"] == path)
            .unwrap();
        entry["value"] = json!(entry["value"].as_f64().unwrap() * 1.01);
        assert!(
            refusals(&value).contains(&format!(
                "an item swap changes {path}, which the runtime does not follow"
            )),
            "{path}: {:?}",
            refusals(&value)
        );
    }
}
