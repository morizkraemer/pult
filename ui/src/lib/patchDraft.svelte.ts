// The Patch draft, shared by the Patch view and the command line
// (`Fixture 301 Patch 1.15` stages here, as on the v4 Patch board). While
// nothing is edited the draft mirrors the show; Apply in Patch sends it.

import { engine } from './engine.svelte';
import { footprint, toDraft, type DraftFixture } from './patch';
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

  /** Patches fixtures back to back from an address (null = unpatch). Returns how many changed. */
  stagePatch(ids: number[], at: { universe: number; address: number } | null): number {
    this.begin();
    const types = engine.show?.fixture_types ?? [];
    let a = at?.address ?? 0;
    let n = 0;
    for (const id of ids) {
      const f = this.draft.find((x) => x.id === id);
      if (!f) continue;
      f.patch = at ? { universe: at.universe, address: a } : null;
      a += Math.max(1, footprint(types, f));
      n++;
    }
    return n;
  }
}

export const patchDraft = new PatchDraft();
