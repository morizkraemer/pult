//! The per-cue render cache must give the same output as a fresh render.

use pult_core::render::SharedCache;
use pult_core::sample::sample_show;
use pult_core::*;

fn same(show: &Show, st: &EngineState, cache: &SharedCache, t: f64, rev: u64) {
    let cached = render_cached(show, st, t, &mut cache.lock(), rev);
    let fresh = render(show, st, t);
    assert_eq!(cached.fixtures, fresh.fixtures, "t={t}");
    assert_eq!(cached.universes, fresh.universes, "t={t}");
}

#[test]
fn cached_render_matches_fresh_render() {
    for tracking in [false, true] {
        let mut show = sample_show();
        for s in &mut show.sequences {
            s.tracking = tracking;
        }
        let cache = SharedCache::default();
        let mut st = EngineState {
            render_cache: Some(cache.clone()),
            ..Default::default()
        };
        let mut t = 0.0;
        // Step through every cue twice (wrap), checking mid-fade and after.
        for _ in 0..7 {
            for seq in [1, 2] {
                st.go(&show, seq, t).unwrap();
            }
            for dt in [0.0, 0.4, 0.9, 3.0] {
                st.tick(&show, t + dt);
                same(&show, &st, &cache, t + dt, 1);
            }
            t += 3.0;
        }
        // Back through the list: the cache has no previous cue entry
        // for some of these.
        cache.invalidate();
        for _ in 0..4 {
            st.back(&show, 1, t).unwrap();
            st.tick(&show, t + 0.5);
            same(&show, &st, &cache, t + 0.5, 1);
            t += 3.0;
        }
    }
}

#[test]
fn a_new_revision_drops_old_cue_values() {
    let mut show = sample_show();
    let cache = SharedCache::default();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    same(&show, &st, &cache, 10.0, 1);
    // Change cue 1 without telling the cache: it would show old values.
    // A new revision number makes it resolve again.
    let seq = show.sequences.iter_mut().find(|s| s.id == 1).unwrap();
    seq.cues[0].lines.clear();
    same(&show, &st, &cache, 10.0, 2);
}
