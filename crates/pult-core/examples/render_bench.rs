//! Render timing on a big show: `cargo run --release -p pult-core --example
//! render_bench -- 1500 200`. Vipers (33 ch), one tracking sequence of N cues
//! with hand values and presets on groups, plus a phaser, at the last cue
//! and mid-fade. Prints the time per frame; 30 Hz needs < 33 ms, 44 Hz < 22.7 ms.

use pult_core::sample::{viper_type, VIPER, VIPER_MODE};
use pult_core::*;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let n: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(300);
    let cues: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(200);
    let mut show = big_show(n, cues);
    let t0 = Instant::now();
    show.refresh_cooked();
    println!(
        "cook every cue line: {:.2} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
    let t0 = Instant::now();
    show.refresh_cooked();
    println!(
        "refresh cooked (after a show change): {:.2} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
    assert!(
        show.validate().is_empty(),
        "{:?}",
        &show.validate()[..3.min(show.validate().len())]
    );
    let mut st = EngineState::default();
    st.goto(&show, 1, cues - 1, 0.0).unwrap();
    st.go(&show, 1, 100.0).unwrap(); // wrap: fade from last to first
    st.goto(&show, 1, cues - 1, 100.0).unwrap();
    st.go(&show, 2, 0.0).unwrap();
    // Warm up, then time.
    let shared = pult_core::render::SharedCache::default();
    st.render_cache = Some(shared.clone());
    let t0 = Instant::now();
    render_cached(&show, &st, 101.0, &mut shared.lock(), 1);
    println!(
        "first frame (cold cache): {:.2} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
    let frames = 30;
    let t = Instant::now();
    for i in 0..frames {
        std::hint::black_box(render_cached(
            &show,
            &st,
            101.0 + i as f64 * 0.02,
            &mut shared.lock(),
            1,
        ));
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    // A Go in steady state: the command, then the first frame after it.
    st.goto(&show, 1, cues / 2, 102.0).unwrap();
    render_cached(&show, &st, 102.5, &mut shared.lock(), 1);
    let t1 = Instant::now();
    st.go(&show, 1, 103.0).unwrap();
    let go_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let t2 = Instant::now();
    render_cached(&show, &st, 103.1, &mut shared.lock(), 1);
    println!(
        "Go: command {go_ms:.2} ms, next frame {:.2} ms",
        t2.elapsed().as_secs_f64() * 1000.0
    );
    println!(
        "{n} fixtures, {cues} tracking cues: {per:.2} ms/frame ({:.0} fps max)",
        1000.0 / per
    );
    let t3 = Instant::now();
    let json = serde_json::to_vec(&show).unwrap();
    let state = serde_json::to_vec(&st).unwrap();
    println!(
        "Autosave serialize: show {} KB + state {} B in {:.2} ms",
        json.len() / 1024,
        state.len(),
        t3.elapsed().as_secs_f64() * 1000.0
    );
}

pub fn big_show(n: u32, cues: usize) -> Show {
    let mut show = Show::empty("Bench");
    show.fixture_types = vec![viper_type()];
    let vals = |pairs: &[(Attribute, f32)]| -> AttributeValues { pairs.iter().cloned().collect() };
    let preset = |id, kind, global| {
        Preset::with_values(
            id,
            format!("P{id}"),
            kind,
            global,
            Default::default(),
            Default::default(),
        )
    };
    show.presets = vec![
        preset(1, PresetKind::Dimmer, vals(&[(Attribute::Dimmer, 1.0)])),
        preset(
            22,
            PresetKind::Color,
            vals(&[(Attribute::Other("ColorSub_M".into()), 1.0)]),
        ),
        preset(
            11,
            PresetKind::Position,
            vals(&[(Attribute::Pan, 0.5), (Attribute::Tilt, 0.5)]),
        ),
        preset(41, PresetKind::Focus, vals(&[(Attribute::Zoom, 1.0)])),
    ];
    let sample = pult_core::sample::sample_show();
    let ph = sample
        .preset(sample.phaser_presets()[0])
        .unwrap()
        .phaser()
        .cloned();
    show.fixtures = (1..=n)
        .map(|i| {
            let idx = (i - 1) as u16;
            Fixture {
                id: FixtureId::new(i),
                name: format!("Viper {i}"),
                fixture_type: VIPER.into(),
                mode: VIPER_MODE.into(),
                patch: Some(DmxAddress {
                    universe: 1 + idx / 15,
                    address: 1 + (idx % 15) * 33,
                }),
                position: None,
                invert_pan: false,
                invert_tilt: false,
                reverse_cells: false,
                rotation: None,
                dmx_curves: Default::default(),
                defaults: Default::default(),
                default_presets: Default::default(),
            }
        })
        .collect();
    let all: Vec<FixtureId> = show.fixtures.iter().map(|f| f.id).collect();
    show.groups = (0..10u32)
        .map(|g| Group {
            appearance: None,
            id: g + 1,
            name: format!("G{g}"),
            fixtures: all
                .iter()
                .copied()
                .filter(|f| f.fixture % 10 == g)
                .collect(),
            grid: Vec::new(),
        })
        .collect();
    let mut s = pult_core::sample::sample_show().sequences[0].clone();
    s.tracking = true;
    s.cues = (0..cues)
        .map(|c| {
            let mut lines = Vec::new();
            // Hand values on a slice of fixtures.
            for k in 0..20u32 {
                let f = FixtureId::new(1 + ((c as u32 * 37 + k * 13) % n));
                let mut v = AttributeValues::new();
                v.insert(Attribute::Dimmer, (c % 10) as f32 / 10.0);
                v.insert(Attribute::Pan, (k % 7) as f32 / 7.0);
                v.insert(Attribute::Other("ColorSub_C".into()), 0.5);
                lines.push(CueLine {
                    target: Target::Fixtures(vec![f]),
                    content: LineContent::Values(v),
                    fade: None,
                    delay: None,
                    ..Default::default()
                });
            }
            // Presets on groups.
            let g = 1 + (c as u32 % 10);
            for p in [1, 22, 11, 41] {
                lines.push(CueLine {
                    target: Target::Group(g),
                    content: LineContent::Preset(p),
                    fade: None,
                    delay: None,
                    ..Default::default()
                });
            }
            Cue {
                id: 0,
                number: (c + 1) as f64,
                name: String::new(),
                fade: 3.0,
                delay: 0.0,
                trigger: Trigger::Go,
                note: Default::default(),
                lines,
                ..Default::default()
            }
        })
        .collect();
    show.sequences = vec![s];
    let mut fx = show.sequences[0].clone();
    fx.id = 2;
    fx.tracking = false;
    fx.cues = vec![Cue {
        id: 0,
        number: 1.0,
        name: String::new(),
        fade: 0.0,
        delay: 0.0,
        trigger: Trigger::Go,
        note: Default::default(),
        lines: vec![CueLine {
            target: Target::Group(1),
            content: LineContent::Phaser(Box::new(ph.clone().unwrap())),
            fade: None,
            delay: None,
            ..Default::default()
        }],
        ..Default::default()
    }];
    show.sequences.push(fx);
    show.output.artnet.clear();
    show
}
