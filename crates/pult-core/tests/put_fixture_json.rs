//! Patch's Apply sends put_fixture with the fixture as JSON: map keys are
//! strings there, also for a fixture's own defaults (keyed by cell).

use pult_core::edit::Edit;

#[test]
fn put_fixture_with_defaults_and_curves_parses() {
    let j = r#"{"op":"put_fixture","fixture":{"id":104,"name":"MH368 4","fixture_type":"t","mode":"m",
        "patch":{"universe":1,"address":243},"defaults":{"0":{"Dimmer":0.5}},"dmx_curves":{"Dimmer":5}}}"#;
    let e: Edit = serde_json::from_str(j).unwrap();
    assert!(matches!(e, Edit::PutFixture { .. }));
}
