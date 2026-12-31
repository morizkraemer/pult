//! Presets that follow another preset, and presets that play with their own
//! MAtricks (fade and delay fanned over the fixtures they are called on).

use pult_core::edit::{apply_all, Edit, PresetScope, StoreMode};
use pult_core::matricks::AxisMatricks;
use pult_core::sample::sample_show;
use pult_core::state::{cue_duration, store_preset, update_preset};
use pult_core::*;

const RED: PresetId = 90;
const COPY: PresetId = 91;

fn red(v: f32) -> Preset {
    Preset::with_values(
        RED,
        "Red",
        PresetKind::Color,
        [(Attribute::ColorR, v)].into(),
        Default::default(),
        Default::default(),
    )
}

fn fan(fade: Option<[f32; 2]>, delay: Option<[f32; 2]>) -> Matricks {
    Matricks::with_x(AxisMatricks {
        fade,
        delay,
        ..Default::default()
    })
}

fn put(show: &mut Show, preset: Preset) {
    apply_all(show, vec![Edit::PutPreset { preset }]).unwrap();
}

/// Preset 90 (red) and 91 that follows it.
fn show() -> Show {
    let mut show = sample_show();
    put(&mut show, red(1.0));
    let mut p = Preset::new(COPY, "Copy", PresetKind::Color);
    p.follows = Some(RED);
    put(&mut show, p);
    show
}

fn r(show: &Show, id: PresetId) -> Option<f32> {
    let p = show.preset(id).unwrap();
    p.content.steps[0].values.get(&Attribute::ColorR).copied()
}

fn programmer(show: &Show, ids: &[u32], preset: PresetId) -> EngineState {
    let mut st = EngineState::default();
    st.select(fids(ids.iter().copied()));
    st.apply_preset(show, preset).unwrap();
    st
}

#[test]
fn a_follower_takes_the_values_and_every_later_change() {
    let mut show = show();
    assert_eq!(r(&show, COPY), Some(1.0));
    put(&mut show, red(0.4));
    assert_eq!(r(&show, COPY), Some(0.4));
    assert_eq!(show.preset(COPY).unwrap().name, "Copy");
}

#[test]
fn changing_a_followers_values_makes_them_its_own() {
    let mut show = show();
    let mut p = show.preset(COPY).unwrap().clone();
    p.put_fixed(&Level::Shared, &Attribute::ColorR, 0.2);
    put(&mut show, p);
    assert_eq!(show.preset(COPY).unwrap().follows, None);
    put(&mut show, red(0.4));
    assert_eq!(r(&show, COPY), Some(0.2));
}

#[test]
fn deleting_the_first_preset_keeps_the_values() {
    let mut show = show();
    apply_all(
        &mut show,
        vec![Edit::DeletePreset {
            id: RED,
            force: true,
        }],
    )
    .unwrap();
    assert_eq!(show.preset(COPY).unwrap().follows, None);
    assert_eq!(r(&show, COPY), Some(1.0));
}

#[test]
fn chains_follow_the_first_and_circles_are_cut() {
    let mut show = show();
    let mut third = Preset::new(92, "Third", PresetKind::Color);
    third.follows = Some(COPY);
    put(&mut show, third);
    assert_eq!(show.preset(92).unwrap().follows, Some(RED));
    let mut p = red(1.0);
    p.follows = Some(COPY);
    put(&mut show, p);
    assert!(show.presets.iter().any(|p| p.follows.is_none()));
    assert_eq!(r(&show, RED), Some(1.0));
    assert_eq!(r(&show, 92), Some(1.0));
    // A preset of another pool can't be followed.
    let mut dim = Preset::new(93, "Dim", PresetKind::Dimmer);
    dim.follows = Some(RED);
    put(&mut show, dim);
    assert_eq!(show.preset(93).unwrap().follows, None);
}

