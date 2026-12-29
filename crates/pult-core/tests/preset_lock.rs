//! MA3 Lock on presets: a locked preset can be called, not changed.

use pult_core::edit::{apply, CopyMode, Edit, Pool, StoreMode};
use pult_core::into::{copy_into, IntoMode, IntoPool};
use pult_core::sample::sample_show;
use pult_core::state::{store_preset, update_preset, EngineState};
use pult_core::*;

fn lock(show: &mut Show, id: u32, lock: bool) {
    let pool = Pool::Preset;
    apply(show, Edit::Lock { pool, id, lock }).unwrap();
}

#[test]
fn a_locked_preset_refuses_every_change_until_it_is_unlocked() {
    let mut show = sample_show();
    let p = show.presets[0].clone();
    let other = show
        .presets
        .iter()
        .find(|x| x.kind == p.kind && x.id != p.id)
        .unwrap()
        .clone();
    let id = p.id;
    lock(&mut show, id, true);
    let before = show.clone();

    let mut renamed = p.clone();
    renamed.name = "New".into();
    let edits = [
        Edit::PutPreset { preset: renamed },
        Edit::DeletePreset { id, force: true },
        Edit::Rename {
            pool: Pool::Preset,
            id,
            name: "New".into(),
        },
        Edit::MovePoolItem {
            pool: Pool::Preset,
            from: id,
            to: 90,
        },
        Edit::CopyPoolItem {
            pool: Pool::Preset,
            from: other.id,
            to: p.pool_number(),
            mode: CopyMode::Overwrite,
        },
    ];
    for e in edits {
        let err = apply(&mut show, e).unwrap_err().to_string();
        assert!(err.contains("is locked"), "{err}");
    }
    assert!(copy_into(&mut show, IntoPool::Preset, other.id, id, IntoMode::Merge).is_err());

    let mut st = EngineState::default();
    st.apply_preset(&show, id).ok();
    let r = PresetRef::Id(id);
    for mode in [StoreMode::Merge, StoreMode::Overwrite, StoreMode::Remove] {
        let err = store_preset(&mut show, &st, &r, None, None, None, Some(mode)).unwrap_err();
        assert!(err.to_string().contains("is locked"), "{err}");
    }
    assert!(update_preset(&mut show, &st, &r).is_err());
    assert_eq!(show, before);

    // Kept in the show file; a copy starts unlocked; unlocked it changes.
    let file = serde_json::to_string(&show).unwrap();
    let read: Show = serde_json::from_str(&file).unwrap();
    assert!(read.preset(id).unwrap().lock);
    let copy = Edit::CopyPoolItem {
        pool: Pool::Preset,
        from: id,
        to: 90,
        mode: CopyMode::Empty,
    };
    apply(&mut show, copy).unwrap();
    assert!(!show.preset_at(p.kind.pool(), 90).unwrap().lock);
    lock(&mut show, id, false);
    apply(&mut show, Edit::DeletePreset { id, force: true }).unwrap();
}
