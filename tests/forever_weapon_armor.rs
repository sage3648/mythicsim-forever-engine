//! Forever weapons and rings with a single +Armor line.
use forever_engine::{prepare_json_with, Rules};
use serde_json::{json, Value};

fn stats(item: i32) -> Value {
    let mut request: Value = serde_json::from_str(include_str!(
        "../fixtures/mage/prepared-v2/warrior-slayers-crest.request.json"
    ))
    .unwrap();
    let player = &mut request["raid"]["parties"][0]["players"][0];
    player["buffs"] = json!({});
    player["talentsString"] = json!("");
    let mut gear = Vec::new();
    if !matches!(
        item,
        943 | 11_786 | 11_805 | 11_921 | 17_943 | 18_376 | 18_531
    ) {
        gear.push(json!({"id": 36}));
    }
    if item != 0 {
        gear.push(json!({"id": item}));
    }
    player["equipment"] = json!({"items": gear});
    let prepared = prepare_json_with(
        &serde_json::to_vec(&request).unwrap(),
        "rust",
        Rules::Forever,
    )
    .unwrap();
    prepared["player"]["stats"].clone()
}

#[test]
fn bonus_armor_replaces_the_old_armor_value() {
    let base = stats(0);
    for (item, amount) in [
        (943, 260.0),
        (11_669, 60.0),
        (11_786, 120.0),
        (11_805, 120.0),
        (11_921, 30.0),
        (12_544, 150.0),
        (12_939, 100.0),
        (17_943, 40.0),
        (18_376, 50.0),
        (18_531, 240.0),
    ] {
        let worn = stats(item);
        for key in ["Armor", "BonusArmor"] {
            let gain = worn[key].as_f64().unwrap() - base[key].as_f64().unwrap_or_default();
            assert!((gain - amount).abs() < 1e-9, "{item} {key} gained {gain}");
        }
    }
}
