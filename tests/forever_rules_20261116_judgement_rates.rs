//! Forever's rules of 16 November 2026, each from counted combat logs or live client rows:
//!
//! - Only a white swing or Windfury Totem's weapon strike refreshes a paladin's judgement
//!   debuffs. Combat logs of a Retribution paladin (client 1.60.1.70938, after the hotfix of 14
//!   November 2026): a refresh followed 396 of 404 lone white swings and 13 of 13 totem strikes,
//!   and none of 173 Holy Strikes, 69 Judgements of Command, 75 Judgements of Righteousness, 23
//!   Judgements of Fury or 2 Hammers of Wrath.
//! - Measured chance on hit rates for seven weapons, from public Forever logs of 14 and 15
//!   November 2026 counted on isolated hits.
//! - Drakefang Butcher's Rend deals twice its damage to Dragonkin (live row and tooltip).
//!
//! The counts are in the comments at each rule. The Go reference keeps its own rules.

use forever_engine::{prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

/// The live Retribution reference's talents on the launch tree, which only Forever's rules take.
const RETRIBUTION: &str = "050050002-503-05233301001301351";

/// The fixture's main hand weapon's position in its equipment list (Blackblade of Shahram);
/// preparation places an item by its type, so a weapon here replaces it.
const MAIN_HAND: usize = 12;

fn request(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("fixtures/mage/prepared-v2/{name}.request.json"));
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(50);
    request["simOptions"]["debugFirstIteration"] = json!(false);
    request
}

fn prepared(request: &Value, rules: Rules) -> Value {
    let mut request = request.clone();
    if rules == Rules::Forever {
        request["raid"]["parties"][0]["players"][0]["talentsString"] = json!(RETRIBUTION);
    }
    prepare_json_with(request.to_string().as_bytes(), "rust", rules)
        .unwrap_or_else(|err| panic!("{err:?}"))
}

fn run(prepared: &Value) -> Value {
    let prepared = serde_json::from_value(prepared.clone()).unwrap();
    simulate_prepared(&prepared).unwrap().result
}

fn effect<'a>(prepared: &'a Value, kind: &str) -> &'a Value {
    prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| effect["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} effect"))
}

/// The Retribution reference wearing these items in these slots, the rest of its gear kept.
fn retribution_wearing(items: &[(usize, i64)]) -> Value {
    let mut request = request("production-retribution-paladin");
    let equipment = request["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    for (slot, id) in items {
        equipment[*slot] = json!({ "id": id });
    }
    request
}

/// The chance a swing of the weapon rolls its chance on hit, from the proc whose trigger aura
/// names the item.
fn swing_chance(prepared: &Value, item: &str) -> f64 {
    let proc = prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| {
            effect["trigger_aura"]
                .as_str()
                .is_some_and(|aura| aura.contains(item))
        })
        .unwrap_or_else(|| panic!("{item}'s chance on hit"));
    let chances = proc["chances"].as_array().unwrap();
    assert!(!chances.is_empty(), "{item} rolls on no hit");
    let first = chances[0]["chance"].as_f64().unwrap();
    for chance in chances {
        assert!((chance["chance"].as_f64().unwrap() - first).abs() < 1e-12);
    }
    first
}

// ---------------------------------------------------------------------------------------------
// Judgement debuffs.
// ---------------------------------------------------------------------------------------------

/// Under Forever's rules the judgement refresh hears only white swings and the totem's strike;
/// the reference keeps every landed melee hit.
#[test]
fn judgement_refresh_hears_white_swings_only_under_forever_rules() {
    let request = request("production-retribution-paladin");
    let forever = prepared(&request, Rules::Forever);
    assert_eq!(
        effect(&forever, "judgement_refresh")["white_swings_only"],
        true
    );
    let reference = prepared(&request, Rules::GoReference);
    assert!(effect(&reference, "judgement_refresh")
        .get("white_swings_only")
        .is_none());
}

/// White swings still keep Judgement of the Crusader up between judgements: the debuff is on
/// the target for most of the fight under both rules.
#[test]
fn white_swings_keep_the_judgement_up() {
    let request = request("production-retribution-paladin");
    for rules in [Rules::Forever, Rules::GoReference] {
        let result = run(&prepared(&request, rules));
        // Judgement of the Crusader's debuff, every rank.
        let duration = result["encounterMetrics"]["targets"][0]["auras"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|aura| {
                [20188, 20300, 20301, 20302, 20303]
                    .iter()
                    .any(|id| aura["id"]["spellId"] == json!(id))
            })
            .map(|aura| aura["uptimeSecondsAvg"].as_f64().unwrap_or(0.0))
            .fold(0.0, f64::max);
        assert!(duration > 60.0, "{rules:?}: {duration}");
    }
}

