//! Ignite pays less on a target above level 60 (docs/mechanics.md, 2 January 2027).
use forever_engine::{prepare_json_with, Rules};
use serde_json::{json, Value};

/// The prepared Ignite share of the Fire Mage board request against a target of this level.
fn share(level: i32, rules: Rules) -> f64 {
    let mut request: Value = serde_json::from_str(include_str!(
        "../fixtures/mage/prepared-v2/board-fire-mage-20261221.request.json"
    ))
    .unwrap();
    for target in request["encounter"]["targets"].as_array_mut().unwrap() {
        target["level"] = json!(level);
    }
    let prepared = prepare_json_with(request.to_string().as_bytes(), "ignite", rules)
        .unwrap_or_else(|err| panic!("{err}"));
    let effects = prepared["effects"].as_array().unwrap();
    let ignite = effects.iter().find(|e| e["kind"] == "ignite").unwrap();
    ignite["share"].as_f64().unwrap()
}

#[test]
fn ignite_loses_the_health_the_targets_level_adds() {
    let whole = share(60, Rules::Forever);
    assert!((whole - 0.4).abs() < 1e-12, "{whole}");
    for (level, health) in [(61, 4496.0), (62, 4629.0), (63, 4763.0)] {
        let kept = share(level, Rules::Forever) / whole;
        assert!((kept - 4365.0 / health).abs() < 1e-12, "{level}: {kept}");
    }
}

/// Logged first ticks: a 1,000 damage crit on a raid boss burns for 183 twice, not 200.
#[test]
fn a_thousand_damage_crit_burns_for_183_a_tick_on_a_boss() {
    assert_eq!((1000.0 * share(63, Rules::Forever) / 2.0).round(), 183.0);
}
