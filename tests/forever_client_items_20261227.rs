//! Quel'Shalla, the Perfect Darkness (276786), an item level 70 one-hand sword of The Darkened
//! Glaive in the Barrow Deeps. Three Warrior sims of 26 December 2026 were refused with "no item
//! with id 276786".
//!
//! Wowhead's Forever tooltip of 27 December 2026: 90 to 168 damage, speed 2.50, -11 Stamina, 1.0%
//! critical strike, +20 Attack Power and "Chance on hit: Increases Attack Power by 60 for 10 sec.
//! This effect is doubled against Demons." The buff is Avatar of Vengeance (1309318), whose rows
//! in client 1.60.1.71619 state 60 melee and ranged attack power and 60 more melee attack power
//! against Demons. No row and no tooltip states the rate, so it rolls the rate every chance on hit
//! without one has here.

use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const QUEL_SHALLA: i64 = 276786;
/// Sonya's Darkened Glaive: the same drop's sword without the bonuses, 90 to 168, speed 2.50 and
/// -11 Stamina.
const GLAIVE: i64 = 269027;
const AVATAR: i64 = 1309318;
/// The fixture lists no trinkets, so its main hand is the thirteenth item.
const MAIN_HAND: usize = 12;

fn wielding(item: i64, mob_type: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/mage/prepared-v2/board-warrior-20261126.request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(200);
    let player = &mut request["raid"]["parties"][0]["players"][0];
    player["equipment"]["items"][MAIN_HAND] = json!({ "id": item });
    for target in request["encounter"]["targets"].as_array_mut().unwrap() {
        target["mobType"] = json!(mob_type);
    }
    request
}

fn prepare(request: &Value) -> Value {
    prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err}"))
}

fn player(prepared: &Value) -> Value {
    let prepared: PreparedV2 = serde_json::from_value(prepared.clone()).unwrap();
    check_prepared(&prepared).unwrap_or_else(|err| panic!("{err:?}"));
    let result = simulate_prepared(&prepared).unwrap().result;
    result["raidMetrics"]["parties"][0]["players"][0].clone()
}

fn effects<'a>(prepared: &'a Value, kind: &str) -> Vec<&'a Value> {
    prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|effect| effect["kind"] == kind)
        .collect()
}

/// The buff's bit alone against nothing up, among the exported stat aura combinations.
fn avatar_gain(prepared: &Value, stat: &str) -> f64 {
    let stat_auras = effects(prepared, "stat_auras")[0];
    let bit = stat_auras["auras"]
        .as_array()
        .unwrap()
        .iter()
        .position(|aura| {
            aura.as_str()
                .is_some_and(|label| label.starts_with("Quel'Shalla"))
        })
        .expect("the buff is a stat aura");
    let combos = &stat_auras["combos"];
    combos[1 << bit][stat].as_f64().unwrap() - combos[0][stat].as_f64().unwrap()
}

#[test]
fn the_sword_carries_its_tooltip_stats() {
    let sword = prepare(&wielding(QUEL_SHALLA, "MobTypeUndead"));
    let glaive = prepare(&wielding(GLAIVE, "MobTypeUndead"));
    let gain = |name: &str| {
        let of = |prepared: &Value| prepared["player"]["stats"][name].as_f64().unwrap_or(0.0);
        of(&sword) - of(&glaive)
    };
    assert_eq!(gain("Stamina"), 0.0);
    assert!((gain("AttackPower") - 20.0).abs() < 1e-9);
    assert!(gain("MeleeCritRating") >= 14.0 || gain("PhysicalCritPercent") >= 1.0);
}

#[test]
fn the_chance_on_hit_grants_attack_power() {
    let prepared = prepare(&wielding(QUEL_SHALLA, "MobTypeUndead"));
    assert_eq!(avatar_gain(&prepared, "AttackPower"), 60.0);
    assert_eq!(avatar_gain(&prepared, "RangedAttackPower"), 60.0);
    // Not doubled against anything but Demons.
    assert!(effects(&prepared, "mob_type_bonus").iter().all(|effect| {
        !effect["aura"]
            .as_str()
            .is_some_and(|aura| aura.starts_with("Quel'Shalla"))
    }));
    let uptime = player(&prepared)["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|aura| aura["id"]["spellId"] == AVATAR)
        .map(|aura| aura["uptimeSecondsAvg"].as_f64().unwrap())
        .expect("the buff goes up");
    assert!(uptime > 0.0);
}

#[test]
fn the_chance_on_hit_is_doubled_against_demons() {
    let prepared = prepare(&wielding(QUEL_SHALLA, "MobTypeDemon"));
    assert_eq!(avatar_gain(&prepared, "AttackPower"), 60.0);
    let bonuses = effects(&prepared, "mob_type_bonus");
    let bonus = bonuses
        .iter()
        .find(|effect| {
            effect["aura"]
                .as_str()
                .is_some_and(|aura| aura.starts_with("Quel'Shalla"))
        })
        .unwrap_or_else(|| panic!("{bonuses:?}"));
    assert_eq!(bonus["melee_attack_power"], json!(60.0));
    player(&prepared);
}