// ---------------------------------------------------------------------------------------------
// Measured chance on hit rates.
// ---------------------------------------------------------------------------------------------

/// Stoneslayer (9418) rolls 1.95 a minute and The Black Knight (12974) 0.6, by each weapon's
/// speed, in place of the 1.08 assumed for a rateless chance on hit.
#[test]
fn measured_stoneslayer_and_black_knight_rates() {
    for (id, name, ppm, weapon_speed) in [
        (9418, "Stoneslayer", 1.95, 3.9),
        (12974, "The Black Knight", 0.6, 1.9),
    ] {
        let prepared = prepared(&retribution_wearing(&[(MAIN_HAND, id)]), Rules::Forever);
        let speed = prepared["melee"]["main_hand"]["swing_speed"]
            .as_f64()
            .unwrap();
        assert_eq!(speed, weapon_speed, "{name} is not the main hand");
        let chance = swing_chance(&prepared, name);
        assert!(
            (chance - ppm * speed / 60.0).abs() < 1e-9,
            "{name}: {chance} at {speed}"
        );
    }
}

/// Toxic Revenger (9453) 1.8, Meteor Shard (6220) 1.55, Bite of Serra'kis (6904) 1.45, and
/// Stinging Viper (6472) 1.75 in place of the reference's 3.2, each by its own speed.
#[test]
fn measured_one_hand_rates() {
    for (id, name, ppm, weapon_speed) in [
        (811, "Axe of the Deep Woods", 1.9, 2.7),
        (9453, "Toxic Revenger", 1.8, 1.9),
        (6220, "Meteor Shard", 1.55, 1.8),
        (6904, "Bite of Serra'kis", 1.45, 1.3),
        (6472, "Stinging Viper", 1.75, 2.8),
    ] {
        let prepared = prepared(&retribution_wearing(&[(MAIN_HAND, id)]), Rules::Forever);
        let speed = prepared["melee"]["main_hand"]["swing_speed"]
            .as_f64()
            .unwrap();
        assert_eq!(speed, weapon_speed, "{name} is not the main hand");
        let chance = swing_chance(&prepared, name);
        assert!(
            (chance - ppm * speed / 60.0).abs() < 1e-9,
            "{name}: {chance} at {speed}"
        );
    }
}

/// Later Forever log counts, by weapon. Darrowspike shares Bonechill Hammer's
/// damage spell but has no measured rate of its own.
#[test]
fn measured_damage_proc_rates_are_item_specific_and_forever_only() {
    for (id, name, speed, measured, reference) in [
        (10761, "Coldrage Dagger", 1.5, 2.95, 2.2),
        (13401, "The Cruel Hand of Timmy", 1.8, 2.05, 0.65),
        (13984, "Darrowspike", 1.5, 1.0, 1.0),
        (14487, "Bonechill Hammer", 2.4, 1.95, 1.0),
        (19099, "Glacial Blade", 1.8, 1.35, 1.4),
        (19100, "Electrified Dagger", 1.8, 1.3, 1.4),
        (267369, "Wolfsbane", 3.4, 2.25, 2.7),
        (272999, "Barbaric Crossbow", 2.0, 3.05, 3.2),
    ] {
        let mut req = match id {
            267369 => request("retribution-paladin-wolfsbane"),
            272999 => request("marksmanship-hunter-barbaric-crossbow"),
            _ => request("warrior-bonechill-hammer"),
        };
        let player = &mut req["raid"]["parties"][0]["players"][0];
        // The two rulesets have different talent trees. Neither is needed here.
        player["talentsString"] = json!("");
        if id != 272999 {
            player["equipment"]["items"][MAIN_HAND] = json!({ "id": id });
        }
        for (rules, ppm) in [(Rules::Forever, measured), (Rules::GoReference, reference)] {
            let prepared = prepare_json_with(req.to_string().as_bytes(), "rust", rules)
                .unwrap_or_else(|err| panic!("{name} {rules:?}: {err:?}"));
            let chance = swing_chance(&prepared, name);
            assert!(
                (chance - ppm * speed / 60.0).abs() < 1e-9,
                "{name} {rules:?}: {chance} at {speed}"
            );
        }
    }
}

