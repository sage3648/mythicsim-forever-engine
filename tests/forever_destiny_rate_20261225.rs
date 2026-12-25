//! Destiny (647) rolls its Strength (17152) on landed hits at the rate combat logs show: once a
//! minute of the sword's 3.6 second speed, 6% a hit, haste or not. The reference leaves this chance
//! on hit, which the client states no rate for, unregistered.

use forever_engine::{prepare_json_with, Rules};
use serde_json::{json, Value};

#[test]
fn destiny_rolls_once_a_minute_of_its_own_speed() {
    let fixture = include_str!(
        "../fixtures/forever-gaps/dps-warrior-mark-of-the-champion-undead.request.json"
    );
    let mut request: Value = serde_json::from_str(fixture).unwrap();
    let player = &mut request["raid"]["parties"][0]["players"][0];
    // The fixture predates Forever's current Warrior tree.
    player["talentsString"] = json!("30303213102-050530035120100231-2");
    let items = player["equipment"]["items"].as_array_mut().unwrap();
    let weapon = items
        .iter_mut()
        .find(|item| item["id"] == 235480)
        .expect("the fixture's two-hander");
    weapon["id"] = json!(647);
    let prepared =
        prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap();
    let effect = prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| effect["aura"] == "Destiny Proc" && effect["kind"] == "stat_proc")
        .unwrap();
    let rolls = effect["chances"].as_array().unwrap();
    assert!(!rolls.is_empty());
    for roll in rolls {
        let chance = roll["chance"].as_f64().unwrap();
        assert!((chance - 3.6 / 60.0).abs() < 1e-9, "{chance}");
    }
}
