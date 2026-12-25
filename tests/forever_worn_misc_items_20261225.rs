//! Forever client 1.60.1.71619 lists these as miscellaneous or quest items. Their
//! Forever tooltips give a neck or off-hand slot without combat stats or effects.

use forever_engine::{
    check_prepared, contracts::prepared_v2::PreparedV2, prepare_json_with, simulate_prepared,
    PrepareError, Rules,
};
use serde_json::{json, Value};

fn run(request: &Value) -> (Value, Value) {
    let mut value =
        prepare_json_with(request.to_string().as_bytes(), "rust", Rules::Forever).unwrap();
    let prepared: PreparedV2 = serde_json::from_value(value.clone()).unwrap();
    check_prepared(&prepared).unwrap();
    let result = simulate_prepared(&prepared).unwrap().result;
    value.as_object_mut().unwrap().remove("request_sha256");
    (value, result)
}

#[test]
fn statless_jewelry_and_off_hands_leave_the_same_fight() {
    let mut priest: Value = serde_json::from_str(include_str!(
        "../fixtures/mage/prepared-v2/production-shadow-priest.request.json"
    ))
    .unwrap();
    priest["simOptions"]["iterations"] = json!(10);
    let equipped = &mut priest["raid"]["parties"][0]["players"][0]["equipment"]["items"];
    // This fixture uses a compact equipment list. Check both positions before replacing them.
    assert_eq!(equipped[1]["id"], 18691);
    assert_eq!(equipped[13]["id"], 22329);
    equipped[1] = json!({});
    equipped[13] = json!({});
    let empty = run(&priest);
    for id in [
        6292, 6294, 6295, 6309, 6310, 6311, 6363, 6364, 6653, 13882, 13883, 13884, 13885, 13886,
        13887, 13901, 13902, 13903, 13904, 13905, 13906, 13914, 13915, 13916, 13917, 16967, 272014,
    ] {
        let slot = if id == 272014 { 1 } else { 13 };
        let mut wearing = priest.clone();
        wearing["raid"]["parties"][0]["players"][0]["equipment"]["items"][slot] = json!({"id": id});
        assert_eq!(run(&wearing), empty, "Forever item {id}");
        let refusal = prepare_json_with(wearing.to_string().as_bytes(), "rust", Rules::GoReference);
        assert!(matches!(refusal, Err(PrepareError::Refused(reason))
            if reason.to_string().contains(&format!("no item with id {id}"))));
    }
}