#[test]
fn storing_only_a_called_preset_makes_one_that_follows_it() {
    let mut show = show();
    let mut st = programmer(&show, &[11, 12], RED);
    st.programmer.matricks = fan(Some([0.0, 2.0]), None);
    let to = PresetRef::Address("4.77".into());
    let id = store_preset(&mut show, &st, &to, None, None, None, None).unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.follows, Some(RED));
    assert_eq!(p.matricks, Some(st.programmer.matricks));
    assert_eq!(r(&show, id), Some(1.0));
}

#[test]
fn a_preset_keeps_the_matricks_it_was_made_with_unless_told_not_to() {
    use pult_core::state::{store_preset_with, PresetKeep};
    let mut show = show();
    let mut st = EngineState::default();
    st.select(fids([11, 12]));
    st.set_attribute(&show, Attribute::ColorR, 0.3).unwrap();
    st.programmer.matricks.x.group = 4;
    st.programmer.matricks.y.step = Some(1);
    for on in [true, false] {
        let to = PresetRef::Address(if on { "4.78" } else { "4.79" }.into());
        let keep = PresetKeep {
            matricks: on,
            ..Default::default()
        };
        let id = store_preset_with(&mut show, &st, &to, None, None, None, None, keep).unwrap();
        let m = show.preset(id).unwrap().matricks;
        assert_eq!(m.map(|m| (m.x.group, m.y.step)), on.then_some((4, None)));
    }
}

#[test]
fn storing_or_updating_values_into_a_follower_ends_the_link() {
    for update in [false, true] {
        let mut show = show();
        let mut st = EngineState::default();
        st.select(fids([11]));
        st.set_attribute(&show, Attribute::ColorR, 0.3).unwrap();
        let to = PresetRef::Id(COPY);
        if update {
            update_preset(&mut show, &st, &to).unwrap();
        } else {
            let scope = Some(PresetScope::Universal);
            store_preset(&mut show, &st, &to, None, None, scope, None).unwrap();
        }
        assert_eq!(show.preset(COPY).unwrap().follows, None);
        // Storing into the first one changes its followers.
        let mut show = self::show();
        let scope = Some(PresetScope::Universal);
        let mode = Some(StoreMode::Merge);
        store_preset(&mut show, &st, &PresetRef::Id(RED), None, None, scope, mode).unwrap();
        assert_eq!(r(&show, COPY), Some(0.3));
    }
}

