//! Bad times from old or hand-edited shows are made usable, not fatal.

use pult_core::sample::sample_show;
use pult_core::*;

#[test]
fn negative_and_broken_times_become_zero() {
    let mut show = sample_show();
    let s = &mut show.sequences[0];
    s.off_fade = -1.0;
    s.cues[0].fade = -3.0;
    s.cues[0].delay = f32::NAN;
    s.cues[1].trigger = Trigger::Wait { seconds: -2.0 };
    let wave = show.phaser_presets()[0];
    show.preset_phaser_mut(wave).unwrap().bpm = f32::INFINITY;
    let fixed = show.sanitize();
    assert_eq!(fixed.len(), 5, "{fixed:?}");
    let s = &show.sequences[0];
    assert_eq!(
        (s.off_fade, s.cues[0].fade, s.cues[0].delay),
        (0.0, 0.0, 0.0)
    );
    assert_eq!(s.cues[1].trigger, Trigger::Wait { seconds: 0.0 });
    assert_eq!(show.preset_phaser_mut(wave).unwrap().bpm, 60.0);
    assert!(show.sanitize().is_empty());
    assert!(show.validate().is_empty());
}

#[test]
fn edits_cannot_store_a_negative_fade() {
    let mut show = sample_show();
    let mut cue = show.sequences[0].cues[0].clone();
    cue.fade = -5.0;
    edit::apply_all(&mut show, vec![edit::Edit::PutCue { sequence: 1, cue }]).unwrap();
    assert_eq!(show.sequences[0].cues[0].fade, 0.0);
}
