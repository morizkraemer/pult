//! A cue line that follows a MAtricks pool object with a Phase layer rolls
//! its phaser across the fixtures, over the phaser's own (zero) phase.
//! A whole circle (0 > 360) shares the circle out: the last fixture does
//! not land back on the first.
use pult_core::edit::{apply, Edit};
use pult_core::model::{CueLine, LineContent, MatricksObject};
use pult_core::sample::sample_show;
use pult_core::*;

#[test]
fn pool_phase_layer_spreads_a_phaser_line() {
    let mut show = sample_show();
    let mut m = pult_core::matricks::Matricks::default();
    m.x.phase = Some([0.0, 360.0]);
    apply(
        &mut show,
        Edit::PutMatricks {
            matricks: MatricksObject {
                id: 7,
                name: "Phase".into(),
                appearance: None,
                matricks: m,
            },
        },
    )
    .unwrap();
    let ids: Vec<FixtureId> = (1..=4).map(fid).collect();
    let p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    let mut line = CueLine::new(
        Target::Fixtures(ids.clone()),
        LineContent::Phaser(Box::new(p)),
    );
    line.matricks_pool = Some(7);
    let live = line.live(&show);
    let phases: Vec<f32> = ids
        .iter()
        .map(|f| live.phase.get(f).copied().unwrap_or(-1.0))
        .collect();
    assert_eq!(phases, vec![0.0, 90.0, 180.0, 270.0]);
}
