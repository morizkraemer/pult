//! Engine bug hunt (19 Dec). Each test states what should happen. The
//! phaser layering ones (f1, f2, f3, f7) pass since the one layering rule
//! (render::lay_cue), the programmer ones (f5, f8) since the last call wins
//! there; ignored ones are open bugs, so the suite stays green: `cargo test -p pult-core --test bughunt_engine -- --ignored`.

use pult_core::edit::{apply_all, Edit};
use pult_core::sample::sample_show;
use pult_core::*;

fn val(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&a))
        .copied()
        .unwrap_or(-1.0)
}

/// Min and max of a value over 4 s (enough for a 60 BPM wave / 20 BPM circle part).
fn span(show: &Show, st: &EngineState, t0: f64, f: u32, a: Attribute) -> (f32, f32) {
    (0..200)
        .map(|i| val(show, st, t0 + i as f64 * 0.02, f, a.clone()))
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn line(target: Target, content: LineContent) -> CueLine {
    CueLine::new(target, content)
}

fn fx(ids: &[u32]) -> Target {
    Target::Fixtures(fids(ids.iter().copied()))
}

fn values(a: Attribute, v: f32) -> LineContent {
    LineContent::Values([(a, v)].into_iter().collect())
}

fn phaser(p: Phaser) -> LineContent {
    LineContent::Phaser(Box::new(p))
}

/// A sequence with the given cues (number, lines), fade 0.
fn seq(id: SequenceId, tracking: bool, cues: Vec<(f64, Vec<CueLine>)>) -> Sequence {
    let mut s: Sequence = serde_json::from_value(serde_json::json!({
        "id": id, "name": format!("S{id}"), "cues": [], "tracking": tracking
    }))
    .unwrap();
    s.cues = cues
        .into_iter()
        .map(|(n, lines)| Cue {
            id: 0,
            number: n,
            lines,
            ..Default::default()
        })
        .collect();
    s
}

fn pan_wave(id: u32) -> Phaser {
    // Absolute Pan 0.1 <-> 0.9, one cycle a second.
    let mut p = Phaser::wave(id, "", Attribute::Pan, 0.1, 0.9);
    p.bpm = 60.0;
    p
}

// ---------------------------------------------------------------- 1 ----
// Phasers are composited on top of ALL sequences' statics, after LTP and
// priority were decided. A phaser in an older / lower-priority sequence
// beats a newer / higher-priority sequence's static value.

#[test]
fn f1a_phaser_in_older_sequence_beats_a_later_go_ltp() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        false,
        vec![(1.0, vec![line(fx(&[31]), phaser(pan_wave(901)))])],
    ));
    show.sequences.push(seq(
        91,
        false,
        vec![(1.0, vec![line(fx(&[31]), values(Attribute::Pan, 0.5))])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 91, 1.0).unwrap(); // later Go: LTP says Pan is 0.5 now
    let (lo, hi) = span(&show, &st, 2.0, 31, Attribute::Pan);
    assert!(
        (lo - 0.5).abs() < 1e-3 && (hi - 0.5).abs() < 1e-3,
        "Pan should hold 0.5 from the later sequence, but moves {lo}..{hi}"
    );
}

#[test]
fn f1b_low_priority_phaser_beats_high_priority_static() {
    let mut show = sample_show();
    let mut low = seq(
        90,
        false,
        vec![(1.0, vec![line(fx(&[31]), phaser(pan_wave(901)))])],
    );
    low.priority = Priority::Low;
    let mut high = seq(
        91,
        false,
        vec![(1.0, vec![line(fx(&[31]), values(Attribute::Pan, 0.5))])],
    );
    high.priority = Priority::High;
    show.sequences.push(low);
    show.sequences.push(high);
    let mut st = EngineState::default();
    // High first, low later: priority must still win.
    st.go(&show, 91, 0.0).unwrap();
    st.go(&show, 90, 1.0).unwrap();
    let (lo, hi) = span(&show, &st, 2.0, 31, Attribute::Pan);
    assert!(
        (lo - 0.5).abs() < 1e-3 && (hi - 0.5).abs() < 1e-3,
        "High priority Pan 0.5 should win, but Pan moves {lo}..{hi}"
    );
}

#[test]
fn f1c_relative_phaser_of_another_sequence_rides_on_a_later_static() {
    let mut show = sample_show();
    let mut circle = Phaser::circle(902, "", 0.1);
    circle.bpm = 60.0;
    show.sequences.push(seq(
        90,
        false,
        vec![(
            1.0,
            vec![
                line(fx(&[31]), values(Attribute::Pan, 0.3)),
                line(fx(&[31]), phaser(circle)),
            ],
        )],
    ));
    show.sequences.push(seq(
        91,
        false,
        vec![(1.0, vec![line(fx(&[31]), values(Attribute::Pan, 0.7))])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 91, 1.0).unwrap();
    let (lo, hi) = span(&show, &st, 2.0, 31, Attribute::Pan);
    assert!(
        (hi - lo) < 1e-3,
        "sequence 91 took Pan (LTP); sequence 90's circle still swings it {lo}..{hi}"
    );
}

#[test]
fn f1d_a_tracked_phaser_does_not_take_keys_back_on_the_next_go() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        true,
        vec![
            (1.0, vec![line(fx(&[31]), phaser(pan_wave(908)))]),
            (2.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 1.0))]),
        ],
    ));
    show.sequences.push(seq(
        91,
        false,
        vec![(1.0, vec![line(fx(&[31]), values(Attribute::Pan, 0.5))])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 91, 1.0).unwrap();
    st.go(&show, 90, 2.0).unwrap(); // cue 2 does not touch Pan: it only tracks
    let (lo, hi) = span(&show, &st, 3.0, 31, Attribute::Pan);
    assert!(
        (lo - 0.5).abs() < 1e-3 && (hi - 0.5).abs() < 1e-3,
        "the tracked phaser took Pan back from sequence 91: {lo}..{hi}"
    );
}

// ---------------------------------------------------------------- 2 ----
// Inside one tracking sequence, "later line wins" is enforced for statics
// (cue_values) and for static-after-phaser (cue_phaser_lines), but not for
// phaser-after-phaser or Release-after-phaser.

#[test]
fn f2a_a_later_cues_phaser_does_not_replace_the_tracked_one() {
    let mut show = sample_show();
    let mut a = Phaser::circle(903, "", 0.1);
    a.bpm = 60.0;
    let mut b = Phaser::circle(904, "", 0.1);
    b.bpm = 60.0;
    b.phase_from = 90.0; // a different circle, same keys
    b.phase_to = 90.0;
    show.sequences.push(seq(
        90,
        true,
        vec![
            (
                1.0,
                vec![
                    line(fx(&[31]), values(Attribute::Pan, 0.5)),
                    line(fx(&[31]), phaser(a)),
                ],
            ),
            (2.0, vec![line(fx(&[31]), phaser(b))]),
        ],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    let (lo1, hi1) = span(&show, &st, 1.0, 31, Attribute::Pan);
    st.go(&show, 90, 10.0).unwrap();
    let (lo2, hi2) = span(&show, &st, 11.0, 31, Attribute::Pan);
    assert!(
        ((hi2 - lo2) - (hi1 - lo1)).abs() < 0.02,
        "cue 2's circle should replace cue 1's (same keys): swing was {:.3}, now {:.3} (both run)",
        hi1 - lo1,
        hi2 - lo2
    );
}

#[test]
fn f2b_release_in_a_later_cue_does_not_stop_a_tracked_phaser() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        true,
        vec![
            (1.0, vec![line(fx(&[31]), phaser(pan_wave(905)))]),
            (
                2.0,
                vec![line(fx(&[31]), LineContent::Release(vec![Attribute::Pan]))],
            ),
        ],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 90, 10.0).unwrap();
    let (lo, hi) = span(&show, &st, 12.0, 31, Attribute::Pan);
    assert!(
        hi - lo < 1e-3,
        "cue 2 releases Pan, but the cue 1 phaser still moves it {lo}..{hi}"
    );
}

// ---------------------------------------------------------------- 3 ----
// Off when Overridden asks only the static values. A sequence whose
// statics are taken but whose phaser still shows is "overridden".

#[test]
fn f3_off_when_overridden_ignores_running_phasers() {
    let mut show = sample_show();
    let mut wave = Phaser::wave(906, "", Attribute::Dimmer, 0.0, 1.0);
    wave.bpm = 60.0;
    show.sequences.push(seq(
        90,
        false,
        vec![(
            1.0,
            vec![
                line(fx(&[31]), values(Attribute::Tilt, 0.3)),
                line(fx(&[1]), phaser(wave)),
            ],
        )],
    ));
    show.sequences.push(seq(
        91,
        false,
        vec![(1.0, vec![line(fx(&[31]), values(Attribute::Tilt, 0.6))])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 91, 1.0).unwrap();
    let (lo, hi) = span(&show, &st, 2.0, 1, Attribute::Dimmer);
    assert!(
        hi - lo > 0.5,
        "setup: sequence 90's dimmer phaser is on stage"
    );
    assert!(
        !pult_core::render::overridden(&show, &st, 90),
        "sequence 90 still shows a phaser on fixture 1, yet counts as fully overridden"
    );
}

// ---------------------------------------------------------------- 4 ----
// Cue identity: playbacks hold an index, Load / Restart hold a number,
// Tracking Distance holds an absolute number. Renumbering keeps none of
// them in step.

fn three_cues() -> Sequence {
    seq(
        90,
        true,
        vec![
            (1.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 1.0))]),
            (2.0, vec![line(fx(&[2]), values(Attribute::Dimmer, 1.0))]),
            (3.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 0.5))]),
        ],
    )
}