#[test]
fn a_cue_line_plays_the_presets_fan_unless_it_has_its_own() {
    let mut show = sample_show();
    let mut p = red(1.0);
    p.matricks = Some(fan(None, Some([0.0, 3.0])));
    put(&mut show, p);
    let mut l = CueLine::new(Target::Group(1), LineContent::Preset(RED));
    let d = |l: &CueLine, f| l.live(&show).timing_of(fid(f), (1.0, 0.0)).1;
    assert_eq!([11, 12, 13, 14].map(|f| d(&l, f)), [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(l.duration(&show, (1.0, 0.0)), 4.0);
    let cue = Cue {
        lines: vec![l.clone()],
        fade: 1.0,
        ..show.sequences[0].cues[0].clone()
    };
    assert_eq!(cue_duration(&show, &cue), 4.0);
    l.matricks = Some(LineMatricks {
        delay: Some([0.0, 6.0]),
        ..Default::default()
    });
    assert_eq!([11, 12, 13, 14].map(|f| d(&l, f)), [0.0, 2.0, 4.0, 6.0]);
}

#[test]
fn deleting_a_preset_keeps_its_fan_in_the_cues() {
    let mut show = sample_show();
    let mut p = red(1.0);
    p.matricks = Some(fan(None, Some([0.0, 3.0])));
    put(&mut show, p);
    show.sequences[0].cues[0].lines =
        vec![CueLine::new(Target::Group(1), LineContent::Preset(RED))];
    apply_all(
        &mut show,
        vec![Edit::DeletePreset {
            id: RED,
            force: true,
        }],
    )
    .unwrap();
    let l = &show.sequences[0].cues[0].lines[0];
    assert!(matches!(l.content, LineContent::Values(_)));
    assert_eq!(l.live(&show).timing_of(fid(14), (0.0, 0.0)).1, 3.0);
}

#[test]
fn a_called_preset_fades_and_waits_by_its_fan() {
    let mut show = sample_show();
    let mut p = red(1.0);
    p.matricks = Some(fan(Some([1.0, 1.0]), Some([0.0, 3.0])));
    put(&mut show, p);
    let mut st = EngineState::default();
    st.select(fids([11, 12, 13, 14]));
    st.set_attribute(&show, Attribute::ColorR, 0.0).unwrap();
    let stage = render::resolve(&show, &st, 10.0);
    let before = st.programmer_on_stage(&show);
    st.apply_preset_at(&show, RED, 10.0).unwrap();
    st.start_programmer_fade(&show, &before, &stage, 10.0, Some(RED));
    let red_at = |st: &mut EngineState, t: f64| {
        st.tick(&show, t);
        let v = render::resolve(&show, st, t);
        [11, 12, 13, 14].map(|f| v[&fid(f)][&Attribute::ColorR])
    };
    assert_eq!(red_at(&mut st, 10.5), [0.5, 0.0, 0.0, 0.0]);
    assert_eq!(red_at(&mut st, 12.5), [1.0, 1.0, 0.5, 0.0]);
    assert_eq!(red_at(&mut st, 14.0), [1.0; 4]);
}

#[test]
fn a_typed_value_ends_the_fade_of_a_called_preset_at_once() {
    let mut show = sample_show();
    let mut p = red(1.0);
    p.matricks = Some(fan(Some([4.0, 4.0]), None));
    put(&mut show, p);
    let mut st = EngineState::default();
    st.select(fids([11, 12]));
    let stage = render::resolve(&show, &st, 0.0);
    let before = st.programmer_on_stage(&show);
    st.apply_preset(&show, RED).unwrap();
    st.start_programmer_fade(&show, &before, &stage, 0.0, Some(RED));
    st.select(fids([11]));
    let before = st.programmer_on_stage(&show);
    let stage = render::resolve(&show, &st, 1.0);
    st.set_attribute(&show, Attribute::ColorR, 0.5).unwrap();
    st.start_programmer_fade(&show, &before, &stage, 1.0, None);
    let v = render::resolve(&show, &st, 1.0);
    assert_eq!(v[&fid(11)][&Attribute::ColorR], 0.5);
    assert_eq!(v[&fid(12)][&Attribute::ColorR], 0.25);
}

#[test]
fn a_phaser_preset_is_placed_and_ripples_in_by_its_matricks() {
    let mut show = sample_show();
    let id = show.phaser_presets()[0];
    let mut p = show.preset(id).unwrap().clone();
    p.spread = None;
    p.matricks = Some(Matricks::with_x(AxisMatricks {
        wings: 2,
        delay: Some([0.0, 2.0]),
        ..Default::default()
    }));
    put(&mut show, p);
    let st = programmer(&show, &[11, 12, 13, 14], id);
    let l = &st.programmer.lines[0];
    assert_eq!(l.spread[&fid(14)], l.spread[&fid(11)]);
    // In a cue it goes on following the preset's MAtricks.
    let stored = &st.programmer_as_lines(&show)[0];
    assert!(stored.spread.is_empty());
    assert_eq!(stored.live(&show).spread, l.spread);
    assert_eq!(stored.live(&show).timing_of(fid(12), (0.0, 0.0)).1, 2.0);
}

/// A dimmer preset (100 %) and one for red, both called, a tilt typed.
fn mix() -> (Show, EngineState) {
    let mut show = show();
    put(
        &mut show,
        Preset::with_values(
            93,
            "Full",
            PresetKind::Dimmer,
            [(Attribute::Dimmer, 1.0)].into(),
            Default::default(),
            Default::default(),
        ),
    );
    let mut st = programmer(&show, &[11], RED);
    st.apply_preset(&show, 93).unwrap();
    (show, st)
}

fn store_all(show: &mut Show, st: &EngineState, scope: PresetScope) -> PresetId {
    let at = PresetRef::Address("21.50".into());
    store_preset(show, st, &at, None, None, Some(scope), None).unwrap()
}

fn has(show: &Show, id: PresetId, a: Attribute) -> Option<f32> {
    let f = fid(11);
    let v = show.preset(id).unwrap().resolve(show, &[f]);
    v.into_iter().find(|x| x.0 == f && x.1 == a).map(|x| x.2)
}

#[test]
fn a_store_from_two_presets_and_a_typed_value_links_each_part() {
    for scope in [
        PresetScope::Selective,
        PresetScope::Global,
        PresetScope::Universal,
    ] {
        let (mut show, mut st) = mix();
        st.programmer
            .values
            .insert(fid(11), [(Attribute::ColorG, 0.3)].into());
        let id = store_all(&mut show, &st, scope);
        assert_eq!(has(&show, id, Attribute::ColorR), Some(1.0));
        assert_eq!(has(&show, id, Attribute::Dimmer), Some(1.0));
        assert_eq!(has(&show, id, Attribute::ColorG), Some(0.3));
        put(&mut show, red(0.4));
        assert_eq!(has(&show, id, Attribute::ColorR), Some(0.4), "follows Red");
        assert_eq!(has(&show, id, Attribute::ColorG), Some(0.3), "its own");
        assert_eq!(show.preset(id).unwrap().embeds.len(), 2);
        // Kept by the show file.
        let s = serde_json::to_string(&show).unwrap();
        let back: Show = serde_json::from_str(&s).unwrap();
        assert_eq!(back.preset(id), show.preset(id));
    }
}

#[test]
fn an_embedded_value_changed_by_hand_stops_following() {
    let (mut show, st) = mix();
    let id = store_all(&mut show, &st, PresetScope::Universal);
    let mut p = show.preset(id).unwrap().clone();
    p.content.steps[0].values.insert(Attribute::ColorR, 0.7);
    put(&mut show, p);
    put(&mut show, red(0.4));
    assert_eq!(has(&show, id, Attribute::ColorR), Some(0.7));
    let left = &show.preset(id).unwrap().embeds;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].from, 93);
}

