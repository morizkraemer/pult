//! Copy / Move / Rename of pool objects that every pool shares (MAtricks, appearances, shapes).
use pult_core::edit::{apply, CopyMode, Edit, Pool};
use pult_core::model::MatricksObject;
use pult_core::sample::sample_show;

fn put(show: &mut pult_core::model::Show, id: u32, name: &str, wings: u32) {
    let mut m = pult_core::matricks::Matricks::default();
    m.x.wings = wings;
    apply(
        show,
        Edit::PutMatricks {
            matricks: MatricksObject {
                id,
                name: name.into(),
                appearance: None,
                matricks: m,
            },
        },
    )
    .unwrap();
}

#[test]
fn move_and_copy_matricks() {
    let mut show = sample_show();
    put(&mut show, 3, "Wings", 2);
    put(&mut show, 6, "Four", 4);
    // A cue line that follows MAtricks 3.
    let seq = show.sequences[0].id;
    show.sequences[0].cues[0].lines[0].matricks_pool = Some(3);
    apply(
        &mut show,
        Edit::MovePoolItem {
            pool: Pool::Matricks,
            from: 3,
            to: 7,
        },
    )
    .unwrap();
    assert!(show.matricks_object(3).is_none());
    assert_eq!(show.matricks_object(7).unwrap().matricks.x.wings, 2);
    assert_eq!(
        show.sequence(seq).unwrap().cues[0].lines[0].matricks_pool,
        Some(7)
    );
    // Onto a taken slot: refused without a mode, Overwrite replaces it.
    assert!(apply(
        &mut show,
        Edit::CopyPoolItem {
            pool: Pool::Matricks,
            from: 7,
            to: 6,
            mode: CopyMode::Empty
        }
    )
    .is_err());
    apply(
        &mut show,
        Edit::CopyPoolItem {
            pool: Pool::Matricks,
            from: 7,
            to: 6,
            mode: CopyMode::Overwrite,
        },
    )
    .unwrap();
    assert_eq!(show.matricks_object(6).unwrap().matricks.x.wings, 2);
    assert_eq!(show.matricks_object(7).unwrap().matricks.x.wings, 2);
}

fn look(id: u32, name: &str) -> pult_core::appearance::Appearance {
    serde_json::from_value(serde_json::json!({ "id": id, "name": name, "color": "#ff0000ff" }))
        .unwrap()
}

/// Appearances copy, move and rename like every pool; whatever wears a moved one keeps it.
#[test]
fn move_copy_rename_appearance() {
    let mut show = sample_show();
    for a in [look(1, "Red"), look(2, "Blue")] {
        apply(&mut show, Edit::PutAppearance { appearance: a }).unwrap();
    }
    show.groups[0].appearance = Some(1);
    apply(
        &mut show,
        Edit::MovePoolItem {
            pool: Pool::Appearance,
            from: 1,
            to: 5,
        },
    )
    .unwrap();
    assert!(show.appearance(1).is_none());
    assert_eq!(show.appearance(5).unwrap().name, "Red");
    assert_eq!(show.groups[0].appearance, Some(5));
    // Copy onto a taken slot needs Overwrite (one look: no Merge).
    assert!(apply(
        &mut show,
        Edit::CopyPoolItem {
            pool: Pool::Appearance,
            from: 5,
            to: 2,
            mode: CopyMode::Empty
        }
    )
    .is_err());
    apply(
        &mut show,
        Edit::CopyPoolItem {
            pool: Pool::Appearance,
            from: 5,
            to: 2,
            mode: CopyMode::Overwrite,
        },
    )
    .unwrap();
    assert_eq!(show.appearance(2).unwrap().name, "Red");
    apply(
        &mut show,
        Edit::Rename {
            pool: Pool::Appearance,
            id: 2,
            name: "Hot".into(),
        },
    )
    .unwrap();
    assert_eq!(show.appearance(2).unwrap().name, "Hot");
    let sh = show.shapes[0].id;
    apply(
        &mut show,
        Edit::Lock {
            pool: Pool::Shape,
            id: sh,
            lock: false,
        },
    )
    .unwrap();
    apply(
        &mut show,
        Edit::Rename {
            pool: Pool::Shape,
            id: sh,
            name: "Mine".into(),
        },
    )
    .unwrap();
    assert_eq!(show.shapes[0].name, "Mine");
}

/// Moving groups onto each other (MA3 shift) leaves cooked cues up to date:
/// the lines and what they were cooked from follow together.
#[test]
fn moving_groups_keeps_cooked_cues_fresh() {
    let mut show = sample_show();
    show.refresh_cooked();
    assert!(show.refresh_cooked().is_empty());
    let a = show.groups[0].id;
    let b = show.groups[1].id;
    let spare = show.groups.iter().map(|g| g.id).max().unwrap() + 1;
    for (from, to) in [(b, spare), (a, b), (spare, a)] {
        apply(
            &mut show,
            Edit::MovePoolItem {
                pool: Pool::Group,
                from,
                to,
            },
        )
        .unwrap();
    }
    assert!(
        show.refresh_cooked().is_empty(),
        "no cue should be stale after a move"
    );
}
