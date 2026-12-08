// The phaser being edited, shared by the phaser editor window(s), the
// encoder bar's Phaser layer (step bar + encoders) and the fixture sheet's
// phaser columns, so they stay in step wherever they sit on the screen.
// Changes show at once (local copy) and go to the engine as put_phaser at
// most every 80 ms; the engine counts a run of puts on one phaser as one
// Oops step.

import { engine } from './engine.svelte';
import { attributes, isIntensity, lengthsFromStarts, lineSlot, stepStarts, timeline, wave } from './phaser';
import { FEATURE_GROUPS, lineFixtures, SHORT, type FeatureGroup } from './attributes';
import type { FixtureId, Phaser } from './types';
import { expandUnits } from './fixtureId';

const SEND_MS = 80;
const HOLD_MS = 700;

class PhaserEdit {
  /** Chosen phaser id; null = follow the programmer's last phaser, else the first one. */
  chosen = $state<number | null>(null);
  /** Attribute shown in the curve and the step values; null = follow the feature group. */
  chosenAttr = $state<string | null>(null);
  /** Selected step index; null = All steps. */
  step = $state<number | null>(0);
  /** Fixtures in the group preview: 'auto' = selection, else the group the phaser runs on. */
  source = $state<'auto' | 'selection' | number>('auto');
  /** Fixed value range while a step is dragged (relative phasers rescale otherwise). */
  frozenRange = $state<number | null>(null);
  /** Encoder bar feature group, kept in step by ui (no import cycle). */
  featureGroup = $state.raw<FeatureGroup>(FEATURE_GROUPS[0]);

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
    // Nothing chosen and no phaser in the programmer: nothing to edit. The
    // Phaser layer then starts a new phaser rather than editing a stored
    // one (Phaser 1 is used by cues).
    return null;
  }

  #wasEmpty = true;
  constructor() {
    // A full Clear (programmer empty, nothing selected) forgets the chosen
    // phaser, so the Phaser layer starts a new one next time.
    $effect.root(() => {
      $effect(() => {
        const pr = engine.snap?.state.programmer;
        const empty = !!pr && !pr.lines.length && !pr.inactive_lines?.length && !Object.keys(pr.values).length && !pr.selection.length;
        if (empty && !this.#wasEmpty) { this.chosen = null; this.step = 0; }
        this.#wasEmpty = empty;
      });
    });
  }

  /** Next free phaser pool number. */
  get freeId(): number {
    return Math.max(0, ...(engine.show?.phasers ?? []).map((p) => p.id)) + 1;
  }

  /** Starts a new phaser (a two-step wave on the feature group's attribute) and edits it. */
  async startNew(): Promise<number> {
    const id = this.freeId;
    await this.create(id);
    return id;
  }

  /** The phaser as the editor shows it: local edits first, then the engine's. */
  get phaser(): Phaser | null {
    const id = this.id;
    if (id === null) return null;
    if (this.#local?.id === id) return this.#local;
    return engine.show?.phasers.find((p) => p.id === id) ?? null;
  }

  get attrs(): string[] { const p = this.phaser; return p ? attributes(p) : []; }
  get attr(): string {
    const a = this.attrs;
    if (this.chosenAttr && a.includes(this.chosenAttr)) return this.chosenAttr;
    return a.find((x) => this.featureGroup.attributes.includes(x)) ?? a[0] ?? 'Dimmer';
  }
  get relative(): boolean { return this.phaser?.mode === 'relative'; }
  get starts(): number[] { const p = this.phaser; return p ? stepStarts(p) : []; }
  /** Where the steps sit on the curve, Width applied (MA3: narrow steps follow on sooner). */
  get shown(): number[] { const p = this.phaser; return p ? timeline(p)[0] : []; }
  /** Where the motion ends in the cycle (1 at full width). */
  get end(): number {
    const p = this.phaser;
    if (!p) return 1;
    const [s, d] = timeline(p);
    return s.length ? s[s.length - 1] + d[d.length - 1] : 1;
  }
  /** A position dragged on the curve as a step start (undoes a uniform Width). */
  unshown(x: number): number {
    const p = this.phaser;
    const w = p && !p.steps.some((s) => s.width != null) ? Math.max(0.05, p.width ?? 1) : 1;
    return x / w;
  }
  /** Value of the shown attribute per step (gaps hold the step before). */
  get stepValues(): number[] {
    const p = this.phaser, attr = this.attr;
    if (!p) return [];
    let last = p.steps.find((s) => s.values[attr] !== undefined)?.values[attr] ?? 0;
    return p.steps.map((s) => (last = s.values[attr] ?? last));
  }
  /** Selected step clamped to the phaser; null = All. */
  get selStep(): number | null {
    if (this.step === null) return null;
    const n = this.phaser?.steps.length ?? 1;
    return Math.max(0, Math.min(this.step, n - 1));
  }

  /** Value range on screen: 0..1, or ±range for relative phasers. */
  get range(): number {
    if (!this.relative) return 1;
    if (this.frozenRange !== null) return this.frozenRange;
    const attr = this.attr;
    const m = Math.max(0, ...(this.phaser?.steps ?? []).map((s) => Math.abs(s.values[attr] ?? 0)));
    return Math.max(0.25, Math.ceil(m * 1.25 * 20) / 20);
  }
  norm(v: number) { return this.relative ? (v / this.range + 1) / 2 : v; }
  denorm(u: number) { return this.relative ? (u * 2 - 1) * this.range : u; }
  clampV(v: number) { return this.relative ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v)); }
  pct(v: number | undefined) { return v === undefined ? '–' : `${this.relative && v > 0 ? '+' : ''}${Math.round(v * 100)}`; }

  /** Fixtures the group preview shows, with a label. */
  get target(): { label: string; fixtures: FixtureId[] } {
    const show = engine.show, prog = engine.snap?.state.programmer;
    const sel = prog?.selection ?? [];
    const group = (id: number) => {
      const g = show?.groups.find((x) => x.id === id);
      return { label: g ? `Group ${g.id} ${g.name}` : `Group ${id}`, fixtures: g?.fixtures ?? [] };
    };
    if (this.source === 'selection' || (this.source === 'auto' && sel.length)) return { label: 'Selection', fixtures: sel };
    if (typeof this.source === 'number') return group(this.source);
    const gid = this.usedGroup ?? show?.groups[0]?.id;
    return gid !== undefined ? group(gid) : { label: 'Nothing', fixtures: [] };
  }
  get usedGroup(): number | null {
    const p = this.phaser;
    for (const l of engine.snap?.state.programmer.lines ?? []) if (p && 'phaser' in l.content && l.content.phaser === p.id && 'group' in l.target) return l.target.group;
    return null;
  }
  nextSource() {
    const opts: ('selection' | number)[] = ['selection', ...(engine.show?.groups ?? []).map((g) => g.id)];
    const cur = this.source === 'auto' ? (this.target.label === 'Selection' ? 'selection' : this.usedGroup ?? engine.show?.groups[0]?.id) : this.source;
    this.source = opts[(opts.indexOf(cur as 'selection' | number) + 1) % opts.length] ?? 'auto';
  }

  /**
   * Per fixture running the edited phaser in the programmer: its phase in
   * degrees (the line's MAtricks spread, else the phaser's Blocks and
   * Wings), as the engine spreads it.
   */
  /** MAtricks spread of the edited phaser's programmer lines (fixture → slot). */
  get spread(): Record<string, [number, number]> {
    const id = this.id, out: Record<string, [number, number]> = {};
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if ('phaser' in l.content && l.content.phaser === id) Object.assign(out, l.spread ?? {});
    }
    return out;
  }

  get phases(): Map<FixtureId, number> {
    const out = new Map<FixtureId, number>();
    const p = this.phaser, show = engine.show;
    if (!p || !show) return out;
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (!('phaser' in l.content) || l.content.phaser !== p.id) continue;
      // Spread across the units the edited attribute lands on (cells of a
      // fixture with cells), as the engine does.
      const fx = expandUnits(show, lineFixtures(show, l), this.attr);
      fx.forEach((id, k) => {
        const [i, n] = lineSlot(p, l.spread, id, k, fx.length);
        const from = p.phase_from ?? 0, to = p.phase_to ?? 0;
        out.set(id, from + (n ? ((to - from) * i) / n : 0));
      });
    }
    return out;
  }

  /** Speed multiplier from the phaser's speed master fader, as the engine does. */
  get speed(): number {
    const p = this.phaser, show = engine.show;
    if (!p || !show) return 1;
    const m = p.speed_master ?? show.executors.find((e) => e.assignment === 'fx_speed')?.id;
    const f = m !== undefined && m !== null ? engine.snap?.state.faders[String(m)] : undefined;
    return f === undefined ? 1 : f * 2;
  }

  // ------------------------------------------------------------ changes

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

  /** Picks a phaser to edit. */
  choose(id: number) { this.chosen = id; this.step = 0; }
  /** Previous / next phaser in the pool; returns its id. */
  cycle(dir: number): number | null {
    const list = (engine.show?.phasers ?? []).map((p) => p.id).sort((a, b) => a - b);
    if (!list.length) return null;
    const cur = list.indexOf(this.id ?? list[0]);
    const next = list[(cur + dir + list.length) % list.length];
    this.choose(next);
    return next;
  }

  /** Makes a new two-step wave in pool slot `id` on the feature group's first attribute and edits it. */
  async create(id: number) {
    const a = this.featureGroup.attributes[0] ?? 'Dimmer';
    const [lo, hi] = defaultSwing(a, false);
    await engine.send({ cmd: 'edit', op: 'put_phaser', phaser: wave(id, `${SHORT[a] ?? a} wave`, a, lo, hi) });
    this.chosen = id;
    this.chosenAttr = a;
    this.step = 0;
  }

  setStepValue(i: number, v: number) { const a = this.attr; this.update((q) => { q.steps[i].values[a] = this.clampV(v); }); }
  /** Encoder turn on the step value: the selected step, or every step with All. */
  nudgeStepValue(d: number) {
    const a = this.attr, vals = this.stepValues, sel = this.selStep;
    this.update((q) => q.steps.forEach((s, i) => { if (sel === null || sel === i) s.values[a] = this.clampV(vals[i] + d); }));
  }
  setStart(i: number, x: number) {
    if (i === 0) return;
    this.update((q) => {
      const st = stepStarts(q);
      st[i] = Math.max(st[i - 1] + 0.01, Math.min((st[i + 1] ?? 1) - 0.01, x));
      lengthsFromStarts(st).forEach((l, k) => (q.steps[k].length = l));
    });
  }
  /** Adds a step after the selected one (or at the end), splitting its time. */
  addStep() {
    const p = this.phaser;
    if (!p) return;
    const i = this.selStep ?? p.steps.length - 1, a = this.attr, vals = this.stepValues;
    this.update((q) => {
      const s = q.steps[i];
      const half = (s.length ?? 1) / 2;
      s.length = half;
      const copy = structuredClone(s);
      const next = (i + 1) % q.steps.length;
      copy.values[a] = (vals[i] + vals[next]) / 2;
      q.steps.splice(i + 1, 0, copy);
    });
    this.step = i + 1;
  }
  deleteStep() {
    const p = this.phaser, i = this.selStep;
    if (!p || i === null || p.steps.length <= 1) return;
    this.update((q) => {
      const gone = q.steps.splice(i, 1)[0];
      const heir = q.steps[Math.max(0, i - 1)];
      heir.length = (heir.length ?? 1) + (gone.length ?? 1);
    });
    this.step = Math.max(0, i - 1);
  }
  reset() {
    const p = this.phaser, a = this.attr;
    if (!p) return;
    const [lo, hi] = defaultSwing(a, this.relative);
    const fresh = wave(p.id, p.name, a, lo, hi);
    this.update((q) => Object.assign(q, fresh, { mode: q.mode, bpm: q.bpm, speed_master: q.speed_master }));
    this.step = 0;
  }
  toggleCurve(i: number, k: 'curve_in' | 'curve_out') {
    this.update((q) => { q.steps[i][k] = (q.steps[i][k] ?? 'sine') === 'sine' ? 'linear' : 'sine'; });
  }
  toggleMode() {
    this.update((q) => {
      const toRel = q.mode !== 'relative';
      for (const s of q.steps) for (const a of Object.keys(s.values)) {
        const v = s.values[a] + (toRel ? -0.5 : 0.5);
        s.values[a] = toRel ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v));
      }
      q.mode = toRel ? 'relative' : 'absolute';
    });
  }
  addAttr(a: string) {
    const [lo, hi] = defaultSwing(a, this.relative);
    this.update((q) => q.steps.forEach((s, i) => (s.values[a] = i % 2 ? hi : lo)));
    this.chosenAttr = a;
  }
  removeAttr(a: string) {
    if (this.attrs.length <= 1) return;
    this.update((q) => q.steps.forEach((s) => delete s.values[a]));
    this.chosenAttr = null;
  }
}

/** Low and high value of a new wave on `a`. */
function defaultSwing(a: string, relative: boolean): [number, number] {
  if (relative) return [-0.1, 0.1];
  return isIntensity(a) ? [0, 1] : [0.25, 0.75];
}

export const phaserEdit = new PhaserEdit();
