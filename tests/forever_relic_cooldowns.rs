//! Forever's two relics reduce remaining time on cast. Keep the same build and
//! use a single triggering cast so the next two strike times distinguish this
//! from a flat cooldown modifier, double counting a proc or counting a tick.
use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn setup(cast: i32, kind: &str, worn: bool) -> Value {
    let (spec, strike, item) = if cast == 20271 {
        ("protection-paladin", 10333, 278278)
    } else {
        ("enhancement-shaman", 17364, 278440)
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "fixtures/class-tuning-20261204/{spec}.request.json"
    ));
    let mut r: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let p = &mut r["raid"]["parties"][0]["players"][0];
    p.as_object_mut().unwrap().remove("itemSwap");
    p["enableItemSwap"] = json!(false);
    if worn {
        *p["equipment"]["items"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap() = json!({"id":item});
    }
    p["rotation"]["priorityList"] = json!([
        {"action":{"castSpell":{"spellId":{"spellId":strike}}}},
        {"action":{"castSpell":{"spellId":{"spellId":cast}},
            "condition":{"cmp":{"lhs":{"currentTime":{}},"op":"OpLt","rhs":{"const":{"val":"4s"}}}}}},
        {"action":{"wait":{"duration":{"const":{"val":"100ms"}}}}}
    ]);
    r["encounter"]["targets"][0]["mobType"] = json!(kind);
    r["encounter"]["duration"] = json!(18);
    r["encounter"]["durationVariation"] = json!(0);
    r["simOptions"]["iterations"] = json!(1);
    r["simOptions"]["debug"] = json!(true);
    r["simOptions"]["randomSeed"] = json!("42");
    r
}

fn run(r: &Value) -> String {
    let prepared = prepare_json_with(r.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|e| panic!("{e}"));
    let p: PreparedV2 = serde_json::from_value(prepared).unwrap();
    check_prepared(&p).unwrap();
    simulate_prepared(&p).unwrap().result["logs"]
        .as_str()
        .unwrap()
        .to_owned()
}
fn casts(log: &str, spell: i32) -> Vec<f64> {
    let marker = format!("Casting {{SpellID: {spell}}}");
    log.lines()
        .filter(|l| l.contains(&marker))
        .map(|l| l[1..l.find(']').unwrap()].parse().unwrap())
        .take(3)
        .collect()
}

#[test]
fn wild_sky_reduces_only_the_current_holy_strike_on_a_beast() {
    for (kind, worn, second) in [
        ("MobTypeBeast", true, 5.),
        ("MobTypeBeast", false, 6.),
        ("MobTypeUndead", true, 6.),
    ] {
        let log = run(&setup(20271, kind, worn));
        assert_eq!(casts(&log, 20271), [0.]);
        assert_eq!(casts(&log, 10333), [0., second, second + 6.]);
    }
}

#[test]
fn undergrove_counts_each_direct_shock_once_against_undead() {
    for shock in [10414, 10448, 10473] {
        for (kind, worn, second) in [
            ("MobTypeUndead", true, 7.5),
            ("MobTypeUndead", false, 8.),
            ("MobTypeBeast", true, 8.),
        ] {
            let log = run(&setup(shock, kind, worn));
            assert_eq!(casts(&log, shock), [1.5]);
            assert_eq!(casts(&log, 17364), [0., second, second + 8.]);
        }
    }
}

#[test]
fn the_shock_cast_counts_even_if_the_spell_misses() {
    let mut r = setup(10414, "MobTypeUndead", true);
    // Only the weapon and totem, to remove hit gear.
    let gear = r["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    gear.drain(..gear.len() - 2);
    r["simOptions"]["randomSeed"] = json!("27");
    let log = run(&r);
    assert!(log.contains("{SpellID: 10414} Miss"));
    assert_eq!(casts(&log, 17364), [0., 7.5, 15.5]);
}

#[test]
fn a_judgement_before_holy_strike_cannot_bank_a_reduction() {
    let mut r = setup(20271, "MobTypeBeast", true);
    r["raid"]["parties"][0]["players"][0]["rotation"]["priorityList"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    let log = run(&r);
    assert_eq!(casts(&log, 20271), [0.]);
    assert_eq!(casts(&log, 10333), [0., 6., 12.]);
}
