//! One rank of a damage dot per caster on a target (docs/mechanics.md, 2 January 2027).
use forever_engine::{prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};

const PAIN_1: i32 = 589;
const PAIN_8: i32 = 10894;

/// A fixed 16 second fight in which the Priest casts each spell once, in this order, on the
/// target its position names.
fn fight(casts: &[(i32, usize)], targets: usize) -> Value {
    let mut request: Value = serde_json::from_str(include_str!(
        "../fixtures/mage/prepared-v2/apl-shadow-change-target.request.json"
    ))
    .unwrap();
    let target = request["encounter"]["targets"][0].clone();
    request["encounter"]["targets"] = json!(vec![target; targets]);
    request["encounter"]["duration"] = json!(16);
    request["encounter"]["durationVariation"] = json!(0);
    request["simOptions"] = json!({"iterations": 1, "randomSeed": "123"});
    let lines: Vec<Value> = casts
        .iter()
        .map(|&(id, target)| {
            let once = json!({"cmp": {"op": "OpEq",
                "lhs": {"spellCpm": {"spellId": {"spellId": id}}}, "rhs": {"const": {"val": "0"}}}});
            json!({"action": {"condition": once, "castSpell": {
                "spellId": {"spellId": id}, "target": {"type": "Target", "index": target}}}})
        })
        .collect();
    request["raid"]["parties"][0]["players"][0]["rotation"] =
        json!({"type": "TypeAPL", "priorityList": lines});
    let mut prepared =
        prepare_json_with(request.to_string().as_bytes(), "ranks", Rules::Forever).unwrap();
    // Every cast lands, so the order alone decides what ticks.
    for spell in prepared["player"]["spells"].as_array_mut().unwrap() {
        spell["bonus_hit_percent"] = json!(100.0);
    }
    prepared
}

/// Casts and ticks of a spell on each target.
fn counts(prepared: &Value, spell: i32) -> Vec<(u64, u64)> {
    let input = serde_json::from_value(prepared.clone()).unwrap();
    let result = simulate_prepared(&input).unwrap().result;
    let actions = result["raidMetrics"]["parties"][0]["players"][0]["actions"]
        .as_array()
        .unwrap()
        .clone();
    let action = actions.iter().find(|a| a["id"]["spellId"] == spell);
    let count = |target: &Value, key: &str| target[key].as_u64().unwrap_or(0);
    action.map_or_else(Vec::new, |action| {
        let targets = action["targets"].as_array().unwrap();
        targets
            .iter()
            .map(|t| (count(t, "casts"), count(t, "ticks") + count(t, "critTicks")))
            .collect()
    })
}

fn total(counts: &[(u64, u64)]) -> (u64, u64) {
    counts
        .iter()
        .fold((0, 0), |sum, c| (sum.0 + c.0, sum.1 + c.1))
}

#[test]
fn a_higher_rank_replaces_the_lower_one() {
    let prepared = fight(&[(PAIN_1, 0), (PAIN_8, 0)], 1);
    // Rank 8 lands a global cooldown after rank 1, before rank 1's first tick.
    assert_eq!(total(&counts(&prepared, PAIN_1)), (1, 0));
    assert_eq!(total(&counts(&prepared, PAIN_8)), (1, 4));
}

#[test]
fn a_lower_rank_is_refused_under_a_higher_one() {
    let prepared = fight(&[(PAIN_8, 0), (PAIN_1, 0)], 1);
    assert_eq!(total(&counts(&prepared, PAIN_8)), (1, 5));
    assert_eq!(total(&counts(&prepared, PAIN_1)), (0, 0));
}

#[test]
fn a_higher_rank_that_misses_leaves_the_lower_one() {
    let mut prepared = fight(&[(PAIN_1, 0), (PAIN_8, 0)], 1);
    for spell in prepared["player"]["spells"].as_array_mut().unwrap() {
        if spell["action_id"]["spell_id"] == PAIN_8 {
            spell["bonus_hit_percent"] = json!(-1000.0);
        }
    }
    let high = counts(&prepared, PAIN_8);
    assert_eq!(total(&high), (1, 0));
    assert_eq!(total(&counts(&prepared, PAIN_1)), (1, 5));
}

#[test]
fn each_target_keeps_its_own_rank() {
    let prepared = fight(&[(PAIN_8, 0), (PAIN_1, 1)], 2);
    assert_eq!(total(&counts(&prepared, PAIN_8)), (1, 5));
    assert_eq!(total(&counts(&prepared, PAIN_1)), (1, 4));
}
