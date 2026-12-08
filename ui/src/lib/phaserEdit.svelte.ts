// The phaser being edited, shared by the phaser editor window(s), the
// encoder bar's Phaser layer (step bar + encoders) and the fixture sheet's
// phaser columns, so they stay in step wherever they sit on the screen.
// MA3: a phaser lives in the programmer until Store puts it into a preset
// (or a cue). The editor edits either the programmer's phaser (sent as
// edit_programmer_phaser) or one stored in a preset (sent as put_preset, one
// Oops step per run of edits). Changes show at once (local copy) and go to
// the engine at most every 80 ms.

import { engine } from './engine.svelte';
import { attributes, circle, isIntensity, lineSlot, phaserPresets, setStarts, stepStarts, stepWidth, timeline, wave } from './phaser';
import { FEATURE_GROUPS, lineFixtures, type FeatureGroup } from './attributes';
import { presetAddress, type CueLine, type FixtureId, type Phaser, type PhaserStep } from './types';
import { expandUnits, mainOf } from './fixtureId';

const SEND_MS = 80;
const HOLD_MS = 700;

/** The edited phaser: one in the programmer (its programmer id) or one stored in a preset (preset id). */
export type PhaserRef = { prog: number } | { preset: number };
const sameRef = (a: PhaserRef | null, b: PhaserRef | null) =>
  !!a && !!b && ('prog' in a ? 'prog' in b && a.prog === b.prog : 'preset' in b && a.preset === b.preset);

class PhaserEdit {
  /** Phaser picked on purpose (pool tile, ◀ ▶, Edit Preset); null = follow the programmer. */
  chosen = $state<PhaserRef | null>(null);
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

  #local = $state<{ ref: PhaserRef; phaser: Phaser } | null>(null);
  #sendTimer: ReturnType<typeof setTimeout> | null = null;
  #holdTimer: ReturnType<typeof setTimeout> | null = null;

