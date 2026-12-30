//! Forever's rules: a spell the client flags Cooldown On Event starts its cooldown when its buff
//! ends, not at the cast: Cold Blood, Divine Favor, Amplify Curse and both Nature's Swiftness
//! (docs/mechanics.md, 30 December 2026). The Go reference starts it at the cast.

use forever_engine::{check_prepared, prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};
use std::{fs, path::Path};

const DIVINE_FAVOR: i64 = 20216;
const FLASH_OF_LIGHT: i64 = 19943;

fn fixture(path: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn prepared(request: &Value, rules: Rules) -> Value {
    prepare_json_with(request.to_string().as_bytes(), "rust", rules)
        .unwrap_or_else(|err| panic!("{err:?}"))
}

fn log(prepared: &Value) -> String {
    let prepared = serde_json::from_value(prepared.clone()).unwrap();
    check_prepared(&prepared).unwrap();
    let result = simulate_prepared(&prepared).unwrap().result;
    result["logs"].as_str().unwrap().to_owned()
}

fn cooldowns(prepared: &Value) -> Vec<&Value> {
    prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|effect| effect["kind"] == "cooldown_on_expire")
        .collect()
}

/// A rotation that presses Divine Favor on cooldown and holds the heal that spends it until
/// `hold` seconds into the fight.
fn holding(hold: &str) -> Value {
    let mut request = fixture("fixtures/healers/holy-paladin.request.json");
    let player = &mut request["raid"]["parties"][0]["players"][0];
    player["rotation"] = json!({"type": "TypeAPL", "priorityList": [
        {"action": {"castSpell": {"spellId": {"spellId": DIVINE_FAVOR}}}},
        {"action": {
            "condition": {"cmp": {"op": "OpGe",
                "lhs": {"currentTime": {}}, "rhs": {"const": {"val": hold}}}},
            "castSpell": {"spellId": {"spellId": FLASH_OF_LIGHT}, "target": {"type": "Self"}}
        }}
    ]});
    request["encounter"]["duration"] = json!(300);
    request["encounter"]["durationVariation"] = json!(0);
    request["simOptions"] =
        json!({"iterations": 1, "randomSeed": "42", "debugFirstIteration": true});
    request
}

/// The times, in seconds, of the log lines that hold `needle`.
fn times(log: &str, needle: &str) -> Vec<f64> {
    log.lines()
        .filter(|line| line.contains(needle))
        .map(|line| {
            let time = line.trim_start_matches('[').split(']').next().unwrap();
            time.trim().parse().unwrap()
        })
        .collect()
}

#[test]
fn divine_favor_waits_its_cooldown_from_the_end_of_its_buff() {
    let request = holding("30s");
    let forever = prepared(&request, Rules::Forever);
    let effects = cooldowns(&forever);
    assert_eq!(effects.len(), 1, "{effects:?}");
    assert_eq!(effects[0]["spell_id"], DIVINE_FAVOR);

    let log = log(&forever);
    let casts = times(&log, &format!("Completed cast {{SpellID: {DIVINE_FAVOR}}}"));
    let ends = times(&log, &format!("Aura faded: {{SpellID: {DIVINE_FAVOR}}}"));
    assert!(casts.len() >= 2, "casts {casts:?}");
    assert!(ends[0] >= 30.0, "the held buff ended at {ends:?}");
    assert!(
        casts[1] >= ends[0] + 120.0,
        "recast at {} after the buff ended at {}",
        casts[1],
        ends[0]
    );
}

#[test]
fn the_reference_keeps_the_cooldown_from_the_cast() {
    let request = fixture("fixtures/mage/prepared-v2/shockadin-lights-vigil.request.json");
    let reference = prepared(&request, Rules::GoReference);
    assert!(cooldowns(&reference).is_empty());
}

/// Each of the five reaches the runtime where its talent is taken. Inner Focus, Presence of Mind
/// and Combustion restart their cooldowns in class code, so they are not exported twice.
#[test]
fn the_flagged_spells_are_exported() {
    // The fixtures hold the reference's talents, so each takes a live board's.
    for (path, talents, spell) in [
        (
            "fixtures/mage/prepared-v2/assassination-rogue-moves.request.json",
            "00530311251051031-30230302020113",
            14177,
        ),
        (
            "fixtures/mage/prepared-v2/affliction-warlock-broad.request.json",
            "25500020135201351-0050203001-05",
            18288,
        ),
    ] {
        let mut request = fixture(path);
        request["raid"]["parties"][0]["players"][0]["talentsString"] = json!(talents);
        let forever = prepared(&request, Rules::Forever);
        let effects = cooldowns(&forever);
        assert_eq!(effects.len(), 1, "{path}: {effects:?}");
        assert_eq!(effects[0]["spell_id"], spell, "{path}");
    }
}