fn renumber(n: f64, to: f64) -> Edit {
    serde_json::from_value(serde_json::json!({
        "op": "renumber_cue", "sequence": 90, "number": n, "to": to
    }))
    .unwrap()
}

#[test]

fn f4a_move_cue_range_turns_the_running_sequence_off() {
    let mut show = sample_show();
    show.sequences.push(three_cues());
    show.sanitize(); // as on load: every cue gets its stable id
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.go(&show, 90, 1.0).unwrap(); // on cue 2
    let old = show.clone();
    // `Move Cue 1 Thru At 11` = one batch of renumbers, top cue first.
    apply_all(
        &mut show,
        vec![
            renumber(3.0, 13.0),
            renumber(2.0, 12.0),
            renumber(1.0, 11.0),
        ],
    )
    .unwrap();
    st.follow_cues(&old, &show);
    assert!(
        st.playbacks.contains_key(&90),
        "renumbering the cues turned the running sequence off (stage went dark)"
    );
}

#[test]

fn f4b_tracking_distance_does_not_follow_a_renumber() {
    let mut show = sample_show();
    let mut s = three_cues();
    s.cues[0].track_until = Some(2.0); // cue 1 tracks into cue 2 only
    show.sequences.push(s);
    let before = pult_core::render::cue_state(&show, show.sequence(90).unwrap(), 1);
    assert_eq!(
        before.get(&(fid(1), Attribute::Dimmer)),
        Some(&1.0),
        "setup"
    );
    apply_all(
        &mut show,
        vec![
            renumber(3.0, 13.0),
            renumber(2.0, 12.0),
            renumber(1.0, 11.0),
        ],
    )
    .unwrap();
    let after = pult_core::render::cue_state(&show, show.sequence(90).unwrap(), 1);
    assert_eq!(
        after.get(&(fid(1), Attribute::Dimmer)),
        Some(&1.0),
        "after moving cues 1-3 to 11-13, cue 11 no longer tracks into cue 12 (track_until still says 2)"
    );
}

