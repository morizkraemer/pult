// The phaser being edited, shared by the phaser editor window(s) and the
// encoder bar's Phaser layer. Changes show at once (local copy) and go to the
// engine as put_phaser at most every 80 ms; the engine counts a run of puts
// on one phaser as one Oops step.

import { engine } from './engine.svelte';
import type { Phaser } from './types';

const SEND_MS = 80;
const HOLD_MS = 700;

class PhaserEdit {
  /** Chosen phaser id; null = follow the programmer's last phaser, else the first one. */
  chosen = $state<number | null>(null);
  #local = $state<Phaser | null>(null);
  #sendTimer: ReturnType<typeof setTimeout> | null = null;
  #holdTimer: ReturnType<typeof setTimeout> | null = null;

  get id(): number | null {
    const show = engine.show;
    if (!show) return null;
    if (this.chosen !== null && show.phasers.some((p) => p.id === this.chosen)) return this.chosen;
    const lines = engine.snap?.state.programmer.lines ?? [];
    for (let i = lines.length - 1; i >= 0; i--) {
      const c = lines[i].content;
      if ('phaser' in c && show.phasers.some((p) => p.id === c.phaser)) return c.phaser;
    }
    return show.phasers[0]?.id ?? null;
  }

  /** The phaser as the editor shows it: local edits first, then the engine's. */
  get phaser(): Phaser | null {
    const id = this.id;
    if (id === null) return null;
    if (this.#local?.id === id) return this.#local;
    return engine.show?.phasers.find((p) => p.id === id) ?? null;
  }

  /** Changes the edited phaser through `fn` (on a copy). */
  update(fn: (p: Phaser) => void) {
    const cur = this.phaser;
    if (!cur) return;
    const next = structuredClone($state.snapshot(cur)) as Phaser;
    fn(next);
    this.#local = next;
    if (!this.#sendTimer) this.#sendTimer = setTimeout(() => this.flush(), SEND_MS);
  }

  /** Sends the pending change now. */
  flush() {
    if (this.#sendTimer) clearTimeout(this.#sendTimer);
    this.#sendTimer = null;
    const p = this.#local;
    if (!p) return;
    engine.send({ cmd: 'edit', op: 'put_phaser', phaser: $state.snapshot(p) }).catch((e) => console.warn('put_phaser', e.message));
    // Keep showing the local copy until the engine's show has caught up.
    if (this.#holdTimer) clearTimeout(this.#holdTimer);
    this.#holdTimer = setTimeout(() => { if (!this.#sendTimer) this.#local = null; }, HOLD_MS);
  }

  /** Makes a new phaser and edits it. */
  async create(p: Phaser) {
    await engine.send({ cmd: 'edit', op: 'put_phaser', phaser: p });
    this.chosen = p.id;
  }
}

export const phaserEdit = new PhaserEdit();