#[test]
fn deleting_an_embedded_preset_keeps_the_value() {
    let (mut show, st) = mix();
    let id = store_all(&mut show, &st, PresetScope::Selective);
    show.presets.retain(|p| p.id != RED);
    show.sync_followers();
    assert_eq!(has(&show, id, Attribute::ColorR), Some(1.0));
    assert_eq!(show.preset(id).unwrap().embeds.len(), 1);
}

#[test]
fn with_embedded_off_called_presets_are_stored_without_a_link() {
    use pult_core::state::{store_preset_with, PresetKeep};
    let keep = PresetKeep {
        embedded: false,
        ..Default::default()
    };
    let single = show();
    let single_st = programmer(&single, &[11], RED);
    // A mix, and one preset called on its own.
    for (mut show, st) in [mix(), (single, single_st)] {
        let to = PresetRef::Address("21.77".into());
        let scope = Some(PresetScope::Selective);
        let id = store_preset_with(&mut show, &st, &to, None, None, scope, None, keep).unwrap();
        let p = show.preset(id).unwrap();
        assert!(p.embeds.is_empty() && p.follows.is_none());
        assert_eq!(has(&show, id, Attribute::ColorR), Some(1.0));
        put(&mut show, red(0.4));
        show.sync_followers();
        assert_eq!(has(&show, id, Attribute::ColorR), Some(1.0), "its own");
    }
}