#[test]

fn f4c_a_loaded_cue_is_lost_when_it_is_renumbered() {
    let mut show = sample_show();
    show.sequences.push(three_cues());
    show.sanitize(); // as on load: every cue gets its stable id
    let mut st = EngineState::default();
    st.load(&show, 90, 3.0, 0.0).unwrap();
    let old = show.clone();
    apply_all(&mut show, vec![renumber(3.0, 3.5)]).unwrap();
    st.follow_cues(&old, &show);
    st.go(&show, 90, 1.0).unwrap();
    assert_eq!(
        st.playbacks[&90].cue, 2,
        "Go should start the loaded cue (now 3.5), started cue index {}",
        st.playbacks[&90].cue
    );
}

// ---------------------------------------------------------------- 5 ----
// Programmer: the last call wins (MA3). A preset called after a hand value
// takes the value over.

#[test]
fn f5_preset_called_after_a_hand_value_does_not_take_over() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.apply_preset(&show, 1).unwrap(); // preset 1 = Full
    let v = val(&show, &st, 1.0, 1, Attribute::Dimmer);
    assert!(
        (v - 1.0).abs() < 1e-3,
        "called Full after typing 30 %, fixture shows {v}"
    );
}

// ---------------------------------------------------------------- 6 ----
// Fixture identity: renumber moves every per-fixture map of a line;
// delete only drops the target. A new fixture under the old id inherits
// the deleted one's per-fixture data.

