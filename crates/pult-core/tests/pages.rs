//! MA3 executor pages: Page change, Fix, page pool edits, and controllers
//! following the page.

use pult_core::edit::{apply, Edit};
use pult_core::input::{Binding, Control, InputEvent, InputMode, InputRuntime, InputTarget};
use pult_core::sample;

/// The sample show with its executors on slots 1-10 (they sit on the
/// Faders surface, 101-110, since surfaces): these tests are about pages,
/// not numbering.
fn sample_show() -> Show {
    let mut s = sample::sample_show();
    for e in &mut s.executors {
        e.slot -= 100;
    }
    s
}
use pult_core::*;

fn edit(show: &mut Show, json: &str) -> Result<serde_json::Value, edit::EditError> {
    let e: Edit = serde_json::from_str(json).unwrap();
    apply(show, e)
}

fn bind(number: u8, target: InputTarget) -> Binding {
    Binding {
        touch: None,
        device: "pad".into(),
        control: Control::Note { channel: 1, number },
        target,
        mode: InputMode::Auto,
        feedback: Some(true),
        name: None,
        surface: None,
        color: None,
        range: None,
        ring: None,
        alt: None,
    }
}

fn note(n: u8, on: bool) -> InputEvent {
    InputEvent::from_midi("pad", &[0x90, n, if on { 127 } else { 0 }]).unwrap()
}

#[test]
fn running_sequences_survive_a_page_change() {
    let show = sample_show();
    let mut st = EngineState::default();
    let e1 = st.executor_at(&show, None, 1).unwrap();
    st.set_fader(&show, e1, 0.7, 0.0).unwrap();
    let seq = EngineState::executor_sequence(&show, e1).unwrap();
    st.go(&show, seq, 0.0).unwrap();
    st.set_page(2);
    // Slot 1 now reaches page 2's executor; page 1's keeps running at its level.
    assert_ne!(st.executor_at(&show, None, 1).unwrap(), e1);
    assert!(st.playbacks.contains_key(&seq));
    assert_eq!(st.fader(e1), 0.7);
    st.set_page(1);
    assert_eq!(st.executor_at(&show, None, 1).unwrap(), e1);
}

#[test]
fn page_is_clamped() {
    let mut st = EngineState::default();
    st.set_page(0);
    assert_eq!(st.page, 1);
    st.set_page(u16::MAX);
    assert_eq!(st.page, MAX_PAGE);
}

