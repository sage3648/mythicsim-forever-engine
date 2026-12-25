//! Gold Ring (272001), a ring that refused two Hunters' sims on 24 December 2026 ("no item with
//! id 272001"), under Forever's rules.
//!
//! The client's Item row (wago.tools `product=wowf`, 1.60.1.71619) is of the miscellaneous class
//! (15) with the finger slot, and its ItemSparse row has item level 60 and no stats. The live
//! tooltip (Wowhead's Forever tooltip, 25 December 2026): Item Level 60, Binds when picked up,
//! Finger, "Oooh! Sparkly." So the row in `data/forever-client-items.jsonl` is a ring with no
//! stats and no effect, and wearing it is wearing nothing on that finger.

use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared,
    PrepareError, Rules,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

const GOLD_RING: i64 = 272001;
/// Finger 1's place in a request's item list.
const FINGER_1: usize = 10;

fn hunter(ring: Value) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/mage/prepared-v2/production-marksmanship-hunter.request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    request["simOptions"]["iterations"] = json!(50);
    let items = request["raid"]["parties"][0]["players"][0]["equipment"]["items"]
        .as_array_mut()
        .unwrap();
    items[FINGER_1] = ring;
    request
}

fn prepare(request: &Value, rules: Rules) -> Result<Value, PrepareError> {
    prepare_json_with(request.to_string().as_bytes(), "rust", rules)
}

/// The request under Forever's rules, prepared, through the gate and run: the prepared input
/// without the hash of the request it came from, and the result.
fn run(request: &Value) -> (Value, Value) {
    let mut value = prepare(request, Rules::Forever).unwrap_or_else(|err| panic!("{err}"));
    let prepared: PreparedV2 = serde_json::from_value(value.clone()).unwrap();
    check_prepared(&prepared).unwrap_or_else(|err| panic!("{err:?}"));
    let result = simulate_prepared(&prepared).unwrap().result;
    value.as_object_mut().unwrap().remove("request_sha256");
    (value, result)
}

/// The ring runs, and the fight is the fight of the same Hunter with that finger empty, roll for
/// roll.
#[test]
fn wearing_the_gold_ring_is_wearing_nothing_on_that_finger() {
    let (with, with_result) = run(&hunter(json!({ "id": GOLD_RING })));
    let (without, without_result) = run(&hunter(json!({})));
    let dps = &with_result["raidMetrics"]["parties"][0]["players"][0]["dps"]["avg"];
    assert!(dps.as_f64().unwrap() > 0.0);
    assert_eq!(with, without);
    assert_eq!(with_result, without_result);
}

/// The reference's rules have no row for the ring and refuse it as unknown.
#[test]
fn the_reference_rules_still_refuse_the_gold_ring() {
    match prepare(&hunter(json!({ "id": GOLD_RING })), Rules::GoReference) {
        Err(PrepareError::Refused(refusal)) => {
            let reason = refusal.to_string();
            assert!(reason.contains("no item with id 272001"), "{reason}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}