#[test]
#[ignore = "open bug (fixture delete); run with --ignored"]
fn f6_deleted_fixture_leaves_per_fixture_line_data_behind() {
    let mut show = sample_show();
    let mut l = line(Target::Group(2), values(Attribute::Dimmer, 1.0));
    l.timing.insert(
        fid(31),
        FixtureTiming {
            fade: Some(30.0),
            delay: None,
        },
    );
    show.sequences.push(seq(90, false, vec![(1.0, vec![l])]));
    let del: Edit =
        serde_json::from_value(serde_json::json!({"op": "delete_fixtures", "ids": [31]})).unwrap();
    apply_all(&mut show, vec![del]).unwrap();
    let l = &show.sequence(90).unwrap().cues[0].lines[0];
    assert!(
        !l.timing.contains_key(&fid(31)),
        "fixture 31 is deleted but the line still holds its 30 s fade (a new fixture 31 would inherit it)"
    );
}

// ---------------------------------------------------------------- 7 ----
// Cause 1 again, in the tracking tools: Cue Only, Break and Tracking
// Shield compare cue_state (statics only) before and after the change,
// so a phaser stored into a cue passes them untouched.

/// Tracking sequence 90: cue 1 Pan 0.5, cue 2 and 3 only move Tilt.
fn pan_then_tilts(break_cue_3: bool) -> Show {
    let mut show = sample_show();
    let mut s = seq(
        90,
        true,
        vec![
            (1.0, vec![line(fx(&[31]), values(Attribute::Pan, 0.5))]),
            (2.0, vec![line(fx(&[31]), values(Attribute::Tilt, 0.4))]),
            (3.0, vec![line(fx(&[31]), values(Attribute::Tilt, 0.6))]),
        ],
    );
    if break_cue_3 {
        s.cues[2].break_on = Some(vec![]); // Break: all
    }
    show.sequences.push(s);
    show
}

