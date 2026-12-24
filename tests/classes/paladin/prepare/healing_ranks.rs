use forever_engine::{prepare_json_with, Rules};
use serde_json::Value;

fn coefficient(prepared: &Value, id: i32) -> f64 {
    prepared["player"]["spells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|spell| spell["action_id"]["spell_id"] == id)
        .unwrap()["bonus_coefficient"]
        .as_f64()
        .unwrap()
}

#[test]
fn holy_light_and_flash_of_light_scale_only_the_healing_power_term() {
    let request = include_bytes!("../../../../fixtures/healers/holy-paladin.request.json");
    // The two rulesets interpret different talent trees. Isolate the spell rows.
    let mut bare: Value = serde_json::from_slice(request).unwrap();
    bare["raid"]["parties"][0]["players"][0]["talentsString"] = "".into();
    let bytes = serde_json::to_vec(&bare).unwrap();
    let current = prepare_json_with(&bytes, "rust", Rules::Forever).unwrap();
    let reference = prepare_json_with(&bytes, "rust", Rules::GoReference).unwrap();
    for (id, full, share) in [
        (635, 0.714, 0.10),
        (639, 0.714, 0.10),
        (647, 0.714, 0.10),
        (1026, 0.714, 0.10),
        (1042, 0.714, 0.35),
        (3472, 0.714, 0.75),
        (10328, 0.714, 1.00),
        (10329, 0.714, 1.00),
        (19750, 0.429, 0.10),
        (19939, 0.429, 0.15),
        (19940, 0.429, 0.55),
        (19941, 0.429, 0.95),
        (19942, 0.429, 1.00),
        (19943, 0.429, 1.00),
    ] {
        assert!(
            (coefficient(&current, id) - full * share).abs() < 1e-7,
            "{id}"
        );
        assert!((coefficient(&reference, id) - full).abs() < 1e-7, "{id}");
    }
    let heals = current["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| effect["kind"] == "paladin_heals")
        .unwrap();
    for (id, average) in [(635, 46.0), (19750, 51.0)] {
        let rank = heals["ranks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|rank| rank["spell_id"] == id)
            .unwrap();
        assert_eq!(rank["average"], average);
    }
}

#[test]
fn lower_paladin_ranks_follow_the_actual_caster_level() {
    let request = include_bytes!("../../../../fixtures/levels/holy-paladin-L30.request.json");
    let low = prepare_json_with(request, "rust", Rules::Forever).unwrap();
    // Learned at 14 and 20, both spells still have full scaling here.
    assert!((coefficient(&low, 647) - 0.714).abs() < 1e-7);
    assert!((coefficient(&low, 19750) - 0.429).abs() < 1e-7);
    assert!((coefficient(&low, 639) - 0.714 * 0.65).abs() < 1e-7);
}
