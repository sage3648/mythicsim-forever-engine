//! Items whose harmful spell proc is a rate on the cast time of the spell that landed
//! (see docs/mechanics.md): Soulrip Staff, Prism of Duality and Violet Meditation. Farraki
//! Kris is in `tests/forever_client_items_20261113c.rs`.

use forever_engine::{prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

/// An Affliction Warlock with Soulrip Staff, whose first trinket is swapped for the Prism below.
const WARLOCK: &str = "fixtures/forever-gaps/affliction-warlock-soulrip-staff.request.json";
const SOULRIP: i64 = 1_307_288;
const PRISM: [i64; 2] = [1_308_131, 1_308_132];
const PRISM_OF_DUALITY: i64 = 278_304;
const TRINKET: usize = 12;
const ITERATIONS: f64 = 300.0;

fn request(prism: bool) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(WARLOCK);
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(ITERATIONS);
    if prism {
        request["raid"]["parties"][0]["players"][0]["equipment"]["items"][TRINKET] =
            json!({ "id": PRISM_OF_DUALITY });
    }
    request
}

fn prepared(request: &Value) -> Value {
    prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap()
}

fn rates(prepared: &Value) -> Vec<(String, f64)> {
    prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|effect| {
            Some((
                effect["trigger_aura"].as_str()?.to_string(),
                effect["cast_time_ppm"].as_f64()?,
            ))
        })
        .collect()
}

/// The spell's casts a minute, over every target and iteration.
fn per_minute(prepared: &Value, spell: i64) -> f64 {
    let minutes = prepared["encounter"]["duration_ns"].as_f64().unwrap() / 60e9;
    let input = serde_json::from_value(prepared.clone()).unwrap();
    let result = simulate_prepared(&input).unwrap().result;
    let count: f64 = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|action| action["id"]["spellId"] == spell)
        .flat_map(|action| action["targets"].as_array().unwrap())
        .map(|target| {
            ["hits", "crits", "misses"]
                .iter()
                .map(|key| target[key].as_f64().unwrap_or(0.0))
                .sum::<f64>()
        })
        .sum();
    count / ITERATIONS / minutes
}

#[test]
fn soulrip_staff_procs_two_times_a_minute_of_cast_time() {
    let prepared = prepared(&request(false));
    assert_eq!(
        rates(&prepared),
        [("Soulrip Staff".to_string(), 2.0)],
        "the staff's rate"
    );
    // Two a minute of the cast time that lands, and an Affliction Warlock channels for much of the
    // fight. On every harmful spell it was several times this.
    let rate = per_minute(&prepared, SOULRIP);
    assert!((0.5..2.0).contains(&rate), "{rate}");
}

#[test]
fn prism_of_duality_casts_each_of_its_hits_half_of_the_time() {
    let prepared = prepared(&request(true));
    let rates = rates(&prepared);
    for name in ["Prism of Duality - Nature", "Prism of Duality - Arcane"] {
        assert!(rates.contains(&(name.to_string(), 1.325)), "{rates:?}");
    }
    let [nature, arcane] = PRISM.map(|spell| per_minute(&prepared, spell));
    assert!((0.3..1.3).contains(&nature), "{nature}");
    assert!((nature / arcane - 1.0).abs() < 0.2, "{nature} {arcane}");
}

const VIOLET_MEDITATION: i64 = 1324315;

fn violet(pieces: usize, city: bool, rules: Rules) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/mage/prepared-v2/board-fire-mage-20261221.request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(100);
    request["simOptions"]["randomSeed"] = json!("42");
    request["encounter"]["duration"] = json!(120);
    request["encounter"]["durationVariation"] = json!(0);
    // The current Fire tree has ranks that the frozen reference does not know.
    request["raid"]["parties"][0]["players"][0]["talentsString"] = json!("");
    if city {
        request["encounter"]["areaTypes"] = json!(["AreaTypeStrongholdsCities"]);
    }
    let gear = &mut request["raid"]["parties"][0]["players"][0]["equipment"]["items"];
    for (slot, id) in [
        (2, 273051),
        (6, 286989),
        (8, 286988),
        (9, 286987),
        (4, 273044),
    ]
    .into_iter()
    .take(pieces)
    {
        gear[slot] = json!({"id": id});
    }
    prepare_json_with(request.to_string().as_bytes(), "rust", rules).unwrap()
}

#[test]
fn violet_meditation_begins_at_four_pieces_and_gives_one_timed_buff() {
    let has_buff = |p: &Value| {
        p["player"]["auras"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["action_id"]["spell_id"] == VIOLET_MEDITATION)
    };
    assert!(!has_buff(&violet(3, false, Rules::Forever)));
    assert!(!has_buff(&violet(4, true, Rules::GoReference)));
    for count in [4, 5] {
        let p = violet(count, false, Rules::Forever);
        let buffs: Vec<_> = p["player"]["auras"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["action_id"]["spell_id"] == VIOLET_MEDITATION)
            .collect();
        assert_eq!(buffs.len(), 1);
        assert_eq!(buffs[0]["duration_ns"], 15_000_000_000_i64);
        assert_eq!(buffs[0]["active"], false);
    }
}

#[test]
fn violet_meditation_doubles_regeneration_in_cities_not_proc_rate() {
    let run = |city| {
        let p = violet(4, city, Rules::Forever);
        let effect = p["effects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["aura"] == "Violet Meditation")
            .unwrap();
        assert_eq!(effect["casting_regen"], if city { 0.30 } else { 0.15 });
        assert_eq!(effect["cast_time_ppm"], 1.0);
        assert_eq!(effect["landed_only"], true);
        assert_eq!(effect["callbacks"], json!(["on_spell_hit_dealt"]));
        let input = serde_json::from_value(p).unwrap();
        let result = simulate_prepared(&input).unwrap().result;
        let player = &result["raidMetrics"]["parties"][0]["players"][0];
        let row = |name: &str| {
            player[name]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["id"]["spellId"] == VIOLET_MEDITATION)
                .unwrap()
        };
        let per_fight = row("auras")["procsAvg"].as_f64().unwrap();
        assert!((1.0..3.5).contains(&per_fight), "{per_fight}");
        let mana = row("resources");
        assert!(mana["actualGain"].as_f64().unwrap() > 0.0);
        mana["gain"].as_f64().unwrap() / mana["events"].as_f64().unwrap()
    };
    let ratio = run(true) / run(false);
    assert!((1.95..2.05).contains(&ratio), "{ratio}");
}
