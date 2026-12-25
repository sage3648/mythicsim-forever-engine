//! Rumination (278218): "Misses with Rumination have a 50% chance to strike again." Client
//! SpellAuraOptions 247078 states the 50% and a 6 sec recovery; which outcomes wake it, the hand
//! and what the strike rolls come from wowsims/forever EV-0307 (11 raid reports, 578 strikes).
use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};

const RUMINATION: i64 = 278218;
const MAIN_HAND: i64 = 1306683;
const OFF_HAND: i64 = 1306684;
const PLAIN: i64 = 17075;

/// The fixture's Warrior swinging and pressing nothing, with these weapons.
fn swings(main_hand: i64, off_hand: i64) -> Value {
    let mut request: Value = serde_json::from_str(include_str!(
        "../fixtures/forever-gaps/dps-warrior-rumination.request.json"
    ))
    .unwrap();
    let warrior = &mut request["raid"]["parties"][0]["players"][0];
    warrior["equipment"]["items"][14] = json!({ "id": main_hand });
    warrior["equipment"]["items"][15] = json!({ "id": off_hand });
    warrior["rotation"] = json!({"type":"TypeAPL","priorityList":[{"action":{"wait":{"duration":{"const":{"val":"1s"}}}}}]});
    request["simOptions"] = json!({"randomSeed": "42", "iterations": 200});
    prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap()
}

fn player(value: &Value) -> Value {
    let input: PreparedV2 = serde_json::from_value(value.clone()).unwrap();
    check_prepared(&input).unwrap();
    simulate_prepared(&input).unwrap().result["raidMetrics"]["parties"][0]["players"][0].clone()
}