fn store_wave(show: &mut Show, cue: f64, cue_only: bool) {
    let mut st = EngineState::default();
    st.select_fixtures(show, fids([31]), SelectMode::Replace);
    st.apply_phaser(show, pan_wave(0), 0.0).unwrap();
    pult_core::state::store_cue(
        show,
        &st,
        90,
        Some(cue),
        None,
        None,
        pult_core::edit::StoreMode::Merge,
        cue_only,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    show.refresh_cooked();
}

fn pan_in_cue_3(show: &Show) -> (f32, f32) {
    let mut st = EngineState::default();
    st.goto(show, 90, 2, 0.0).unwrap();
    span(show, &st, 1.0, 31, Attribute::Pan)
}

#[test]
fn f7a_cue_only_phaser_tracks_on_anyway() {
    let mut show = pan_then_tilts(false);
    store_wave(&mut show, 2.0, true);
    let (lo, hi) = pan_in_cue_3(&show);
    assert!(
        hi - lo < 1e-3,
        "phaser stored Cue Only into cue 2, yet cue 3 runs it: Pan {lo}..{hi}"
    );
}

#[test]
fn f7b_break_does_not_stop_a_phaser_from_an_earlier_cue() {
    let mut show = pan_then_tilts(true);
    store_wave(&mut show, 1.0, false);
    let (lo, hi) = pan_in_cue_3(&show);
    assert!(
        hi - lo < 1e-3,
        "cue 3 has Break: All, yet the phaser stored into cue 1 runs there: Pan {lo}..{hi}"
    );
}

// ---------------------------------------------------------------- 8 ----
// Cause 3 again: the same two-layer programmer, as Store sees it. Store
// writes the programmer's lines, then its hand values as the last line,
// so the cue copies the stage: Full called after 30 % is stored as Full.

#[test]
fn f8_store_keeps_the_hand_value_under_a_later_preset_call() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.apply_preset(&show, 1).unwrap(); // Full
    pult_core::state::store_cue(
        &mut show,
        &st,
        90,
        Some(1.0),
        None,
        None,
        pult_core::edit::StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    show.refresh_cooked();
    let s = pult_core::render::cue_state(&show, show.sequence(90).unwrap(), 0);
    assert_eq!(
        s.get(&(fid(1), Attribute::Dimmer)),
        Some(&1.0),
        "cue stored {:?}",
        s.get(&(fid(1), Attribute::Dimmer))
    );
}

// --------------------------------------------------------------- 10 ----
// Rate (fade speed) vs Speed (phaser speed). A sequence's Rate scales its
// cue clock; phasers with Sync off take their start from that scaled
// clock, so the Rate fader also changes their speed. With Sync on it
// doesn't: the same phaser runs at two speeds depending on Sync.

fn wave_series(sync: bool, rate: f32) -> Vec<f32> {
    let mut show = sample_show();
    let mut p = pan_wave(907);
    p.sync = sync;
    show.sequences.push(seq(
        90,
        false,
        vec![(1.0, vec![line(fx(&[31]), phaser(p))])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.playbacks.get_mut(&90).unwrap().rate = rate;
    (0..40)
        .map(|i| val(&show, &st, 5.0 + i as f64 * 0.05, 31, Attribute::Pan))
        .collect()
}

#[test]
#[ignore = "open bug (rate vs phaser clock); run with --ignored"]
fn f10_rate_changes_phaser_speed_only_with_sync_off() {
    let normal = wave_series(false, 1.0);
    let fast_rate = wave_series(false, 2.0);
    let diff = normal
        .iter()
        .zip(&fast_rate)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(
        diff < 1e-3,
        "Sync off phaser changes with the sequence's Rate (max diff {diff:.3}); Sync on: {}",
        {
            let s1 = wave_series(true, 1.0);
            let s2 = wave_series(true, 2.0);
            s1.iter()
                .zip(&s2)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max)
        }
    );
}

#[test]
fn f7c_tracking_shield_lets_a_phaser_through() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        true,
        vec![
            (
                1.0,
                vec![line(
                    fx(&[31]),
                    LineContent::Values(
                        [(Attribute::Dimmer, 0.0), (Attribute::Pan, 0.5)]
                            .into_iter()
                            .collect(),
                    ),
                )],
            ),
            (2.0, vec![line(fx(&[31]), values(Attribute::Dimmer, 1.0))]),
        ],
    ));
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.apply_phaser(&show, pan_wave(0), 0.0).unwrap();
    pult_core::state::store_cue(
        &mut show,
        &st,
        90,
        Some(1.0),
        None,
        None,
        pult_core::edit::StoreMode::Merge,
        false,
        &[],
        pult_core::tracking::Shield::UpFromZero,
    )
    .unwrap();
    show.refresh_cooked();
    let mut st = EngineState::default();
    st.goto(&show, 90, 1, 0.0).unwrap();
    let (lo, hi) = span(&show, &st, 1.0, 31, Attribute::Pan);
    assert!(hi - lo < 1e-3, "Shield up from zero should keep cue 2 (where fixture 31 comes on) at Pan 0.5; it runs the cue 1 phaser {lo}..{hi}");
}

// --------------------------------------------------------------- 11 ----
// Cue order: playback, Go and every index assume cues sorted by number
// with unique numbers. Edits sort, but nothing on load or PutSequence
// sorts or refuses duplicates, and validate() does not check either.

#[test]

fn f11_duplicate_or_unsorted_cue_numbers_are_sorted_on_load() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        false,
        vec![
            (2.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 0.2))]),
            (1.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 1.0))]),
            (1.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 0.5))]),
        ],
    ));
    let json = serde_json::to_vec(&show).unwrap();
    let mut loaded = pult_core::showfile::parse_show_file(&json).unwrap();
    loaded.sanitize();
    let errs = loaded.validate();
    let nums: Vec<f64> = loaded
        .sequence(90)
        .unwrap()
        .cues
        .iter()
        .map(|c| c.number)
        .collect();
    // Load sorts the cues and moves a duplicate number up, so no cue is
    // lost and the first Go plays cue 1.
    assert!(
        errs.is_empty() && nums == vec![1.0, 1.001, 2.0],
        "show loads with cue numbers {nums:?} (errors {errs:?})"
    );
}

// --------------------------------------------------------------- 12 ----
// Go while the sequence is fading off (Off fade) starts it fresh: the
// new cue fades up from 0, not from where the off fade had got to.

