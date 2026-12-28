// The shape being edited (MA3 Shape editor), shared by the Shape editor
// windows and the Shapes pool. Edits show at once (local copy) and go to
// the engine as put_shape at most every 80 ms; the engine moves every
// phaser linked to the shape.

import { engine } from './engine.svelte';
import { phaserEdit } from './phaserEdit.svelte';
import { CURVES, shapeOf } from './shapes';
import type { Shape, StepField } from './types';

const SEND_MS = 80;
const HOLD_MS = 700;

class ShapeEdit {
  /** Shape picked on purpose (pool, Edit Shape n); null = the edited phaser's shape, else the first. */
  chosen = $state<number | null>(null);
  /** Selected step. */
  step = $state(0);
  /** MA3 Link steps (2-step shapes): editing one step edits the other the same way. */
  link = $state(false);
  #local = $state<Shape | null>(null);
  /** The shape as it was when it was picked (MA3 Revert). */
  #revert: Shape | null = null;
  #revertId: number | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #hold: ReturnType<typeof setTimeout> | null = null;

  readonly id: number | null = $derived.by(() => {
    const list = engine.show?.shapes ?? [];
    if (this.chosen !== null && list.some((s) => s.id === this.chosen)) return this.chosen;
    const ph = phaserEdit.phaser?.shape;
    if (ph != null && list.some((s) => s.id === ph)) return ph;
    return list[0]?.id ?? null;
  });
  readonly shape: Shape | null = $derived.by(() => {
    const id = this.id;
    if (id === null) return null;
    if (this.#local && this.#local.id === id) return this.#local;
    return shapeOf(engine.show, id) ?? null;
  });
  readonly sel: number = $derived.by(() => Math.max(0, Math.min(this.step, (this.shape?.steps.length ?? 1) - 1)));

  /** MA3 Lock / Unlock. */
  setLock(lock: boolean) { if (this.id !== null) engine.send({ cmd: 'edit', op: 'lock', pool: 'shape', id: this.id, lock }).catch((e) => console.warn('lock', e.message)); }

  choose(id: number) { this.chosen = id; this.step = 0; }
  cycle(dir: number) {
    const list = (engine.show?.shapes ?? []).map((s) => s.id);
    if (!list.length) return;
    const at = this.id === null ? -1 : list.indexOf(this.id);
    this.choose(list[(at + dir + list.length) % list.length]);
  }

  update(fn: (s: Shape) => void) {
    const cur = this.shape;
    if (!cur || cur.lock) return;
    if (this.#revertId !== cur.id) { this.#revert = structuredClone($state.snapshot(cur)) as Shape; this.#revertId = cur.id; }
    const next = structuredClone($state.snapshot(cur)) as Shape;
    fn(next);
    this.#local = next;
    if (!this.#timer) this.#timer = setTimeout(() => this.flush(), SEND_MS);
  }
  flush() {
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = null;
    const l = this.#local;
    if (!l) return;
    engine.send({ cmd: 'edit', op: 'put_shape', shape: $state.snapshot(l) }).catch((e) => console.warn('put_shape', e.message));
    if (this.#hold) clearTimeout(this.#hold);
    this.#hold = setTimeout(() => { if (!this.#timer) this.#local = null; }, HOLD_MS);
  }
  /** MA3 Revert: the shape as it was before this run of edits. */
  revert() {
    const r = this.#revert;
    if (!r || r.id !== this.id) return;
    this.#local = structuredClone(r);
    this.flush();
  }

  /** Steps a change to step `i` lands on (with Link steps: all of them). */
  #targets(s: Shape, i: number) { return this.link ? s.steps.map((_, k) => k) : [i]; }
  setField(i: number, k: StepField, v: number) {
    const lim: Record<StepField, [number, number]> = { width: [0, 16], transition: [0, 1], accel: [-1, 2], decel: [-1, 2] };
    const [a, b] = lim[k];
    this.update((s) => { for (const j of this.#targets(s, i)) s.steps[j][k] = Math.round(Math.max(a, Math.min(b, v)) * 100) / 100; });
  }
  curve(i: number, name: string) {
    const c = CURVES.find((x) => x.name === name);
    if (!c) return;
    this.update((s) => { for (const j of this.#targets(s, i)) Object.assign(s.steps[j], { accel: c.accel, decel: c.decel, transition: c.transition }); });
  }
  /** MA3 Make other symmetrical (2-step shapes): the other step mirrors this one in time. */
  symmetric(i: number) {
    this.update((s) => {
      if (s.steps.length !== 2) return;
      const a = s.steps[i], o = s.steps[1 - i];
      Object.assign(o, { width: a.width, transition: a.transition, accel: a.decel, decel: a.accel });
    });
  }
  addStep() {
    const i = this.sel;
    this.update((s) => s.steps.splice(i + 1, 0, structuredClone(s.steps[i] ?? { width: 1, transition: 1, accel: -1, decel: -1 })));
    this.step = i + 1;
  }
  deleteStep() {
    const i = this.sel;
    this.update((s) => { if (s.steps.length > 1) s.steps.splice(i, 1); });
    this.step = Math.max(0, i - 1);
  }
  /** Optional parts (MA3): set or clear. */
  setOpt<K extends 'bpm' | 'measure' | 'nshot'>(k: K, v: number | null) {
    this.update((s) => { if (v === null || !Number.isFinite(v) || v <= 0) delete s[k]; else s[k] = v; });
  }
  setDirection(d: Shape['direction']) { this.update((s) => { if (d) s.direction = d; else delete s.direction; }); }
}

export const shapeEdit = new ShapeEdit();
