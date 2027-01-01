//! Forever set 163 grants Undead Slayer 30 at three pieces.
use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, Rules,
};
use serde_json::{json, Value};

fn prepare(pieces: usize, mob: &str) -> Value {
    let mut request: Value = serde_json::from_str(include_str!(
        "../fixtures/mage/prepared-v2/board-warrior-20261126.request.json"
    ))
    .unwrap();
    let gear = &mut request["raid"]["parties"][0]["players"][0]["equipment"]["items"];
    for (i, slot) in [4usize, 7, 8, 6, 9, 5].into_iter().take(pieces).enumerate() {
        gear[slot] = json!({"id": 10328 + i});
    }
    for target in request["encounter"]["targets"].as_array_mut().unwrap() {
        target["mobType"] = json!(mob);
    }
    let prepared = prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|err| panic!("{err}"));
    let input: PreparedV2 = serde_json::from_value(prepared.clone()).unwrap();
    check_prepared(&input).unwrap_or_else(|err| panic!("{err:?}"));
    prepared
}

#[test]
fn scarlet_attack_power_requires_three_pieces_and_undead() {
    for pieces in [2, 3, 6] {
        for mob in ["MobTypeUndead", "MobTypeHumanoid"] {
            let prepared = prepare(pieces, mob);
            let effects: Vec<_> = prepared["effects"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| {
                    v["kind"] == "mob_type_bonus" && v["aura"] == "Chain of the Scarlet Crusade 3P"
                })
                .collect();
            let active = pieces >= 3 && mob == "MobTypeUndead";
            assert_eq!(effects.len(), usize::from(active), "{pieces} on {mob}");
            if active {
                assert_eq!(effects[0]["attack_power"], 30.0);
                assert_eq!(effects[0]["ranged_attack_power"], 30.0);
                assert_eq!(effects[0]["melee_attack_power"], 0.0);
                assert_eq!(effects[0]["spell_damage"], 0.0);
            }
        }
    }
}