#[test]
#[ignore = "open bug (off fade); run with --ignored"]
fn f12_go_during_off_fade_drops_intensity_to_zero() {
    let mut show = sample_show();
    let mut s = seq(
        90,
        false,
        vec![(1.0, vec![line(fx(&[1]), values(Attribute::Dimmer, 1.0))])],
    );
    s.off_fade = 4.0;
    s.cues[0].fade = 2.0;
    show.sequences.push(s);
    let mut st = EngineState::default();
    st.go(&show, 90, 0.0).unwrap();
    st.off(&show, 90, 10.0);
    let before = val(&show, &st, 12.0, 1, Attribute::Dimmer);
    st.go(&show, 90, 12.0).unwrap();
    let after = val(&show, &st, 12.02, 1, Attribute::Dimmer);
    assert!(
        after >= before - 0.05,
        "off fade was at {before:.2}; Go dropped it to {after:.2} and fades up from there"
    );
}

// Guard: Cue Only over a tracked phaser brings the phaser back in the
// next cue (written back as the same line, holding only that key).
#[test]
fn g1_cue_only_static_over_a_phaser_gives_the_phaser_back_next_cue() {
    let mut show = sample_show();
    show.sequences.push(seq(
        90,
        true,
        vec![
            (1.0, vec![line(fx(&[31, 32]), phaser(pan_wave(909)))]),
            (2.0, vec![line(fx(&[31]), values(Attribute::Tilt, 0.4))]),
            (3.0, vec![line(fx(&[31]), values(Attribute::Tilt, 0.6))]),
        ],
    ));
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
    pult_core::state::store_cue(
        &mut show,
        &st,
        90,
        Some(2.0),
        None,
        None,
        pult_core::edit::StoreMode::Merge,
        true,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    show.refresh_cooked();
    let mut st = EngineState::default();
    st.goto(&show, 90, 1, 0.0).unwrap();
    let (lo, hi) = span(&show, &st, 1.0, 31, Attribute::Pan);
    assert!(
        (lo - 0.3).abs() < 1e-3 && (hi - 0.3).abs() < 1e-3,
        "cue 2: Pan 0.3, got {lo}..{hi}"
    );
    let (lo, hi) = span(&show, &st, 1.0, 32, Attribute::Pan);
    assert!(hi - lo > 0.5, "cue 2: fixture 32 keeps the phaser");
    st.goto(&show, 90, 2, 10.0).unwrap();
    for f in [31, 32] {
        let (lo, hi) = span(&show, &st, 11.0, f, Attribute::Pan);
        assert!(
            hi - lo > 0.5,
            "cue 3: fixture {f} runs the phaser again, got {lo}..{hi}"
        );
    }
    let cue3 = &show.sequence(90).unwrap().cues[2];
    assert!(cue3.lines.len() <= 3, "cue 3 lines: {:#?}", cue3.lines);
}

// ---------------------------------------------------------- 5 / 8 ----
// The last call wins in the programmer: more of the same rule.

/// What Store Cue makes of the programmer.
fn stored(show: &Show, st: &EngineState) -> (Show, EngineState) {
    let mut show = show.clone();
    pult_core::state::store_cue(
        &mut show,
        st,
        90,
        Some(1.0),
        None,
        None,
        pult_core::edit::StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    show.refresh_cooked();
    let mut run = EngineState::default();
    run.go(&show, 90, 0.0).unwrap();
    (show, run)
}

#[test]
fn f5b_a_preset_replaces_only_its_own_attributes_and_fixtures() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31, 32]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.7).unwrap();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.apply_preset(&show, 1).unwrap(); // Full on 31 only
    assert_eq!(val(&show, &st, 1.0, 31, Attribute::Dimmer), 1.0);
    assert_eq!(val(&show, &st, 1.0, 31, Attribute::Pan), 0.7);
    assert_eq!(val(&show, &st, 1.0, 32, Attribute::Dimmer), 0.3);
    // And a hand value after the preset wins again.
    st.set_attribute(&show, Attribute::Dimmer, 0.4).unwrap();
    assert_eq!(val(&show, &st, 1.0, 31, Attribute::Dimmer), 0.4);
}

#[test]
fn f5c_the_order_holds_after_clear_active() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    st.clear_active();
    st.apply_preset(&show, 1).unwrap();
    st.clear_active();
    assert_eq!(val(&show, &st, 1.0, 1, Attribute::Dimmer), 1.0);
}