/// Public Forever counts in EV-0136, EV-0146, EV-0153, EV-0183, EV-0300 and EV-0319.
/// Naraxis' Fang shares Wyvern Tailspike's poison but has no rate of its own.
#[test]
fn measured_chance_on_hit_uses_the_item_and_its_own_hand() {
    for (id, name, speed, ppm) in [
        (2256, "Skeletal Club", 2.6, 0.95),
        (3194, "Black Malice", 3.3, 1.95),
        (3336, "Flesh Piercer", 2.0, 0.95),
        (4449, "Naraxis' Fang", 1.6, 1.08),
        (5752, "Wyvern Tailspike", 1.8, 2.05),
        (7730, "Cobalt Crusher", 3.2, 2.0),
        (8190, "Hanzo Sword", 1.5, 0.95),
        (12777, "Blazing Rapier", 2.4, 1.0),
        (12791, "Barman Shanker", 2.0, 1.95),
        (13399, "Gargoyle Shredder Talons", 1.8, 2.0),
        (15814, "Hameya's Slayer", 2.0, 1.0),
        (15853, "Windreaper", 2.3, 2.0),
        (17738, "Claw of Celebras", 1.8, 2.0),
    ] {
        let (fixture, slot) = match id {
            3194 | 7730 => ("production-retribution-paladin", MAIN_HAND),
            13399 | 17738 => ("apl-rogue-combo-energy", MAIN_HAND + 1),
            15853 => ("warrior-bonechill-hammer", MAIN_HAND),
            _ => ("apl-rogue-combo-energy", MAIN_HAND),
        };
        let mut req = request(fixture);
        let player = &mut req["raid"]["parties"][0]["players"][0];
        player["talentsString"] = json!("");
        player["equipment"]["items"][slot] = json!({ "id": id });
        let prepared = prepare_json_with(req.to_string().as_bytes(), "rust", Rules::Forever)
            .unwrap_or_else(|err| panic!("{name}: {err:?}"));
        let hand = if slot == MAIN_HAND {
            "main_hand"
        } else {
            "off_hand"
        };
        assert_eq!(prepared["melee"][hand]["swing_speed"], speed, "{name}");
        let chance = swing_chance(&prepared, name);
        assert!(
            (chance - speed * ppm / 60.0).abs() < 1e-9,
            "{name}: {chance} at {speed}"
        );
    }
}

#[test]
fn barman_shanker_doubles_rend_only_from_behind() {
    for (front, tank, tick) in [
        (false, false, 28.0),
        (true, false, 14.0),
        (false, true, 14.0),
    ] {
        let mut req = request("apl-rogue-combo-energy");
        let player = &mut req["raid"]["parties"][0]["players"][0];
        player["talentsString"] = json!("");
        player["equipment"]["items"][MAIN_HAND] = json!({"id": 12791});
        player["inFrontOfTarget"] = json!(front);
        if tank {
            req["raid"]["tanks"] = json!([{"type": "Player", "index": 0}]);
        }
        let prepared =
            prepare_json_with(req.to_string().as_bytes(), "rust", Rules::Forever).unwrap();
        let result = run(&prepared);
        let rend = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|action| action["id"]["spellId"] == 1300787)
            .expect("Barman Shanker's Rend");
        let ticks = &rend["targets"][0]["tickRange"];
        assert!(ticks["count"].as_f64().unwrap() > 0.0);
        for key in ["min", "max"] {
            assert_eq!(ticks[key], tick, "front={front}, tank={tank}");
        }
    }
}

