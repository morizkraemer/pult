//! Copy / Move of MAtricks pool objects, like the other pools.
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
