//! MA3 cooked cue lines: playback plays what a recipe was cooked into;
//! ingredient changes are reported instead of silently changing cues.

use pult_core::cook::StaleReason;
use pult_core::edit::{apply_all, CueRef, Edit};
use pult_core::sample::sample_show;
use pult_core::*;

fn dmx(show: &Show, seq: SequenceId, cue: usize, addr: usize) -> u8 {
    let mut st = EngineState::default();
    st.go(show, seq, 0.0).unwrap();
    for _ in 1..cue {
        st.go(show, seq, 0.0).unwrap();
    }
    render(show, &st, 100.0).universes[&1][addr - 1]
}

fn edit(show: &mut Show, e: Edit) {
    apply_all(show, vec![e]).unwrap();
}

// Sample show: group 1 = RGB 11-14 (R at 11, 14, 17, 20), group 3 =
// Washes 21-22 (Dimmer R G B W at 31-35, 36-40). Sequence 1 cue 1: All
// Full, group 1 Red, group 3 White.
const RGB4_R: usize = 20;
const RGB1_R: usize = 11;
const RGB1_G: usize = 12;
const WASH1_DIM: usize = 31;
const WASH1_W: usize = 35;

fn cooked() -> Show {
    let mut show = sample_show();
    assert!(show.refresh_cooked().is_empty());
    show
}

#[test]
fn old_shows_cook_to_what_they_played() {
    let raw = sample_show();
    let show = cooked();
    for c in 1..=3 {
        let a = {
            let mut st = EngineState::default();
            for _ in 0..c {
                st.go(&raw, 1, 0.0).unwrap();
            }
            render(&raw, &st, 100.0).universes
        };
        let b = {
            let mut st = EngineState::default();
            for _ in 0..c {
                st.go(&show, 1, 0.0).unwrap();
            }
            render(&show, &st, 100.0).universes
        };
        assert_eq!(a, b, "cue {c}");
    }
    assert!(show.sequences[0].cues[0]
        .lines
        .iter()
        .all(|l| l.cooked.is_some()));
}

#[test]
fn group_change_is_reported_and_the_cue_keeps_its_fixtures() {
    let mut show = cooked();
    assert_eq!(dmx(&show, 1, 1, RGB4_R), 255);
    let mut g = show.group(1).unwrap().clone();
    g.fixtures.retain(|f| *f != fid(14));
    edit(&mut show, Edit::PutGroup { group: g });
    let stale = show.refresh_cooked();
    assert_eq!(stale.len(), 3, "every cue using group 1: {stale:?}");
    assert_eq!((stale[0].sequence, stale[0].number), (1, 1.0));
    assert_eq!(stale[0].reasons, vec![StaleReason::Fixtures]);
    assert_eq!(stale[0].groups, vec![1]);
    // Kept: still red, as cooked.
    assert_eq!(dmx(&show, 1, 1, RGB4_R), 255);
    // Update only cue 1.
    edit(
        &mut show,
        Edit::UpdateCooked {
            cues: Some(vec![CueRef {
                sequence: 1,
                number: 1.0,
            }]),
        },
    );
    assert_eq!(dmx(&show, 1, 1, RGB4_R), 0);
    let stale = show.refresh_cooked();
    assert_eq!(stale.len(), 2);
    assert_eq!((stale[0].sequence, stale[0].number), (1, 2.0));
}

#[test]
fn preset_values_stay_linked_without_asking() {
    let mut show = cooked();
    let mut p = show.preset(2).unwrap().clone();
    p.put_fixed(&Level::Shared, &Attribute::ColorR, 0.5);
    edit(&mut show, Edit::PutPreset { preset: p });
    assert!(show.refresh_cooked().is_empty());
    assert_eq!(dmx(&show, 1, 1, RGB1_R), 128);
}

#[test]
fn preset_attributes_added_or_removed_are_reported() {
    let mut show = cooked();
    assert_eq!(dmx(&show, 1, 1, WASH1_W), 255);
    // White loses W: the cue keeps the W it was cooked with.
    let mut p = show.preset(4).unwrap().clone();
    p.remove_fixed(&Level::Shared, &Attribute::ColorW);
    edit(&mut show, Edit::PutPreset { preset: p.clone() });
    let stale = show.refresh_cooked();
    assert!(stale
        .iter()
        .all(|s| s.reasons == vec![StaleReason::PresetKeys]));
    assert_eq!(stale[0].presets, vec![4]);
    assert_eq!(dmx(&show, 1, 1, WASH1_W), 255);
    show.update_cooked(None);
    assert_eq!(dmx(&show, 1, 1, WASH1_W), 0);

    // White gains a dimmer: not played until updated.
    p.put_fixed(&Level::Shared, &Attribute::Dimmer, 0.2);
    edit(&mut show, Edit::PutPreset { preset: p });
    assert!(!show.refresh_cooked().is_empty());
    assert_eq!(dmx(&show, 1, 1, WASH1_DIM), 255);
    show.update_cooked(None);
    assert_eq!(dmx(&show, 1, 1, WASH1_DIM), 51);
}

#[test]
fn editing_the_line_itself_cooks_it_again() {
    let mut show = cooked();
    show.sequences[0].cues[0].lines[1].target = Target::Group(3);
    // Before the refresh it already plays its new recipe.
    assert_eq!(dmx(&show, 1, 1, RGB1_R), 0);
    assert!(show.refresh_cooked().is_empty());
    assert_eq!(dmx(&show, 1, 1, RGB1_R), 0);
    let c = show.sequences[0].cues[0].lines[1].cooked.as_ref().unwrap();
    assert_eq!(c.fixtures, fids([21, 22]));
}

#[test]
fn deleted_fixtures_drop_out_without_asking() {
    let mut show = cooked();
    edit(&mut show, Edit::DeleteFixtures { ids: fids([14]) });
    assert!(show.refresh_cooked().is_empty());
    let c = show.sequences[0].cues[0].lines[1].cooked.as_ref().unwrap();
    assert!(!c.fixtures.contains(&fid(14)));
}

#[test]
fn taking_one_key_out_keeps_the_rest_linked() {
    let mut show = cooked();
    let keys = [(fid(11), Attribute::ColorR)].into_iter().collect();
    let mut lines = show.sequences[0].cues[0].lines.clone();
    pult_core::tracking::strip_keys(&show, &mut lines, &keys);
    show.sequences[0].cues[0].lines = lines;
    let l = &show.sequences[0].cues[0].lines[1];
    assert_eq!(l.content, LineContent::Preset(2), "still linked");
    assert!(show.refresh_cooked().is_empty());
    assert_eq!(dmx(&show, 1, 1, RGB1_R), 0, "taken out");
    // The rest follows the preset.
    let mut p = show.preset(2).unwrap().clone();
    p.put_fixed(&Level::Shared, &Attribute::ColorG, 1.0);
    edit(&mut show, Edit::PutPreset { preset: p });
    assert_eq!(dmx(&show, 1, 1, RGB1_G), 255);
    assert_eq!(dmx(&show, 1, 1, RGB4_R), 255);
}

#[test]
fn renumbering_moves_cooked_fixtures() {
    let mut show = cooked();
    let line = &mut show.sequences[0].cues[0].lines[1];
    line.renumber(&|f: &mut FixtureId| {
        if f.fixture == 14 {
            *f = fid(15);
        }
    });
    assert!(line.cooked.as_ref().unwrap().fixtures.contains(&fid(15)));
}