fn effect(value: &Value) -> Option<&Value> {
    value["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "miss_strikes_again")
}

/// The sum of a metric over an action's targets.
fn total(player: &Value, is: impl Fn(&Value) -> bool, field: &str) -> f64 {
    let mut sum = 0.0;
    for action in player["actions"].as_array().unwrap() {
        if is(&action["id"]) {
            for target in action["targets"].as_array().unwrap() {
                sum += target[field].as_f64().unwrap_or(0.0);
            }
        }
    }
    sum
}

fn strike(player: &Value, spell: i64, field: &str) -> f64 {
    total(player, |id| id["spellId"] == spell, field)
}

fn swing(player: &Value, hand: i64, field: &str) -> f64 {
    total(
        player,
        |id| id["otherId"] == "OtherActionAttack" && id["tag"] == hand,
        field,
    )
}

/// The strikes a swing timer's misses bring: half of those out of the six second recovery.
#[test]
fn only_misses_of_the_hand_that_holds_it_strike_again() {
    for (hand, own, other) in [(1, MAIN_HAND, OFF_HAND), (2, OFF_HAND, MAIN_HAND)] {
        let value = if hand == 1 {
            swings(RUMINATION, PLAIN)
        } else {
            swings(PLAIN, RUMINATION)
        };
        let bound = effect(&value).unwrap();
        assert_eq!(bound["proc_chance"], 0.5);
        assert_eq!(bound["strikes"].as_array().unwrap().len(), 1);
        let player = player(&value);
        let misses = swing(&player, hand, "misses");
        let strikes = strike(&player, own, "casts");
        assert_eq!(strike(&player, other, "casts"), 0.0);
        assert!(misses > 0.0 && strikes > 0.0);
        let share = strikes / misses;
        assert!((0.3..0.5).contains(&share), "hand {hand}: {share}");
    }
}

/// The recovery is on the trigger: two Ruminations share it, and no fight holds more strikes than
/// one each six seconds.
#[test]
fn two_ruminations_share_the_recovery() {
    let value = swings(RUMINATION, RUMINATION);
    assert_eq!(
        effect(&value).unwrap()["strikes"].as_array().unwrap().len(),
        2
    );
    let auras = value["player"]["auras"].as_array().unwrap();
    let trigger = auras.iter().find(|a| a["label"] == "Rumination").unwrap();
    assert_eq!(trigger["icd"]["duration_ns"], 6_000_000_000_i64);
    let both = player(&value);
    let strikes = strike(&both, MAIN_HAND, "casts") + strike(&both, OFF_HAND, "casts");
    let one = player(&swings(RUMINATION, PLAIN));
    let alone = strike(&one, MAIN_HAND, "casts");
    assert!(
        strikes > alone && strikes < 2.0 * alone,
        "{strikes} {alone}"
    );
}

/// The strike rolls the special table: it never glances, and misses far less than a dual wield
/// swing. The off hand's deals half of the main hand's.
#[test]
fn a_strike_is_the_hands_weapon_damage_on_the_special_table() {
    let player = player(&swings(RUMINATION, RUMINATION));
    let mut hit = Vec::new();
    for (hand, spell) in [(1, MAIN_HAND), (2, OFF_HAND)] {
        assert_eq!(strike(&player, spell, "glances"), 0.0);
        let miss = |misses: f64, casts: f64| misses / casts;
        assert!(
            miss(
                strike(&player, spell, "misses"),
                strike(&player, spell, "casts")
            ) < 0.6
                * miss(
                    swing(&player, hand, "misses"),
                    swing(&player, hand, "casts")
                )
        );
        hit.push(strike(&player, spell, "damage") / strike(&player, spell, "casts"));
    }
    let share = hit[1] / hit[0];
    assert!((0.42..0.7).contains(&share), "{share}");
}

/// A caster can wear the sword with Windfury Totem in the party. Without a
/// white swing there is no missed swing for the sword to repeat.
#[test]
fn casters_without_melee_autos_can_equip_rumination() {
    for fixture in [
        include_str!("../fixtures/forever-gaps/arcane-mage-key-to-the-kingdom.request.json"),
        include_str!("../fixtures/forever-gaps/affliction-warlock-soulrip-staff.request.json"),
    ] {
        let mut request: Value = serde_json::from_str(fixture).unwrap();
        let party = &mut request["raid"]["parties"][0];
        assert_eq!(party["buffs"]["windfuryTotem"], true);
        party["players"][0]["equipment"]["items"][14] = json!({ "id": RUMINATION });
        let value =
            prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap();
        assert!(effect(&value).is_none());
        assert!(player(&value)["dps"]["avg"].as_f64().unwrap() > 0.0);
    }
}

/// Crusader and the other weapon procs hear the strike, Windfury Totem the main hand's.
#[test]
fn weapon_procs_and_windfury_totem_hear_the_strike() {
    let value = swings(RUMINATION, RUMINATION);
    let spells = value["player"]["spells"].as_array().unwrap();
    let at = |id: i64| {
        spells
            .iter()
            .position(|s| s["action_id"]["spell_id"] == id)
            .unwrap()
    };
    let totem = value["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "windfury_totem");
    let hears = totem.expect("the raid has the totem")["trigger_spells"]
        .as_array()
        .unwrap();
    assert!(hears.contains(&json!(at(MAIN_HAND))));
    assert!(!hears.contains(&json!(at(OFF_HAND))));
}

#[test]
fn other_weapons_have_no_strike() {
    let value = swings(PLAIN, PLAIN);
    assert!(effect(&value).is_none());
}

/// A Paladin who swaps weapons in the fight strikes again only while Rumination is in the hand.
#[test]
fn an_item_swap_moves_the_strike_with_the_weapon() {
    let request = |worn: i64, swap: i64| {
        let mut request: Value = serde_json::from_str(include_str!(
            "../fixtures/forever-gaps/retribution-paladin-swap-sword-of-zeal.request.json"
        ))
        .unwrap();
        let paladin = &mut request["raid"]["parties"][0]["players"][0];
        paladin["equipment"]["items"][14] = json!({ "id": worn });
        paladin["itemSwap"]["items"][14] = json!({ "id": swap });
        request["simOptions"] = json!({"randomSeed": "42", "iterations": 200});
        request
    };
    let strikes = |request: &Value| {
        let value =
            prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap();
        let held = effect(&value).unwrap()["strikes"].as_array().unwrap().len();
        (held, strike(&player(&value), MAIN_HAND, "casts"))
    };
    let (held, swapped_on) = strikes(&request(PLAIN, RUMINATION));
    assert_eq!(held, 0);
    assert!(swapped_on > 0.0);
    // Without the swap action the weapon never reaches the hand.
    let mut never = request(PLAIN, RUMINATION);
    never["raid"]["parties"][0]["players"][0]["rotation"]["priorityList"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["action"].get("itemSwap").is_none());
    assert_eq!(strikes(&never), (0, 0.0));
    let (held, _) = strikes(&request(RUMINATION, PLAIN));
    assert_eq!(held, 1);
}
