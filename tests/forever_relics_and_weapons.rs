//! Forever gear with trigger and target conditions measured in combat logs.
//! Use player requests so a missing relic, a wrong rank or the direct Flame Shock
//! in place of its periodic spell also fails the test.
use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const CAT: &str = "forever-gaps/feral-druid-seed-of-renewal";
const MOONKIN: &str = "mage/prepared-v2/production-balance-druid";
const SHAMAN: &str = "class-tuning-20261204/enhancement-shaman";
const PRISM: &str = "forever-gaps/enhancement-shaman-prism-of-duality";
const SWORD: &str = "forever-gaps/subtlety-rogue-yjnraathma";
const DAGGER: &str = "forever-gaps/subtlety-rogue-secare-alas";

fn request(fixture: &str) -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fixtures/{fixture}.request.json"));
    let mut r: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let p = r["raid"]["parties"][0]["players"][0]
        .as_object_mut()
        .unwrap();
    p.remove("itemSwap");
    p.insert("enableItemSwap".into(), json!(false));
    r["simOptions"]["iterations"] = json!(1);
    r["simOptions"]["debug"] = json!(true);
    r["simOptions"]["randomSeed"] = json!("42");
    r["encounter"]["duration"] = json!(45);
    r["encounter"]["durationVariation"] = json!(0);
    r
}

fn prepare(r: &Value) -> Value {
    let v = prepare_json_with(r.to_string().as_bytes(), "rust", Rules::Forever)
        .unwrap_or_else(|e| panic!("{e}"));
    check_prepared(&serde_json::from_value::<PreparedV2>(v.clone()).unwrap()).unwrap();
    v
}