#[test]
fn f8b_store_keeps_a_phaser_called_after_a_hand_value() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
    st.apply_phaser(&show, pan_wave(0), 0.0).unwrap();
    let (lo, hi) = span(&show, &st, 1.0, 31, Attribute::Pan);
    assert!(hi - lo > 0.7, "programmer: Pan {lo}..{hi}");
    let (show, run) = stored(&show, &st);
    let (lo, hi) = span(&show, &run, 1.0, 31, Attribute::Pan);
    assert!(hi - lo > 0.7, "stored cue: Pan {lo}..{hi}");
}

/// Middle and size of what Pan does on fixture 31.
fn swing(show: &Show, st: &EngineState) -> (f32, f32) {
    let (lo, hi) = span(show, st, 1.0, 31, Attribute::Pan);
    ((lo + hi) / 2.0, hi - lo)
}

fn circle() -> Phaser {
    let mut p = Phaser::circle(0, "", 0.1);
    p.bpm = 60.0;
    p
}

fn assert_stored_as_shown(show: &Show, st: &EngineState, mid: f32) {
    let (m, size) = swing(show, st);
    assert!(
        (m - mid).abs() < 0.02 && size > 0.1,
        "programmer: {m} ±{size}"
    );
    let (show, run) = stored(show, st);
    let (m, size) = swing(&show, &run);
    assert!((m - mid).abs() < 0.02 && size > 0.1, "cue: {m} ±{size}");
}

#[test]
fn f8c_a_relative_phaser_keeps_the_hand_value_it_moves_around() {
    let show = sample_show();
    // Either order: the circle moves around the value (MA3).
    for value_first in [true, false] {
        let mut st = EngineState::default();
        st.select_fixtures(&show, fids([31]), SelectMode::Replace);
        if value_first {
            st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
        }
        st.apply_phaser(&show, circle(), 0.0).unwrap();
        if !value_first {
            st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
        }
        assert_stored_as_shown(&show, &st, 0.3);
    }
}

#[test]
fn f8d_a_relative_phaser_keeps_the_preset_it_moves_around() {
    let mut show = sample_show();
    let mut p = Preset::new(990, "Pos", pult_core::attribute::PresetKind::Position);
    p.put_fixed(&pult_core::model::Level::Shared, &Attribute::Pan, 0.3);
    show.presets.push(p);
    for preset_first in [true, false] {
        let mut st = EngineState::default();
        st.select_fixtures(&show, fids([31]), SelectMode::Replace);
        if preset_first {
            st.apply_preset(&show, 990).unwrap();
        }
        st.apply_phaser(&show, circle(), 0.0).unwrap();
        if !preset_first {
            st.apply_preset(&show, 990).unwrap();
        }
        assert_stored_as_shown(&show, &st, 0.3);
    }
}

#[test]
fn f8e_release_stops_a_phaser_called_before_it() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.apply_phaser(&show, pan_wave(0), 0.0).unwrap();
    st.release(&show, vec![Attribute::Pan]).unwrap();
    assert!(swing(&show, &st).1 < 1e-3, "programmer: Pan still moves");
    let (show, run) = stored(&show, &st);
    assert!(swing(&show, &run).1 < 1e-3, "cue: Pan still moves");
}

#[test]
fn f8f_a_static_preset_stops_a_phaser_preset_stored_per_type() {
    let mut show = sample_show();
    let ty = show.fixture(31).unwrap().fixture_type.clone();
    let mut wave = pan_wave(0);
    for s in &mut wave.steps {
        let v = std::mem::take(&mut s.values);
        s.types.insert(ty.clone(), v);
    }
    let mut p = Preset::new(990, "Sway", pult_core::attribute::PresetKind::Position);
    p.set_phaser(wave);
    show.presets.push(p);
    let mut p = Preset::new(991, "Pos", pult_core::attribute::PresetKind::Position);
    p.put_fixed(&pult_core::model::Level::Shared, &Attribute::Pan, 0.3);
    show.presets.push(p);
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.apply_preset(&show, 990).unwrap();
    assert!(swing(&show, &st).1 > 0.7, "setup");
    st.apply_preset(&show, 991).unwrap();
    let (mid, size) = swing(&show, &st);
    assert!((mid - 0.3).abs() < 1e-3 && size < 1e-3, "Pan {mid} ±{size}");
}
