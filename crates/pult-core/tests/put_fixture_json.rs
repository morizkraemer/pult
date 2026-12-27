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

#[test]
fn placing_fixtures_and_stage_objects() {
    let mut show = pult_core::sample::sample_show();
    let ids: Vec<_> = show.fixtures.iter().take(2).map(|f| f.id).collect();
    let run = |show: &mut pult_core::Show, j: String| {
        pult_core::edit::apply_all(show, vec![serde_json::from_str(&j).unwrap()])
    };
    run(&mut show, format!(r#"{{"op":"place_fixtures","places":[{{"fixture":{},"position":[-2,1,4],"rotation":[0,0,90]}},{{"fixture":{},"position":[2,1,4],"rotation":[0,0,0]}}]}}"#, ids[0], ids[1])).unwrap();
    assert_eq!(
        show.fixture(ids[0]).unwrap().position,
        Some([-2.0, 1.0, 4.0])
    );
    assert_eq!(
        show.fixture(ids[0]).unwrap().rotation,
        Some([0.0, 0.0, 90.0])
    );
    assert_eq!(show.fixture(ids[1]).unwrap().rotation, None);
    // One unknown fixture: nothing moves.
    let before = show.clone();
    assert!(run(&mut show, format!(r#"{{"op":"place_fixtures","places":[{{"fixture":{},"position":null}},{{"fixture":99999,"position":null}}]}}"#, ids[0])).is_err());
    assert_eq!(show.fixtures, before.fixtures);

    let floor = r#"{"op":"put_stage_object","object":{"id":1,"name":"Floor","position":[0,0,-0.05],"size":[12,8,0]}}"#;
    run(&mut show, floor.into()).unwrap();
    assert_eq!(show.stage[0].size, [12.0, 8.0, 0.01]);
    let back: pult_core::Show =
        serde_json::from_str(&serde_json::to_string(&show).unwrap()).unwrap();
    assert_eq!(back.stage, show.stage);
    run(
        &mut show,
        r#"{"op":"delete_stage_objects","ids":[1]}"#.into(),
    )
    .unwrap();
    assert!(show.stage.is_empty());
}
