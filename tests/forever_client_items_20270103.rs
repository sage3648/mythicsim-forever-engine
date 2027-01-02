//! Three trinkets of Umbrinoth's encounter in the Barrow Deeps that refused players' sims with "no
//! item with id N" up to 3 January 2027: Right Tusk of Umbrinoth (280573; Protection Warriors and
//! Subtlety Rogues), Left Tusk of Umbrinoth (278990) and Ravenlock's War Horn (286014; a
//! Subtlety Rogue and an Arcane Mage).
//!
//! Wowhead's Forever tooltips of 3 January 2027 and the rows of client 1.60.1.71619:
//!
//! - Right Tusk, item level 72: "Reduces chance to be Dodged or Parried by 1.1%" and "Melee and
//!   ranged attacks against Demons have a chance to deal 368 to 416 Shadowflame damage. (100ms
//!   cooldown)" (equip aura 1309322, which casts 1309323).
//! - Left Tusk, item level 72: "Improves your chance to hit by 1.1%" and "Harmful spell casts
//!   against Demons have a chance to deal 368 to 416 Shadowflame damage. (100ms cooldown)" (equip
//!   aura 1309320, which casts 1309321).
//! - War Horn, item level 65, no stats: "Use: Summon Loren Ravenlock to assist you in battle
//!   against Umbrinoth. (5 Min Cooldown)" (spell 1319256, a Send Event).
//!
//! The expertise and the hit apply. The Shadowflame procs and the summon are left out: no row or
//! tooltip states the procs' chance and the logs read that day hold no hit of either, and no row
//! states what the ally deals (docs/mechanics.md). So a tusk is its one stat and the horn is an
//! empty slot, whatever the target.

use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const RIGHT_TUSK: i64 = 280573;
const LEFT_TUSK: i64 = 278990;
const WAR_HORN: i64 = 286014;
/// The spells the tusks' equip auras cast, and the auras themselves.
const TUSK_SPELLS: [i64; 4] = [1309320, 1309321, 1309322, 1309323];
/// The horn's use.
const SUMMON_RAVENLOCK: i64 = 1319256;

/// The boards list no trinkets and a Subtlety Rogue fixture wears two.
const FIXTURES: [&str; 3] = [
    "fixtures/mage/prepared-v2/board-protection-warrior-20261119.request.json",
    "fixtures/mage/prepared-v2/board-arcane-mage-20261119.request.json",
    "fixtures/rogue-tuning-20261204/subtlety-rogue.request.json",
];

/// A fixture against one creature type, with its own trinkets taken off and `trinket` worn, or no
/// trinket at all for 0. Items equip by their type, so the trinket goes last in the list.
fn wearing(fixture: &str, trinket: i64, mob_type: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(200);
    for target in request["encounter"]["targets"].as_array_mut().unwrap() {
        target["mobType"] = json!(mob_type);
    }
    let items = request["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    items.retain(|item| {
        let id = item["id"].as_i64().unwrap_or(0);
        id != 0 && !is_trinket(id)
    });
    if trinket != 0 {
        items.push(json!({ "id": trinket }));
    }
    request
}

/// Whether the reference database or the client rows hold this id as a trinket.
fn is_trinket(id: i64) -> bool {
    ["data/items.jsonl", "data/forever-client-items.jsonl"]
        .iter()
        .any(|file| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
            fs::read_to_string(path).unwrap().lines().any(|line| {
                line.starts_with(&format!("{{\"id\":{id},"))
                    && line.contains("\"type\":\"ItemTypeTrinket\"")
            })
        })
}

fn prepare(request: &Value) -> Value {
    prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err}"))
}

fn simulate(prepared: &Value) -> Value {
    let prepared: PreparedV2 = serde_json::from_value(prepared.clone()).unwrap();
    check_prepared(&prepared).unwrap_or_else(|err| panic!("{err:?}"));
    let result = simulate_prepared(&prepared).unwrap().result;
    result["raidMetrics"]["parties"][0]["players"][0].clone()
}

fn stat(prepared: &Value, name: &str) -> f64 {
    prepared["player"]["stats"][name].as_f64().unwrap_or(0.0)
}