fn logs(v: &Value) -> String {
    let p: PreparedV2 = serde_json::from_value(v.clone()).unwrap();
    simulate_prepared(&p).unwrap().result["logs"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn relic(fixture: &str, id: i32, kind: &str, seed: &str) -> String {
    let mut r = request(fixture);
    r["simOptions"]["randomSeed"] = json!(seed);
    r["encounter"]["targets"][0]["mobType"] = json!(kind);
    assert!(!prepare(&r)["effects"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["kind"] == "extend_dot_on_hit"));
    let items = r["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    *items.last_mut().unwrap() = json!({"id":id});
    let prepared = prepare(&r);
    let e = prepared["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "extend_dot_on_hit")
        .unwrap();
    assert_eq!(e["critical"], id == 278460);
    if id == 278460 {
        assert_eq!(e["triggers"].as_array().unwrap().len(), 8);
    }
    logs(&prepared)
}

fn ticks(log: &str, spell: &str, until: f64) -> Vec<f64> {
    let marker = format!("{{SpellID: {spell}}} tick ");
    log.lines()
        .filter(|l| l.contains(&marker))
        .map(|l| l[1..l.find(']').unwrap()].parse::<f64>().unwrap())
        .take_while(|t| *t <= until)
        .collect()
}

#[test]
fn repeated_shreds_keep_rakes_grid_and_pay_the_last_tick_once() {
    let normal = relic(CAT, 278969, "MobTypeHumanoid", "42");
    let demon = relic(CAT, 278969, "MobTypeDemon", "42");
    assert_eq!(ticks(&normal, "9904", 20.), [5., 8., 11., 14., 17.]);
    assert!(normal.contains("[17.00] [Target 1] Aura faded: {SpellID: 9904}"));
    assert_eq!(ticks(&demon, "9904", 20.), [5., 8., 11., 14., 17., 20.]);
}

#[test]
fn only_wrath_crits_extend_insect_swarm() {
    for (kind, end) in [("MobTypeHumanoid", 15.), ("MobTypeBeast", 17.)] {
        let log = relic(MOONKIN, 278460, kind, "1");
        assert!(log.contains("{SpellID: 9912} Crit for"));
        let times = ticks(&log, "24977", end);
        assert_eq!(times.last(), Some(&end));
        assert_eq!(times.len(), (end as usize).div_ceil(2));
    }
    assert_eq!(
        ticks(&relic(MOONKIN, 278460, "MobTypeBeast", "42"), "24977", 17.),
        [2., 4., 6., 8., 10., 12., 14.]
    );
}

#[test]
fn early_nova_caps_a_talented_flame_shock_and_keeps_a_full_final_tick() {
    let normal = relic(SHAMAN, 278963, "MobTypeHumanoid", "42");
    let beast = relic(SHAMAN, 278963, "MobTypeBeast", "42");
    assert_eq!(
        ticks(&normal, "10448, Tag: 1", 18.),
        [4.5, 7.5, 10.5, 13.5, 15.93]
    );
    // 140.921 since a Shaman's base attributes are the game's own (2 January 2027), 141.035 before.
    assert!(normal.lines().any(|line| line.starts_with("[15.93]")
        && line.contains("{SpellID: 10448, Tag: 1} tick Hit for 140.921")));
    assert_eq!(
        ticks(&beast, "10448, Tag: 1", 18.),
        [4.5, 7.5, 10.5, 13.5, 16.5, 17.93]
    );
}

#[test]
fn nova_on_another_enemy_does_not_extend_the_first_targets_flame_shock() {
    let mut r = request(SHAMAN);
    let targets = r["encounter"]["targets"].as_array_mut().unwrap();
    targets.push(targets[0].clone());
    let items = r["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    *items.last_mut().unwrap() = json!({"id":278963});
    let log = logs(&prepare(&r));
    assert!(log.contains("[Target 2] {SpellID: 408345}"));
    assert!(!log.contains("[Target 2] {SpellID: 10448, Tag: 1} tick"));
    // The hit at 15.83 moves a pending 15.93 final tick. Normal cadence resumes
    // until 16.93. Neither the old final tick nor a second extension survives.
    assert_eq!(
        ticks(&log, "10448, Tag: 1", 19.),
        [4.5, 7.5, 10.5, 13.5, 16.5, 16.93]
    );
}

fn multiplier(fixture: &str, npc: i32, mob: &str, families: &[&str], spell: i32) -> f64 {
    let mut r = request(fixture);
    let t = &mut r["encounter"]["targets"][0];
    t["id"] = json!(npc);
    t["mobType"] = json!(mob);
    t["creatureFamilies"] = json!(families);
    prepare(&r)["player"]["spells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["action_id"]["spell_id"] == spell)
        .unwrap()["damage_multiplier"]
        .as_f64()
        .unwrap()
}

#[test]
fn skyshatter_triples_only_once_and_excludes_mixed_phases() {
    for (npc, mob, families, expected) in [
        (0, "MobTypeBeast", vec![], 1.),
        (250079, "MobTypeDemon", vec![], 1.),
        (250071, "MobTypeBeast", vec![], 3.),
        (259906, "MobTypeDemon", vec![], 3.),
        (0, "MobTypeBeast", vec!["CreatureFamilyWinged"], 3.),
        (0, "MobTypeDragonkin", vec!["CreatureFamilyWinged"], 3.),
    ] {
        assert_eq!(multiplier(DAGGER, npc, mob, &families, 1307696), expected);
    }
}

#[test]
fn prism_triples_both_schools_on_elf_targets_only() {
    for id in [1308131, 1308132] {
        let hit = |npc, families: &[&str]| multiplier(PRISM, npc, "MobTypeHumanoid", families, id);
        let base = hit(0, &[]);
        assert!(base > 0.);
        assert_eq!(hit(250074, &[]), 3. * base);
        assert_eq!(hit(260451, &["CreatureFamilyElf"]), 3. * base);
        assert_eq!(hit(0, &["CreatureFamilyElf"]), 3. * base);
        assert_eq!(hit(250084, &[]), base);
    }
}

#[test]
fn measured_rates_use_the_equipped_weapons_base_speed() {
    for (fixture, id, ppm) in [(SWORD, 1306933, 2.0), (DAGGER, 1307696, 2.9)] {
        let v = prepare(&request(fixture));
        let pos = v["player"]["spells"]
            .as_array()
            .unwrap()
            .iter()
            .position(|s| s["action_id"]["spell_id"] == id)
            .unwrap();
        let e = v["effects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "spell_data_damage_proc" && e["spell"] == pos)
            .unwrap();
        let rolls = e["chances"].as_array().unwrap();
        let speed = v["melee"]["main_hand"]["swing_speed"].as_f64().unwrap();
        assert!(!rolls.is_empty());
        for roll in rolls {
            assert!((roll["chance"].as_f64().unwrap() - speed * ppm / 60.).abs() < 1e-10);
        }
    }
}