#[test]
fn fixed_executor_shows_on_every_page() {
    let mut show = sample_show();
    let st = EngineState {
        page: 5,
        ..Default::default()
    };
    assert!(st.executor_at(&show, None, 2).is_err());
    edit(&mut show, r#"{"op":"fix_executor","page":1,"slot":2}"#).unwrap();
    let id = show.executor_at(1, 2).unwrap().id;
    assert_eq!(st.executor_at(&show, None, 2).unwrap(), id);
    // It covers page 2's own executor at that slot too.
    edit(
        &mut show,
        r#"{"op":"fix_executor","page":1,"slot":1,"on":true}"#,
    )
    .unwrap();
    let fixed = show.executor_at(1, 1).unwrap().id;
    assert_eq!(show.visible_executor(2, 1).unwrap().id, fixed);
    // Toggle off: page 2 shows its own again.
    let r = edit(&mut show, r#"{"op":"fix_executor","page":1,"slot":1}"#).unwrap();
    assert_eq!(r["fixed"], false);
    assert_eq!(show.visible_executor(2, 1).unwrap().page, 2);
    // Re-assigning a fixed slot keeps it fixed.
    edit(
        &mut show,
        r#"{"op":"assign","page":1,"slot":2,"assignment":{"sequence":3}}"#,
    )
    .unwrap();
    assert!(show.executor_at(1, 2).unwrap().fixed);
    assert!(show.validate().is_empty(), "{:?}", show.validate());
}

#[test]
fn page_pool_label_copy_move_delete() {
    let mut show = sample_show();
    edit(&mut show, r#"{"op":"label_page","page":1,"name":"Band"}"#).unwrap();
    assert_eq!(show.page_name(1), Some("Band"));
    assert_eq!(show.page_by_name("band"), Some(1));
    // Names are unique.
    assert!(edit(&mut show, r#"{"op":"label_page","page":3,"name":"BAND"}"#).is_err());
    assert!(edit(&mut show, r#"{"op":"label_page","page":0,"name":"x"}"#).is_err());

    let on_1 = show.executors.iter().filter(|e| e.page == 1).count();
    edit(&mut show, r#"{"op":"copy_page","from":1,"to":3}"#).unwrap();
    assert_eq!(show.executors.iter().filter(|e| e.page == 3).count(), on_1);
    assert_eq!(show.page_name(3), Some("Band"));
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    // Copy onto a page with executors is refused.
    assert!(edit(&mut show, r#"{"op":"copy_page","from":1,"to":2}"#).is_err());

    edit(&mut show, r#"{"op":"label_page","page":3,"name":"Encore"}"#).unwrap();
    edit(&mut show, r#"{"op":"move_page","from":3,"to":7}"#).unwrap();
    assert!(show.executors.iter().all(|e| e.page != 3));
    assert_eq!(show.page_name(7), Some("Encore"));
    assert_eq!(show.page_name(3), None);

    edit(&mut show, r#"{"op":"delete_page","page":7}"#).unwrap();
    assert!(show.executors.iter().all(|e| e.page != 7));
    assert_eq!(show.page_name(7), None);
    assert!(edit(&mut show, r#"{"op":"delete_page","page":7}"#).is_err());
    assert!(show.validate().is_empty(), "{:?}", show.validate());
}

#[test]
fn deleting_a_page_keeps_speed_master_links() {
    // MA3: speed masters live in the Masters pool, not on executors.
    let mut show = sample_show();
    let master = show
        .executors
        .iter()
        .find(|e| e.assignment == Assignment::SpeedMaster(1))
        .unwrap()
        .clone();
    let wave = show.phaser_presets()[0];
    show.preset_phaser_mut(wave).unwrap().speed_master = Some(1);
    edit(
        &mut show,
        &format!(r#"{{"op":"delete_page","page":{}}}"#, master.page),
    )
    .unwrap();
    assert_eq!(show.preset_phaser_mut(wave).unwrap().speed_master, Some(1));
    assert!(show.validate().is_empty(), "{:?}", show.validate());
}

#[test]
fn held_key_releases_on_the_executor_it_pressed() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    let e1 = st.executor_at(&show, None, 1).unwrap();
    let seq = EngineState::executor_sequence(&show, e1).unwrap();
    show.executors.iter_mut().find(|e| e.id == e1).unwrap().keys = vec![KeyFunction::Flash];
    let b = vec![bind(
        10,
        InputTarget::ExecutorKey {
            slot: 1,
            key: 0,
            page: None,
        },
    )];
    let mut rt = InputRuntime::default();
    rt.event(&show, &b, &mut st, &note(10, true), 0.0);
    assert!(st.playbacks.get(&seq).is_some_and(|p| p.flash));
    st.set_page(2);
    rt.event(&show, &b, &mut st, &note(10, false), 0.1);
    // Page 1's flash let go, even though slot 1 now shows page 2.
    assert!(!st.playbacks.get(&seq).is_some_and(|p| p.flash));
}

#[test]
fn page_keys_and_their_leds() {
    let show = sample_show();
    let mut st = EngineState::default();
    let b = vec![
        bind(1, InputTarget::Page { page: 2 }),
        bind(2, InputTarget::PageNext),
        bind(3, InputTarget::PagePrev),
    ];
    let mut rt = InputRuntime::default();
    rt.event(&show, &b, &mut st, &note(1, true), 0.0);
    assert_eq!(st.page, 2);
    let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
    // Page 2's key is lit.
    assert!(fb.iter().any(|f| f.midi == vec![0x90, 1, 127]));
    rt.event(&show, &b, &mut st, &note(1, false), 0.0);
    rt.event(&show, &b, &mut st, &note(2, true), 0.0);
    assert_eq!(st.page, 3);
    let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
    assert!(fb.iter().any(|f| f.midi == vec![0x90, 1, 0]));
    rt.event(&show, &b, &mut st, &note(3, true), 0.0);
    rt.event(&show, &b, &mut st, &note(3, false), 0.0);
    rt.event(&show, &b, &mut st, &note(3, true), 0.0);
    rt.event(&show, &b, &mut st, &note(3, false), 0.0);
    rt.event(&show, &b, &mut st, &note(3, true), 0.0);
    assert_eq!(st.page, 1);
}

#[test]
fn motor_faders_follow_the_page() {
    let show = sample_show();
    let mut st = EngineState::default();
    let e1 = st.executor_at(&show, None, 1).unwrap();
    st.set_fader(&show, e1, 1.0, 0.0).unwrap();
    // A CC fader with feedback forced on: echo = motor fader / LED ring.
    let b = vec![Binding {
        touch: None,
        device: "pad".into(),
        control: Control::Cc {
            channel: 1,
            number: 7,
        },
        target: InputTarget::ExecutorFader {
            slot: 1,
            page: None,
        },
        mode: InputMode::Auto,
        feedback: Some(true),
        name: None,
        surface: None,
        color: None,
        range: None,
        ring: None,
        alt: None,
    }];
    let mut rt = InputRuntime::default();
    let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
    assert_eq!(fb[0].midi, vec![0xb0, 7, 127]);
    st.set_page(2);
    let e21 = st.executor_at(&show, None, 1).unwrap();
    st.set_fader(&show, e21, 0.3, 0.0).unwrap();
    let (_, fb) = rt.tick(&show, &b, &st, 0.02, &|_| true);
    let want = (st.fader(e21) * 127.0).round() as u8;
    assert_eq!(fb[0].midi, vec![0xb0, 7, want]);
}

#[test]
fn one_sequence_on_two_pages_shares_its_master_level() {
    let mut show = sample_show();
    edit(
        &mut show,
        r#"{"op":"assign","page":4,"slot":1,"assignment":{"sequence":1}}"#,
    )
    .unwrap();
    let mut st = EngineState::default();
    let p1 = show.executor_at(1, 1).unwrap().id;
    let p4 = show.executor_at(4, 1).unwrap().id;
    assert_eq!(
        show.executor(p1).unwrap().assignment,
        Assignment::Sequence(1)
    );
    st.set_fader(&show, p1, 0.4, 0.0).unwrap();
    assert_eq!(st.fader(p4), 0.4);
    st.go(&show, 1, 0.0).unwrap();
    st.set_page(4);
    st.set_fader(&show, p4, 0.7, 0.0).unwrap();
    assert_eq!(st.fader(p1), 0.7);
    // Go on either handle runs the same playback.
    assert_eq!(EngineState::executor_sequence(&show, p4).unwrap(), 1);
    assert_eq!(st.playbacks.len(), 1);
}

#[test]
fn executors_have_one_key_and_switch_with_the_page() {
    let mut show = sample_show();
    let seq = show.sequences[0].id;
    let r = edit(
        &mut show,
        &format!(r#"{{"op":"assign","page":2,"slot":101,"assignment":{{"sequence":{seq}}}}}"#),
    )
    .unwrap();
    let id = r["executor"].as_u64().unwrap() as ExecutorId;
    let e = show.executor(id).unwrap();
    assert_eq!(e.keys, vec![KeyFunction::Toggle]);
    // More keys are cut to the first one.
    edit(
        &mut show,
        r#"{"op":"executor_keys","page":2,"slot":101,"keys":["flash","go"]}"#,
    )
    .unwrap();
    assert_eq!(show.executor(id).unwrap().keys, vec![KeyFunction::Flash]);
    edit(
        &mut show,
        r#"{"op":"executor_keys","page":2,"slot":101,"keys":["toggle"]}"#,
    )
    .unwrap();

    let mut st = EngineState {
        page: 2,
        ..Default::default()
    };
    assert_eq!(st.executor_at(&show, None, 101).ok(), Some(id));
    st.executor_key(&show, id, 0, true, 0.0).unwrap();
    st.executor_key(&show, id, 0, false, 0.1).unwrap();
    assert!(st.playbacks.contains_key(&seq));
    // Page 1 has nothing at 101; the sequence keeps running.
    st.set_page(1);
    assert!(st.executor_at(&show, None, 101).is_err());
    assert!(st.playbacks.contains_key(&seq));
    // Every executor starts with one Toggle key.
    edit(
        &mut show,
        &format!(r#"{{"op":"assign","page":2,"slot":3,"assignment":{{"sequence":{seq}}}}}"#),
    )
    .unwrap();
    assert_eq!(show.executor_at(2, 3).unwrap().keys, default_keys());
}

#[test]
fn button_executor_key_binding_follows_the_page() {
    let mut show = sample_show();
    let seq = show.sequences[0].id;
    edit(
        &mut show,
        &format!(r#"{{"op":"assign","page":3,"slot":104,"assignment":{{"sequence":{seq}}}}}"#),
    )
    .unwrap();
    let b = vec![bind(
        40,
        InputTarget::ExecutorKey {
            page: None,
            slot: 104,
            key: 0,
        },
    )];
    let mut rt = InputRuntime::default();
    let mut st = EngineState::default();
    // Page 1: nothing on 104.
    for on in [true, false] {
        rt.event(&show, &b, &mut st, &note(40, on), 0.0);
    }
    assert!(!st.playbacks.contains_key(&seq));
    st.set_page(3);
    for on in [true, false] {
        rt.event(&show, &b, &mut st, &note(40, on), 0.0);
    }
    assert!(st.playbacks.contains_key(&seq));
}