  /**
   * What the editor edits: a chosen preset; else the programmer phaser that
   * drives the encoder bar's feature group (latest first); else a chosen
   * programmer phaser; else the last one in the programmer. null = nothing,
   * and the Phaser layer starts a new phaser instead.
   */
  get ref(): PhaserRef | null {
    const show = engine.show;
    if (!show) return null;
    const c = this.chosen;
    if (c && 'preset' in c && show.presets.some((p) => p.id === c.preset && p.phaser)) return c;
    const own = this.programmerPhasers;
    const feat = this.featureGroup.attributes;
    const forFeature = [...own].reverse().find((p) => attributes(p).some((a) => feat.includes(a)));
    if (forFeature) return { prog: forFeature.id };
    if (c && 'prog' in c && own.some((p) => p.id === c.prog)) return c;
    return own.length ? { prog: own[own.length - 1].id } : null;
  }
  /** Phasers the programmer holds itself (not preset calls), in line order. */
  get programmerPhasers(): Phaser[] {
    const out: Phaser[] = [];
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if ('phaser' in l.content && !out.some((p) => p.id === (l.content as { phaser: Phaser }).phaser.id)) out.push(l.content.phaser);
    }
    return out;
  }
  /** True if the programmer has a phaser on the feature group's attributes. */
  get hasFeaturePhaser(): boolean {
    const feat = this.featureGroup.attributes;
    return this.programmerPhasers.some((p) => attributes(p).some((a) => feat.includes(a)));
  }
  /** Short name of what is edited: "Prog" or the preset address. */
  get label(): string {
    const r = this.ref;
    if (!r) return '–';
    if ('prog' in r) return 'Prog';
    const p = engine.show?.presets.find((x) => x.id === r.preset);
    return p ? presetAddress(p) : '–';
  }
  /** Name to show: the phaser's, or "new" for an unstored programmer phaser. */
  get name(): string {
    const p = this.phaser, r = this.ref;
    if (!p) return '';
    if (r && 'preset' in r) return engine.show?.presets.find((x) => x.id === r.preset)?.name ?? p.name;
    return p.name || 'new · not stored';
  }
  /** True if `l` runs the edited phaser. */
  runs(l: CueLine, r: PhaserRef | null = this.ref): boolean {
    if (!r) return false;
    return 'prog' in r ? 'phaser' in l.content && l.content.phaser.id === r.prog : 'preset' in l.content && l.content.preset === r.preset;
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

  /**
   * Starts a new phaser in the programmer (a two-step wave on the feature
   * group's first attribute) on the selection and edits it. It stays in the
   * programmer until stored.
   */
  async startNew(): Promise<number> {
    const feat = this.featureGroup.attributes;
    const a = feat[0] ?? 'Dimmer';
    const [lo, hi] = defaultSwing(a, false);
    // Position starts as a Pan/Tilt circle, anything else as a wave. No
    // name: as on MA3 it gets the preset's name when stored.
    const phaser = feat.includes('Pan') && feat.includes('Tilt') ? circle(0, '') : wave(0, '', a, lo, hi);
    const r = await engine.send({ cmd: 'apply_phaser', phaser });
    const id = Number(r?.id ?? 0);
    this.chosen = { prog: id };
    this.chosenAttr = a;
    this.step = 0;
    return id;
  }

  /** The phaser as the editor shows it: local edits first, then the engine's. */
  get phaser(): Phaser | null {
    const r = this.ref;
    if (!r) return null;
    if (this.#local && sameRef(this.#local.ref, r)) return this.#local.phaser;
    if ('preset' in r) return engine.show?.presets.find((p) => p.id === r.preset)?.phaser ?? null;
    return this.programmerPhasers.find((p) => p.id === r.prog) ?? null;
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
  /** A position dragged on the curve as a step start (widths are beats, so the curve shows starts as they are). */
  unshown(x: number): number { return x; }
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
    for (const l of engine.snap?.state.programmer.lines ?? []) if (this.runs(l) && 'group' in l.target) return l.target.group;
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
    const out: Record<string, [number, number]> = {};
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (this.runs(l)) Object.assign(out, l.spread ?? {});
    }
    return out;
  }
  /** Per-fixture phases (MA3 Change Phase) on the edited phaser's programmer lines. */
  get ownPhase(): Record<string, number> {
    const out: Record<string, number> = {};
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (this.runs(l)) Object.assign(out, l.phase ?? {});
    }
    return out;
  }

  get phases(): Map<FixtureId, number> {
    const out = new Map<FixtureId, number>();
    const p = this.phaser, show = engine.show;
    if (!p || !show) return out;
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (!this.runs(l)) continue;
      // Spread across the units the edited attribute lands on (cells of a
      // fixture with cells), as the engine does.
      const fx = expandUnits(show, lineFixtures(show, l), this.attr);
      fx.forEach((id, k) => {
        const own = l.phase?.[String(id)] ?? l.phase?.[String(mainOf(id))];
        if (own !== undefined) { out.set(id, own); return; }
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
    const cur = this.phaser, ref = this.ref;
    if (!cur || !ref) return;
    const next = structuredClone($state.snapshot(cur)) as Phaser;
    fn(next);
    this.#local = { ref, phaser: next };
    if (!this.#sendTimer) this.#sendTimer = setTimeout(() => this.flush(), SEND_MS);
  }

  /** Sends the pending change now. */
  flush() {
    if (this.#sendTimer) clearTimeout(this.#sendTimer);
    this.#sendTimer = null;
    const l = this.#local;
    if (!l) return;
    const phaser = $state.snapshot(l.phaser) as Phaser;
    const r = l.ref;
    if ('prog' in r) {
      engine.send({ cmd: 'edit_programmer_phaser', phaser }).catch((e) => console.warn('edit_programmer_phaser', e.message));
    } else {
      const pr = engine.show?.presets.find((p) => p.id === r.preset);
      if (pr) engine.send({ cmd: 'edit', op: 'put_preset', preset: { ...$state.snapshot(pr), phaser } }).catch((e) => console.warn('put_preset', e.message));
    }
    // Keep showing the local copy until the engine's show has caught up.
    if (this.#holdTimer) clearTimeout(this.#holdTimer);
    this.#holdTimer = setTimeout(() => { if (!this.#sendTimer) this.#local = null; }, HOLD_MS);
  }

  /** Picks a phaser to edit. */
  choose(r: PhaserRef) { this.chosen = r; this.step = 0; }
  /** Previous / next phaser preset; picks it and returns its preset id. */
  cycle(dir: number): number | null {
    const list = phaserPresets(engine.show ?? ({ presets: [] } as never)).map((p) => p.id);
    if (!list.length) return null;
    const r = this.ref;
    const at = r && 'preset' in r ? list.indexOf(r.preset) : -1;
    const next = list[at < 0 ? (dir > 0 ? 0 : list.length - 1) : (at + dir + list.length) % list.length];
    this.choose({ preset: next });
    return next;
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
      setStarts(q, st);
    });
  }
  /** Adds a step after the selected one (or at the end), splitting its time. */
  addStep() {
    const p = this.phaser;
    if (!p) return;
    const i = this.selStep ?? p.steps.length - 1, a = this.attr, vals = this.stepValues;
    this.update((q) => {
      const s = q.steps[i];
      s.width = stepWidth(q, i) / 2;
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
      const h = i > 0 ? i - 1 : 1;
      const w = stepWidth(q, h) + stepWidth(q, i);
      q.steps[h].width = w;
      q.steps.splice(i, 1);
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
  /** Accel / Decel of the selected step (or the first with All) for the shown attribute. */
  ease(k: 'accel' | 'decel'): number {
    const s = this.phaser?.steps[this.selStep ?? 0];
    return s ? stepEase(s, this.attr, k) : -1;
  }
  /** Encoder turn on Accel / Decel: the selected step, or every step with All. */
  nudgeEase(k: 'accel' | 'decel', d: number) {
    const sel = this.selStep, a = this.attr;
    this.update((q) => q.steps.forEach((s, i) => {
      if (sel === null || sel === i) putEase(s, a, k, Math.round((stepEase(s, a, k) + d) * 100) / 100);
    }));
  }
  /** MA3 Accel / Decel of step `i` (-1 = eased, 0 = linear, 2 = abrupt) for the shown attribute. */
  setEase(i: number, k: 'accel' | 'decel', v: number) {
    const a = this.attr;
    this.update((q) => putEase(q.steps[i], a, k, v));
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

/** A step's Accel / Decel for `a`: its own per-attribute ease, else the step's. */
function stepEase(s: PhaserStep, a: string, k: 'accel' | 'decel'): number {
  return s.ease?.[a]?.[k === 'accel' ? 0 : 1] ?? s[k] ?? -1;
}
/** Writes Accel / Decel where the step keeps it for `a` (per attribute if it has one). */
function putEase(s: PhaserStep, a: string, k: 'accel' | 'decel', v: number) {
  v = Math.max(-1, Math.min(2, v));
  const e = s.ease?.[a];
  if (e) e[k === 'accel' ? 0 : 1] = v;
  else s[k] = v;
}

/** Low and high value of a new wave on `a`. */
function defaultSwing(a: string, relative: boolean): [number, number] {
  if (relative) return [-0.1, 0.1];
  return isIntensity(a) ? [0, 1] : [0.25, 0.75];
}

export const phaserEdit = new PhaserEdit();
