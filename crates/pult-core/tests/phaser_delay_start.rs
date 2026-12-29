//! Where in its cycle a fixture's phaser is when the fixture comes in after
//! its own delay (MAtricks Delay layer on the cue line).
use pult_core::edit::{apply, Edit};
use pult_core::model::{CueLine, LineContent, MatricksObject};
use pult_core::render::resolve;
use pult_core::sample::sample_show;
use pult_core::*;

const GO: f64 = 10.3;

/// Four steps of one beat at 240 BPM (1 s a cycle): 1.0, 0.75, 0.5, 0.25,
/// so the level tells the step.
fn steps(sync: bool, nshot: Option<f32>) -> Phaser {
    Phaser {
        steps: [1.0, 0.75, 0.5, 0.25]
            .iter()
            .map(|v| PhaserStep::new([(Attribute::Dimmer, *v)].into_iter().collect()))
            .collect(),
        bpm: 240.0,
        transition: 0.0,
        sync,
        nshot,
        phase_from: 0.0,
        phase_to: 0.0,
        ..Phaser::default()
    }
}

/// Each fixture as (first moment lit after the Go, step it shows then).
fn arrivals(p: Phaser, preset: bool, cook: bool) -> Vec<Option<(f64, u32)>> {
    let mut show = sample_show();
    let mut m = pult_core::matricks::Matricks::default();
    // Delays 0, 0.3, 0.6, 0.9 s.
    m.x.delay = Some([0.0, 0.9]);
    apply(
        &mut show,
        Edit::PutMatricks {
            matricks: MatricksObject {
                id: 7,
                name: "D".into(),
                appearance: None,
                matricks: m,
            },
        },
    )
    .unwrap();
    let content = if preset {
        let mut pr = show.presets[0].clone();
        pr.id = 9900;
        pr.number = Some(99);
        pr.kind = PresetKind::Dimmer;
        pr.content = p;
        pr.spread = None;
        show.presets.push(pr);
        LineContent::Preset(9900)
    } else {
        LineContent::Phaser(Box::new(p))
    };
    let mut line = CueLine::new(
        Target::Fixtures([1, 2, 21, 22].into_iter().map(fid).collect()),
        content,
    );
    line.matricks_pool = Some(7);
    let mut s = show.sequences[0].clone();
    s.id = 90;
    s.cues.truncate(1);
    s.cues[0].fade = 0.0;
    s.cues[0].delay = 0.0;
    s.cues[0].lines = vec![line];
    let cooked = pult_core::cook::cook(&show, &s.cues[0].lines[0]);
    show.sequences.push(s);
    if cook {
        let l = &mut show.sequences.last_mut().unwrap().cues[0].lines[0];
        l.cooked = Some(cooked.expect("a pool line cooks"));
    }
    let mut st = EngineState::default();
    st.go(&show, 90, GO).unwrap();
    [1, 2, 21, 22]
        .into_iter()
        .map(|f| {
            (0..3000).find_map(|i| {
                let dt = i as f64 / 1000.0 + 0.0005;
                let v = resolve(&show, &st, GO + dt)
                    .get(&fid(f))
                    .and_then(|v| v.get(&Attribute::Dimmer))
                    .copied()
                    .unwrap_or(0.0);
                (v > 0.01).then(|| (dt, ((1.0 - v) * 4.0).round() as u32 + 1))
            })
        })
        .collect()
}

/// The steps the four fixtures show as they come in.
fn steps_shown(p: Phaser, preset: bool, cook: bool) -> Vec<Option<u32>> {
    let at = arrivals(p, preset, cook);
    for (a, want) in at.iter().zip([0.0, 0.3, 0.6, 0.9]) {
        if let Some((t, _)) = a {
            assert!((t - want).abs() < 0.01, "came in at {t}, not {want}");
        }
    }
    at.into_iter().map(|a| a.map(|(_, s)| s)).collect()
}

/// All fixtures share one phaser clock; the delay only decides when each one
/// comes in (MA3 with Delay To Phase off, its default). Same for inline
/// phasers, phaser presets and cooked lines.
#[test]
fn a_delay_does_not_move_the_phaser() {
    for (preset, cook) in [(false, false), (true, false), (true, true)] {
        let shown = |sync, nshot| steps_shown(steps(sync, nshot), preset, cook);
        // Sync on: the clock was at step 2 at the Go (10.3 s).
        assert_eq!(shown(true, None), [Some(2), Some(3), Some(4), Some(1)]);
        // Sync off: step 1 at the Go, not when the fixture comes in.
        assert_eq!(shown(false, None), [Some(1), Some(2), Some(3), Some(4)]);
        // NShot counts from the Go: half a cycle is over before the late
        // fixtures come in, so they never light.
        assert_eq!(shown(false, Some(0.5)), [Some(1), Some(2), None, None]);
        assert_eq!(shown(true, Some(0.5)), [Some(1), Some(2), None, None]);
    }
}