/// The stats that differ between two preparations, with what the first has over the second.
fn stat_gains(with: &Value, without: &Value) -> Vec<(String, f64)> {
    let names = |prepared: &Value| -> Vec<String> {
        prepared["player"]["stats"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    let mut all = names(with);
    all.extend(names(without));
    all.sort();
    all.dedup();
    all.into_iter()
        .map(|name| {
            let gain = stat(with, &name) - stat(without, &name);
            (name, gain)
        })
        .filter(|(_, gain)| gain.abs() > 1e-9)
        .collect()
}

/// The two preparations differ in these stats by these amounts and in no other stat.
fn gains_only(with: &Value, without: &Value, expected: &[(&str, f64)], case: &str) {
    let gains = stat_gains(with, without);
    let names: Vec<&str> = gains.iter().map(|(name, _)| name.as_str()).collect();
    let wanted: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, wanted, "{case}: {gains:?}");
    for ((name, gain), (_, amount)) in gains.iter().zip(expected) {
        assert!((gain - amount).abs() < 1e-9, "{case}: {name} {gain}");
    }
}

/// The preparation without the hash of its request and the player's stat sheet: everything a
/// trinket with no effect leaves as it was.
fn rest(prepared: &Value) -> Value {
    let mut prepared = prepared.clone();
    prepared.as_object_mut().unwrap().remove("request_sha256");
    prepared["player"].as_object_mut().unwrap().remove("stats");
    prepared
}

/// 1.1% is 11 expertise rating, and nothing else of the preparation moves, against Demons as
/// against Beasts.
#[test]
fn the_right_tusk_is_its_expertise_alone() {
    for fixture in FIXTURES {
        for mob_type in ["MobTypeDemon", "MobTypeBeast"] {
            let case = format!("{fixture} {mob_type}");
            let without = prepare(&wearing(fixture, 0, mob_type));
            let with = prepare(&wearing(fixture, RIGHT_TUSK, mob_type));
            gains_only(
                &with,
                &without,
                &[("ExpertisePercent", 1.1), ("ExpertiseRating", 11.0)],
                &case,
            );
            assert_eq!(rest(&with), rest(&without), "{case}");
        }
    }
}

/// [`rest`] without the stat sheets the stat auras carry for each combination of buffs, which
/// hold the wearer's hit.
fn rest_but_stat_auras(prepared: &Value) -> Value {
    let mut prepared = rest(prepared);
    for effect in prepared["effects"].as_array_mut().unwrap() {
        if effect["kind"] == "stat_auras" {
            effect.as_object_mut().unwrap().remove("combos");
        }
    }
    prepared
}

/// 1.1% is 11 hit rating, which under Forever's rules is hit with attacks and with spells alike,
/// and nothing else of the preparation moves but the same hit on the stat auras' sheets.
#[test]
fn the_left_tusk_is_its_hit_alone() {
    for fixture in FIXTURES {
        for mob_type in ["MobTypeDemon", "MobTypeBeast"] {
            let case = format!("{fixture} {mob_type}");
            let without = prepare(&wearing(fixture, 0, mob_type));
            let with = prepare(&wearing(fixture, LEFT_TUSK, mob_type));
            gains_only(
                &with,
                &without,
                &[
                    ("MeleeHitRating", 11.0),
                    ("PhysicalHitPercent", 1.1),
                    ("SpellHitPercent", 1.1),
                    ("SpellHitRating", 11.0),
                ],
                &case,
            );
            assert_eq!(
                rest_but_stat_auras(&with),
                rest_but_stat_auras(&without),
                "{case}"
            );
        }
    }
}

/// No effect, spell or listener of the preparation names a tusk's or the horn's spell, against
/// Demons as against anything else, and the effect kinds are those of the empty slot.
#[test]
fn the_procs_and_the_summon_are_left_out() {
    let kinds = |prepared: &Value| -> Vec<String> {
        prepared["effects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|effect| effect["kind"].as_str().unwrap().to_string())
            .collect()
    };
    for fixture in FIXTURES {
        let without = prepare(&wearing(fixture, 0, "MobTypeDemon"));
        for trinket in [RIGHT_TUSK, LEFT_TUSK, WAR_HORN] {
            let with = prepare(&wearing(fixture, trinket, "MobTypeDemon"));
            assert_eq!(kinds(&with), kinds(&without), "{fixture} {trinket}");
            let text = with.to_string();
            for spell in TUSK_SPELLS.iter().chain([&SUMMON_RAVENLOCK]) {
                assert!(
                    !text.contains(&spell.to_string()),
                    "{fixture} {trinket}: spell {spell} is prepared"
                );
            }
            assert!(!text.contains("Tusk of Umbrinoth"), "{fixture} {trinket}");
            assert!(!text.contains("Ravenlock"), "{fixture} {trinket}");
        }
    }
}

/// The horn has no stats and its use is never pressed: but for the hash of the request, the
/// preparation is that of the character without it, and so are the fights, to the last digit.
#[test]
fn the_war_horn_is_an_empty_slot() {
    for fixture in FIXTURES {
        let without = prepare(&wearing(fixture, 0, "MobTypeDemon"));
        let with = prepare(&wearing(fixture, WAR_HORN, "MobTypeDemon"));
        assert_ne!(with["request_sha256"], without["request_sha256"]);
        gains_only(&with, &without, &[], fixture);
        assert_eq!(rest(&with), rest(&without), "{fixture}");
        assert_eq!(simulate(&with), simulate(&without), "{fixture}");
    }
}

/// Each wearer sims, and no action of the fight is a tusk's Shadowflame hit or the horn's use.
#[test]
fn a_sim_with_each_item_runs() {
    for fixture in FIXTURES {
        let without = simulate(&prepare(&wearing(fixture, 0, "MobTypeDemon")));
        for trinket in [RIGHT_TUSK, LEFT_TUSK, WAR_HORN] {
            let player = simulate(&prepare(&wearing(fixture, trinket, "MobTypeDemon")));
            let dps = player["dps"]["avg"].as_f64().unwrap();
            assert!(dps.is_finite() && dps > 0.0, "{fixture} {trinket}: {dps}");
            for action in player["actions"].as_array().unwrap() {
                let id = &action["id"];
                let spell = id["spellId"].as_i64().unwrap_or(0);
                assert!(
                    !TUSK_SPELLS.contains(&spell) && spell != SUMMON_RAVENLOCK,
                    "{fixture} {trinket}: {id}"
                );
                assert_ne!(id["itemId"].as_i64(), Some(trinket), "{fixture} {trinket}");
            }
            assert_eq!(
                player["actions"].as_array().unwrap().len(),
                without["actions"].as_array().unwrap().len(),
                "{fixture} {trinket}"
            );
        }
    }
}

/// The reference's rules do not read the client rows.
#[test]
fn the_reference_rules_still_refuse_them() {
    for trinket in [RIGHT_TUSK, LEFT_TUSK, WAR_HORN] {
        let request = wearing(FIXTURES[0], trinket, "MobTypeDemon");
        let reason = prepare_json_with(request.to_string().as_bytes(), "rust", Rules::GoReference)
            .unwrap_err()
            .to_string();
        assert!(
            reason.contains(&format!("no item with id {trinket}")),
            "{reason}"
        );
    }
}
