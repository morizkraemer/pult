// The Patch draft, shared by the Patch view and the command line
// (`Fixture 301 Patch 1.15` stages here, as on the v4 Patch board). While
// nothing is edited the draft mirrors the show; Apply in Patch sends it.

import { engine } from './engine.svelte';
import { backToBack, footprint, toDraft, type DraftFixture } from './patch';
import type { Fixture } from './types';

class PatchDraft {
  draft = $state<DraftFixture[]>([]);
  edited = $state(false);

  /** Mirror the show (called by Patch while nothing is staged). */
  follow(live: Fixture[]) {
    if (!this.edited) this.draft = toDraft(live);
  }

  /** Starts editing from the live show if nothing is staged yet. */
  begin() {
    if (!this.edited) this.draft = toDraft($state.snapshot(engine.show?.fixtures ?? []) as Fixture[]);
    this.edited = true;
  }

  /** Fixtures were placed in the 3D window: staged edits keep the new places instead of undoing them on Apply. */
  placed(places: { fixture: number; position: [number, number, number] | null; rotation: [number, number, number] | null }[]) {
    if (!this.edited) return;
    for (const p of places) {
      const f = this.draft.find((x) => (x.from ?? x.id) === p.fixture);
      if (!f) continue;
      if (p.position) f.position = p.position; else delete f.position;
      if (p.rotation?.some((v) => v)) f.rotation = p.rotation; else delete f.rotation;
    }
  }

  /** Patches fixtures back to back from an address (null = unpatch); a
   *  fixture that does not fit in the rest of a universe starts at 1 of the
   *  next one (same as the engine's add_fixtures). Returns how many changed. */
  stagePatch(ids: number[], at: { universe: number; address: number } | null): number {
    this.begin();
    const types = engine.show?.fixture_types ?? [];
    const fx = ids.map((id) => this.draft.find((x) => x.id === id)).filter((f) => !!f);
    const at2 = at ? backToBack(at, fx.map((f) => footprint(types, f))) : [];
    fx.forEach((f, i) => (f.patch = at ? at2[i] : null));
    const n = fx.length;
    return n;
  }
}

export const patchDraft = new PatchDraft();
