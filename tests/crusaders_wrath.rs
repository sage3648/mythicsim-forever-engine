//! Both Paladin dungeon sets grant the same buff. Exercise the Ret rotation with each set
//! on its own and with the piece that completes the bonus removed.
use forever_engine::{check_prepared, prepare_json_with, simulate_prepared, Rules};
use serde_json::{json, Value};

fn prepare(lightforge: bool, complete: bool, rules: Rules) -> Value {
    let mut req: Value = serde_json::from_str(include_str!(
        "../fixtures/proc-triggers/retribution-paladin.request.json"
    ))
    .unwrap();
    if rules == Rules::GoReference {
        // The reference predates both the talent changes and the weapon swap effect.
        let player = &mut req["raid"]["parties"][0]["players"][0];
        player["talentsString"] = json!("");
        player["enableItemSwap"] = json!(false);
        player.as_object_mut().unwrap().remove("itemSwap");
    }
    let items = &mut req["raid"]["parties"][0]["players"][0]["equipment"]["items"];
    // Four reissued Soulforge pieces in the fixture. Use the same slots for Lightforge.
    if lightforge {
        for (slot, id) in [(2, 16729), (5, 16722), (6, 16724), (7, 16723)] {
            items[slot] = json!({"id":id});
        }
        items[0] = json!({"id": if complete {16727} else {22411}});
    } else if !complete {
        items[7] = json!({"id":13142});
    }
    prepare_json_with(req.to_string().as_bytes(), "rust", rules).unwrap()
}

fn wrath(v: &Value) -> Option<&Value> {
    v["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "stat_proc" && e["aura"] == "Crusader's Wrath")
}

fn uptime(v: Value) -> f64 {
    let prepared = serde_json::from_value(v).unwrap();
    check_prepared(&prepared).unwrap();
    let result = simulate_prepared(&prepared).unwrap().result;
    let auras = &result["raidMetrics"]["parties"][0]["players"][0]["auras"];
    auras
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == 27499)
        .unwrap()["uptimeSecondsAvg"]
        .as_f64()
        .unwrap_or_default()
}

#[test]
fn both_sets_roll_on_landed_swings_and_completed_mana_casts() {
    for (lightforge, label) in [(true, "Lightforge Armor 5P"), (false, "Soulforge Armor 4P")] {
        assert!(wrath(&prepare(lightforge, false, Rules::Forever)).is_none());
        let mut v = prepare(lightforge, true, Rules::Forever);
        let effect = wrath(&v).unwrap();
        assert_eq!(effect["trigger_aura"], label);
        let action = |entry: &Value| {
            &v["player"]["spells"][entry["spell"].as_u64().unwrap() as usize]["action_id"]
        };
        let swings = effect["chances"].as_array().unwrap();
        assert!(!swings.is_empty());
        for swing in swings {
            assert_eq!(action(swing)["other_id"], "OtherActionAttack");
            // Manual Crowd Pummeler has a 2.0 second base swing.
            assert!((swing["chance"].as_f64().unwrap() - 0.03).abs() < 1e-9);
        }
        let casts = effect["cast_chances"].as_array().unwrap();
        for (id, expected) in [(20271, 0.0225), (20922, 0.0225), (25292, 0.0375)] {
            let entry = casts.iter().find(|e| action(e)["spell_id"] == id).unwrap();
            assert!((entry["chance"].as_f64().unwrap() - expected).abs() < 1e-9);
        }
        for id in [10333, 679, 24275, 24274, 24239] {
            assert!(!casts.iter().any(|e| action(e)["spell_id"] == id));
        }
        let both = uptime(v.clone());
        let trigger = v["effects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["trigger_aura"] == label && e["kind"] == "stat_proc")
            .unwrap();
        trigger.as_object_mut().unwrap().remove("cast_chances");
        let swings_only = uptime(v);
        assert!(
            swings_only > 0.0 && both > swings_only + 1.0,
            "{label}: {both} vs {swings_only}"
        );
    }
}

#[test]
fn lightforge_keeps_the_go_reference_swing_rate() {
    let v = prepare(true, true, Rules::GoReference);
    let proc = wrath(&v).unwrap();
    assert!(proc.get("cast_chances").is_none());
    assert!((proc["chances"][0]["chance"].as_f64().unwrap() - 0.10).abs() < 1e-9);
}