#[test]
fn brain_hacker_hits_for_physical_damage_under_forever_rules() {
    let req = retribution_wearing(&[(MAIN_HAND, 1263)]);
    let fight = prepared(&req, Rules::Forever);
    let chance = swing_chance(&fight, "Brain Hacker");
    assert!((chance - 0.95 * 3.5 / 60.0).abs() < 1e-9);
    let hit = fight["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["trigger_aura"] == "Brain Hacker")
        .unwrap();
    assert_eq!(hit["landed_only"], true);
    assert_eq!(hit["average"], 250.0);
    assert!((hit["variance"].as_f64().unwrap() - 0.4).abs() < 1e-6);
    let result = run(&fight);
    let action = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"]["spellId"] == 17148)
        .expect("Brain Hacker hit");
    assert!(action["targets"][0]["damage"].as_f64().unwrap() > 0.0);
}

#[test]
fn gravestone_war_axe_rolls_creeping_mold_at_its_measured_rate() {
    let req = retribution_wearing(&[(MAIN_HAND, 13983)]);
    let fight = prepared(&req, Rules::Forever);
    let chance = swing_chance(&fight, "Gravestone War Axe");
    assert!((chance - 1.9 * 3.4 / 60.0).abs() < 1e-9);
    let result = run(&fight);
    let action = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"]["spellId"] == 18289)
        .expect("Creeping Mold");
    assert!(action["targets"][0]["tickRange"]["count"].as_f64().unwrap() > 0.0);
}

#[test]
fn scorpion_sting_rolls_its_measured_rate_and_deals_periodic_nature_damage() {
    let req = retribution_wearing(&[(MAIN_HAND, 1265)]);
    let fight = prepared(&req, Rules::Forever);
    let chance = swing_chance(&fight, "Scorpion Sting");
    assert!((chance - 0.95 * 2.4 / 60.0).abs() < 1e-9, "{chance}");
    let result = run(&fight);
    let poison = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == 18208)
        .expect("Scorpion Sting poison");
    assert_eq!(poison["spellSchool"], 8);
    assert!(poison["targets"][0]["tickRange"]["count"].as_f64().unwrap() > 0.0);
}

/// The reference keeps Stinging Viper's 3.2.
#[test]
fn the_reference_keeps_stinging_vipers_rate() {
    let prepared = prepared(
        &retribution_wearing(&[(MAIN_HAND, 6472)]),
        Rules::GoReference,
    );
    let speed = prepared["melee"]["main_hand"]["swing_speed"]
        .as_f64()
        .unwrap();
    let chance = swing_chance(&prepared, "Stinging Viper");
    assert!((chance - 3.2 * speed / 60.0).abs() < 1e-9, "{chance}");
}

// ---------------------------------------------------------------------------------------------
// Drakefang Butcher.
// ---------------------------------------------------------------------------------------------

fn butcher_against(mob_type: &str) -> Value {
    let mut request = retribution_wearing(&[(MAIN_HAND, 12463)]);
    for target in request["encounter"]["targets"].as_array_mut().unwrap() {
        target["mobType"] = json!(mob_type);
    }
    prepared(&request, Rules::Forever)
}

fn rend_multiplier(prepared: &Value) -> f64 {
    prepared["player"]["spells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|spell| spell["action_id"]["spell_id"] == 14118)
        .expect("Rend is registered")["damage_multiplier"]
        .as_f64()
        .unwrap()
}

/// "Deals 2 times as much damage to Dragonkin": the row's second effect (SpellEffect 1324263,
/// a dummy of 2) doubles the bleed's multiplier against a Dragonkin target.
#[test]
fn drakefang_rend_is_doubled_against_dragonkin() {
    let dragonkin = rend_multiplier(&butcher_against("MobTypeDragonkin"));
    let humanoid = rend_multiplier(&butcher_against("MobTypeHumanoid"));
    assert!(
        (dragonkin / humanoid - 2.0).abs() < 1e-12,
        "{dragonkin} vs {humanoid}"
    );
}

/// Against Dragonkin the bleed's ticks deal twice what they deal against a Humanoid. The raid's
/// debuffs are left off: a flat bonus damage taken on the target is added after the factor.
#[test]
fn drakefang_rend_ticks_twice_as_hard_against_dragonkin() {
    let tick = |mob_type: &str| {
        let mut request = retribution_wearing(&[(MAIN_HAND, 12463)]);
        request["raid"]["debuffs"] = json!({});
        for target in request["encounter"]["targets"].as_array_mut().unwrap() {
            target["mobType"] = json!(mob_type);
        }
        let result = run(&prepared(&request, Rules::Forever));
        let player = &result["raidMetrics"]["parties"][0]["players"][0];
        player["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|action| action["id"]["spellId"] == 14118)
            .flat_map(|action| action["targets"].as_array().unwrap())
            .filter_map(|target| target["tickRange"]["max"].as_f64())
            .fold(0.0, f64::max)
    };
    let dragonkin = tick("MobTypeDragonkin");
    let humanoid = tick("MobTypeHumanoid");
    assert!(humanoid > 0.0);
    assert!(
        (dragonkin / humanoid - 2.0).abs() < 0.02,
        "{dragonkin} vs {humanoid}"
    );
}
