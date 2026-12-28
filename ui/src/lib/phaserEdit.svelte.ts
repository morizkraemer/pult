// The phaser being edited, shared by the phaser editor window(s), the
// encoder bar's Phaser layer (step bar + encoders) and the fixture sheet's
// phaser columns, so they stay in step wherever they sit on the screen.
// MA3: a phaser lives in the programmer until Store puts it into a preset
// (or a cue). The editor edits the programmer's phaser (sent as
// edit_programmer_phaser). A called phaser preset is cooked into the
// programmer by the first change (edit_preset_phaser) and the preset stays
// as stored until Update / Store. Only Edit Preset (an explicit edit mode)
// changes a preset directly (put_preset, one Oops step per run of edits).
// Changes show at once (local copy) and go to the engine at most every 80 ms.

import { engine } from './engine.svelte';
import { speedLevel } from './executors';
import { attributes, stripFixed, circle, rate, freeOf, isIntensity, layerOf, layerValue, shownOf, lineSlot, motionEnd, phaserPresets, presetPhaser, relLayer, setStarts, stepStarts, stepWidth, timeline, wave } from './phaser';
import { channelOf } from './channels';
import { hasValues, joins, linkShape, markOwn, resetToShape, shapeFrom, shapeOf, unlinkShape } from './shapes';
import { dropAttributes, putShape, rotate, toLayered } from './phaserSteps';
import { focus } from './focus.svelte';
import { FEATURE_GROUPS, groupOf, lineFixtures, type FeatureGroup } from './attributes';
import { untrack } from 'svelte';
import { presetAddress, type CueLine, type FixtureId, type Phaser, type PhaserStep, type Shape } from './types';
import { expandSlots, mainOf } from './fixtureId';

const SEND_MS = 80;
const HOLD_MS = 700;

/** The edited phaser: one in the programmer (its programmer id) or one stored in a preset (preset id). */
export type PhaserRef = { prog: number } | { preset: number };
const sameRef = (a: PhaserRef | null, b: PhaserRef | null) =>
  !!a && !!b && ('prog' in a ? 'prog' in b && a.prog === b.prog : 'preset' in b && a.preset === b.preset);

class PhaserEdit {
  /** Phaser picked on purpose (pool tile, ◀ ▶, Edit Preset); null = follow the programmer. */
  chosen = $state<PhaserRef | null>(null);
  /** Preset opened with Edit Preset: edits change it directly (MA3 edit mode). */
  #editPreset = $state<number | null>(null);
  /** Preset being cooked into the programmer by the first edit (its new line is not a "fresh" phaser). */
  #cooking: number | null = null;
  /** Attribute shown in the curve and the step values; null = follow the feature group. */
  chosenAttr = $state<string | null>(null);
  /** Selected step index; null = All steps. Setting it picks that step alone. */
  #step = $state<number | null>(0);
  get step(): number | null { return this.#step; }
  set step(v: number | null) { this.#step = v; this.#extra = []; this.#syncStep(); }
  /**
   * The edited phaser runs in the programmer on the selection (or nothing is
   * selected): the encoder bar's step bar is about this phaser too.
   */
  readonly linked: boolean = $derived.by(() => {
    const show = engine.show, pr = engine.snap?.state.programmer;
    if (!show || !pr || !this.ref) return false;
    const sel = new Set(pr.selection.map((f) => String(mainOf(f))));
    return pr.lines.some((l) => this.runs(l) && (!sel.size || lineFixtures(show, l).some((f) => sel.has(String(mainOf(f))))));
  });
  /** On the new, empty step past the last one (MA3 "3 / 2"): no step of the phaser is picked. */
  readonly ghost: boolean = $derived.by(() => {
    const n = this.phaser?.steps.length ?? 0;
    return this.linked && this.#step !== null && n > 0 && this.#step >= n;
  });
  /** MA3 links the editor's step bar and the encoder bar's: a step picked here is the programmer's step (BUGS 108). */
  #syncStep() {
    const r = this.ref, pr = engine.snap?.state.programmer;
    if (!r || !pr || !this.linked) return;
    const want = this.#step === null ? 'all' : String(this.#step);
    // What the engine has, or is about to have.
    const has = this.#asked && performance.now() < this.#asked.until ? this.#asked.step : pr.all_steps ? 'all' : String(pr.phaser_step ?? 0);
    this.#seen = this.#stepKey(r, want);
    if (want === has) return;
    engine.fire({ cmd: 'phaser_step', move: this.#step === null ? 'all' : { goto: this.#step + 1 } });
    this.#asked = { step: want, until: performance.now() + HOLD_MS };
  }
  #stepKey(r: PhaserRef, step: string) { return `${'prog' in r ? `p${r.prog}` : `s${r.preset}`}:${step}`; }
  /** Last phaser and programmer step seen, so only a change made elsewhere (or another phaser) moves the editor. */
  #seen: string | null = null;
  /** Step just sent: snapshots from before it arrived must not pull the editor back. */
  #asked: { step: string; until: number } | null = null;
  /** MA3 2D view Values: the absolute and the relative layer drawn together; null = follow the phaser. */
  #both = $state<boolean | null>(null);
  /** Abs+Rel on the 2D pad: as chosen, else on when Pan / Tilt hold both layers (so neither is hidden). */
  get both(): boolean { return this.#both ?? this.hasBoth(['Pan', 'Tilt']); }
  set both(v: boolean) { this.#both = v; }
  /** True if the phaser holds an absolute and a relative layer on any of `attrs`. */
  hasBoth(attrs: string[]): boolean {
    const p = this.phaser;
    if (!p || p.mode === 'relative') return false;
    const abs = p.steps.some((s) => attrs.some((a) => s.values[a] !== undefined || Object.values(s.fixtures ?? {}).some((x) => x[a] !== undefined)));
    return abs && p.steps.some((s) => attrs.some((a) => s.relative?.[a] !== undefined));
  }
  /** MA3 At Filter in the editor: attributes greyed out here are left alone by edits. */
  #off = $state<string[]>([]);
  on(a: string): boolean { return !this.#off.includes(a); }
  toggleOn(a: string) { this.#off = this.on(a) ? [...this.#off, a] : this.#off.filter((x) => x !== a); }
  /** All attributes on, or (when all are on) all off. */
  toggleAllOn() { this.#off = this.attrs.every((a) => this.on(a)) ? [...this.attrs] : []; }
  /** More steps picked with the current one (MA3 step bar: tapping toggles a step). */
  #extra = $state<number[]>([]);
  /** MA3 Spline mode for handle drags: Proportional (scales with the step change) or Free (absolute). */
  spline = $state<'p' | 'f'>('p');
  /** 2D tool: drag a point to move it, or to move both its handles (MA3 Move Point / Move Handles). */
  tool = $state<'point' | 'handles' | 'select'>('point');
  /** Fixtures in the group preview: 'auto' = selection, else the group the phaser runs on. */
  source = $state<'auto' | 'selection' | number>('auto');
  /** Fixed value range while a step is dragged (relative phasers rescale otherwise). */
  frozenRange = $state<number | null>(null);
  /** Encoder bar feature group, kept in step by ui (no import cycle). */
  featureGroup = $state.raw<FeatureGroup>(FEATURE_GROUPS[0]);
  /** Sets the encoder bar's feature group (ui hooks it in; no import cycle). */
  onFeature: ((g: FeatureGroup) => void) | null = null;

  /** Curve or 2D (Pan/Tilt pad); null = 2D when the phaser moves Pan and Tilt. */
  #view = $state<'curve' | '2d' | 'sheet' | null>(null);
  /** Layer the step values edit (MA3 Absolute / Relative); null = follow the phaser. */
  #layer = $state<'abs' | 'rel' | null>(null);

  #local = $state<{ ref: PhaserRef; phaser: Phaser } | null>(null);
  #sendTimer: ReturnType<typeof setTimeout> | null = null;
  #holdTimer: ReturnType<typeof setTimeout> | null = null;

  /**
   * What the editor edits: a chosen preset; else the newest programmer
   * phaser (its own, or a called phaser preset) on the encoder bar's feature
   * group; else a chosen programmer phaser; else the newest one in the
   * programmer. null = nothing, and the Phaser layer starts a new phaser instead.
   */
  readonly ref: PhaserRef | null = $derived.by(() => {
    const show = engine.show;
    if (!show) return null;
    const c = this.chosen;
    if (c && 'preset' in c && show.presets.some((p) => p.id === c.preset && presetPhaser(p))) return c;
    const all = this.programmerLines;
    const feat = this.featureGroup.attributes;
    const forFeature = [...all].reverse().find((x) => attributes(x.phaser).some((a) => feat.includes(a)));
    if (forFeature) return forFeature.ref;
    if (c && 'prog' in c && all.some((x) => sameRef(x.ref, c))) return c;
    return all.length ? all[all.length - 1].ref : null;
  });
  /**
   * Phasers running in the programmer, in line order: its own ({prog}) and
   * called phaser presets ({preset}, MA3: the programmer refers to the preset
   * until a value is changed).
   */
  readonly programmerLines: { ref: PhaserRef; phaser: Phaser }[] = $derived.by(() => {
    const out: { ref: PhaserRef; phaser: Phaser }[] = [];
    const show = engine.show;
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      const c = l.content;
      let ref: PhaserRef, phaser: Phaser | null | undefined;
      if ('phaser' in c) { ref = { prog: c.phaser.id }; phaser = c.phaser; }
      else if ('preset' in c) { ref = { preset: c.preset }; const pr = show?.presets.find((p) => p.id === c.preset); phaser = pr ? presetPhaser(pr) ?? undefined : undefined; }
      else continue;
      if (phaser && !out.some((x) => sameRef(x.ref, ref))) out.push({ ref, phaser });
    }
    return out;
  });
  /** True if the programmer has a phaser on the feature group's attributes. */
  readonly hasFeaturePhaser: boolean = $derived.by(() => {
    const feat = this.featureGroup.attributes;
    return this.programmerLines.map((x) => x.phaser).some((p) => attributes(p).some((a) => feat.includes(a)));
  });
  /** Short name of what is edited: "Prog" or the preset address. */
  readonly label: string = $derived.by(() => {
    const r = this.ref;
    if (!r) return '–';
    if ('prog' in r) {
      // Cooked from a preset: say which (Update writes it back there).
      const from = this.phaser?.from_preset;
      const p = from != null ? engine.show?.presets.find((x) => x.id === from) : null;
      return p ? `Prog · ${presetAddress(p)}` : 'Prog';
    }
    const p = engine.show?.presets.find((x) => x.id === r.preset);
    return p ? (this.editing ? `Edit ${presetAddress(p)}` : presetAddress(p)) : '–';
  });
  /** Name to show: the phaser's, or "new" for an unstored programmer phaser. */
  readonly name: string = $derived.by(() => {
    const p = this.phaser, r = this.ref;
    if (!p) return '';
    if (r && 'preset' in r) return engine.show?.presets.find((x) => x.id === r.preset)?.name ?? p.name;
    if (p.from_preset != null) return `${p.name} · changed, not stored`;
    return p.name || 'new · not stored';
  });
  /** Edit Preset is on for preset `id`, and it is not locked. */
  #direct(id: number) { return this.#editPreset === id && !engine.show?.presets.find((x) => x.id === id)?.lock; }
  /** The edited phaser is a locked preset (MA3 Lock). */
  readonly locked: boolean = $derived.by(() => {
    const r = this.ref;
    return !!r && 'preset' in r && !!engine.show?.presets.find((x) => x.id === r.preset)?.lock;
  });
  /** True while the editor edits a preset directly (opened with Edit Preset). */
  readonly editing: boolean = $derived.by(() => {
    const r = this.chosen;
    return !!r && 'preset' in r && this.#direct(r.preset) && sameRef(this.ref, r);
  });
  /**
   * True if edits can't go anywhere: a preset picked in the pool that does
   * not run in the programmer (call it on a selection, or Edit Preset).
   */
  readonly readOnly: boolean = $derived.by(() => {
    const r = this.ref;
    if (!r || 'prog' in r || this.editing) return false;
    return !this.programmerLines.some((x) => sameRef(x.ref, r));
  });
  /**
   * Time for the live preview of `attr` so it runs in step with the output:
   * the engine's clock of the edited phaser (cycles now, from the snapshot)
   * turned into seconds at the preview's own rate. Falls back to `local`
   * (the browser clock) when the phaser does not run in the programmer.
   */
  previewTime(attr: string, local: number, speed: number): number {
    const c = this.#clock(attr), own = this.phaser ? rate(this.phaser, speed, attr) : 0;
    return c && own > 0 ? c.cycles / own : local;
  }
  /** Cycles `attr` ran since its phaser started, for NShot; undefined when it does not run in the programmer. */
  previewShot(attr: string): number | undefined { return this.#clock(attr)?.shot; }
  /** The engine's clock of `attr` in the edited phaser: cycles now, and cycles since its start. */
  #clock(attr: string): { cycles: number; shot?: number } | null {
    const p = this.phaser, r = this.ref, now = engine.engineNow();
    const clocks = (engine.snap as unknown as { clocks?: Record<string, [number, number]> } | null)?.clocks;
    if (!p || !r || now === null || !clocks) return null;
    const line = 'prog' in r ? `p${r.prog}` : `s${r.preset}`;
    const c = clocks[p.layers?.[attr]?.bpm != null ? `${line}/${attr}` : line];
    if (!c) return null;
    const [cycles, perSec] = c, t0 = engine.snap!.state.programmer.phaser_started?.[line];
    const shot = t0 === undefined ? undefined : Math.max(0, now - t0) * perSec;
    // Sync off: the cycle itself counts from the start (render.rs).
    return { cycles: p.sync === false && shot !== undefined ? shot : cycles + (now - engine.snap!.time) * perSec, shot };
  }

  /** True if `l` runs the edited phaser. */
  runs(l: CueLine, r: PhaserRef | null = this.ref): boolean {
    if (!r) return false;
    return 'prog' in r ? 'phaser' in l.content && l.content.phaser.id === r.prog : 'preset' in l.content && l.content.preset === r.preset;
  }

  #wasEmpty = true;
  /** Phaser lines seen in the programmer (keys), so a new one is noticed; null = not looked yet. */
  #seenLines: Set<string> | null = null;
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
      // A phaser just came into the programmer (preset called, phaser
      // started): the editor shows it, and the feature group goes to what it
      // moves (MA3: calling a preset brings its feature to the encoder bar).
      $effect(() => {
        const lines = this.programmerLines;
        if (!engine.snap) return;
        const key = (r: PhaserRef) => ('prog' in r ? `p${r.prog}` : `s${r.preset}`);
        const keys = new Set(lines.map((x) => key(x.ref)));
        const before = this.#seenLines;
        this.#seenLines = keys;
        if (!before) return;
        const fresh = [...lines].reverse().find((x) => !before.has(key(x.ref)));
        if (!fresh) return;
        untrack(() => {
          // The edited preset was just cooked into the programmer by the
          // first change: keep editing it there, step and view as they were.
          const from = fresh.phaser.from_preset;
          if ('prog' in fresh.ref && from != null && from === this.#cooking) {
            this.#cooking = null;
            this.chosen = fresh.ref;
            return;
          }
          // A preset picked on purpose stays (the editor's own pool calls it too).
          const c = this.chosen;
          if (c && !sameRef(c, fresh.ref)) { this.chosen = null; this.#extra = []; this.#layer = null; this.#view = null; this.#both = null; }
          const attrs = attributes(fresh.phaser);
          if (!attrs.some((a) => this.featureGroup.attributes.includes(a)) && attrs.length) this.onFeature?.(groupOf(attrs[0]));
          if (this.chosenAttr && !attrs.includes(this.chosenAttr)) this.chosenAttr = null;
        });
      });
      $effect(() => this.followBar());
    });
  }

  /** The encoder bar's step bar moved (‹ › All, Step n, a new selection): the editor follows. */
  followBar() {
    const pr = engine.snap?.state.programmer, r = this.ref;
    if (!pr || !r || !this.linked) return;
    const step = pr.all_steps ? 'all' : String(pr.phaser_step ?? 0), now = this.#stepKey(r, step);
    if (this.#asked) {
      if (step !== this.#asked.step && performance.now() < this.#asked.until) return;
      this.#asked = null;
    }
    if (now === this.#seen) return;
    this.#seen = now;
    this.#step = pr.all_steps ? null : (pr.phaser_step ?? 0);
    this.#extra = [];
  }

  /**
   * Starts a new phaser in the programmer (a two-step wave on the feature
   * group's first attribute) on the selection and edits it. It stays in the
   * programmer until stored.
   */
  /** Attributes of the feature group that hold programmer values on the selection. */
  #touched(): string[] {
    const feat = this.featureGroup.attributes;
    const pr = engine.snap?.state.programmer;
    const sel = new Set((pr?.selection ?? []).map((f) => String(mainOf(f))));
    return feat.filter((x) => Object.entries(pr?.values ?? {}).some(([f, v]) => sel.has(String(mainOf(f as unknown as FixtureId))) && v[x] !== undefined));
  }

  /** Programmer phaser (its own, not a called preset) running on the selection; newest first. */
  #selectionPhaser(): number | null {
    const show = engine.show, pr = engine.snap?.state.programmer;
    if (!show || !pr) return null;
    const sel = new Set(pr.selection.map((f) => String(mainOf(f))));
    for (const l of [...pr.lines].reverse()) {
      if (!('phaser' in l.content)) continue;
      if (lineFixtures(show, l).some((f) => sel.has(String(mainOf(f))))) return l.content.phaser.id;
    }
    return null;
  }

  async startNew(): Promise<number> {
    const feat = this.featureGroup.attributes;
    // MA3: a phaser moves what you touched. Attributes of this feature
    // group that hold programmer values on the selection decide it.
    const touched = this.#touched();
    const a = touched[0] ?? feat[0] ?? 'Dimmer';
    const [lo, hi] = defaultSwing(a, false);
    // Position: a relative circle around where the fixtures point (MA3
    // default, 20 BPM); only Pan or only Tilt touched = that axis alone, a
    // line through the base. Anything else: a wave. No name: as on MA3 it
    // gets the preset's name when stored.
    let phaser: Phaser;
    if (feat.includes('Pan') && feat.includes('Tilt')) {
      phaser = circle(0, '');
      const only = touched.filter((x) => x === 'Pan' || x === 'Tilt');
      if (only.length === 1) {
        // One axis: two points either side of the base, two beats each (the
        // same 12 s cycle). Move handles on them bends it into a circle,
        // MA3's own way of drawing one.
        const r = 0.1;
        phaser.steps = [-r, r].map((v) => ({ values: { [only[0]]: v }, accel: -1, decel: -1, width: 2 }));
      }
    } else phaser = wave(0, '', a, lo, hi);
    return this.#apply(phaser, a);
  }

  /** Sends a new programmer phaser and edits it. */
  async #apply(phaser: Phaser, a: string): Promise<number> {
    const r = await engine.send({ cmd: 'apply_phaser', phaser });
    const id = Number(r?.id ?? 0);
    this.chosen = { prog: id };
    this.#layer = null; this.#view = null; this.#both = null;
    this.chosenAttr = a;
    this.step = 0;
    return id;
  }

  /**
   * MA3 Shapes pool: calls a shape. One that brings its own movement
   * (Circle) goes onto its attributes for the selection, whatever feature
   * group is open. A curve links to the feature group's phaser; with none
   * running (MA3 does nothing then) it starts two steps on the picked
   * attribute: the focused encoder, else the attributes with programmer
   * values, else the feature group's first. False = nothing to call it on.
   */
  async callShape(sh: Shape): Promise<boolean> {
    const own = hasValues(sh), feat = this.featureGroup.attributes;
    const editsPreset = this.ref !== null && 'preset' in this.ref && this.chosen !== null;
    const running = !!this.phaser && (this.hasFeaturePhaser || editsPreset);
    const curve = !own && !sh.random;
    if (running && curve) {
      const mine = this.attrs.filter((a) => feat.includes(a));
      this.update((q) => linkShape(q, sh, mine.length ? mine : undefined));
      this.flush();
      return true;
    }
    if (!running && !engine.snap?.state.programmer.selection.length) return false;
    const fid = focus.cur?.id ?? '', focused = fid.startsWith('enc:') ? fid.slice(4) : '';
    const pos = (a: string) => a === 'Pan' || a === 'Tilt';
    let attrs: string[];
    if (own) attrs = sh.attributes ?? [];
    else if (running) attrs = this.attrs.filter((a) => feat.includes(a) && this.on(a));
    else attrs = feat.includes(focused) ? [focused] : this.#touched();
    if (!attrs.length) attrs = sh.random && feat.includes('Pan') ? ['Pan', 'Tilt'] : [feat[0] ?? 'Dimmer'];
    const moving = attrs.filter((a) => running && this.attrs.includes(a));
    // Position moves around where the fixtures point, unless it already runs absolute.
    const rel = moving.length ? this.relOf(moving[0]) : attrs.every(pos);
    // MA3 has one phaser in the programmer: one already on the selection
    // takes the shape, unless the shared steps would bend what else it moves.
    const join = running ? null : this.#selectionPhaser();
    const target = running ? this.phaser : join === null ? null : this.programmerLines.find((x) => 'prog' in x.ref && x.ref.prog === join)?.phaser;
    if (!target || !joins(target, sh, attrs)) {
      if (moving.length) { this.update((q) => dropAttributes(q, attrs)); this.flush(); }
      const [lo, hi] = defaultSwing(attrs[0], rel);
      const base: Phaser = rel ? circle(0, '') : wave(0, '', attrs[0], lo, hi);
      base.steps = [lo, hi].map((v) => ({ values: Object.fromEntries(attrs.map((a) => [a, v])), accel: -1, decel: -1 }));
      // Position: the MA3 circle's 12 s a cycle; anything else a beat.
      base.measure = rel ? 4 : 1;
      putShape(base, sh, attrs, rel);
      await this.#apply(base, attrs[0]);
      return true;
    }
    if (join !== null) {
      this.chosen = { prog: join };
      this.#layer = null; this.#view = null; this.#both = null;
      this.chosenAttr = attrs[0];
    }
    this.update((q) => putShape(q, sh, attrs, rel));
    this.flush();
    this.step = 0;
    return true;
  }

  /** The phaser as the editor shows it: local edits first, then the engine's. */
  readonly phaser: Phaser | null = $derived.by(() => {
    const r = this.ref;
    if (!r) return null;
    if (this.#local && sameRef(this.#local.ref, r)) return this.#local.phaser;
    if ('preset' in r) { const pr = engine.show?.presets.find((p) => p.id === r.preset); return pr ? presetPhaser(pr) : null; }
    return this.programmerLines.find((x) => sameRef(x.ref, r))?.phaser ?? null;
  });

  readonly attrs: string[] = $derived.by(() => { const p = this.phaser; return p ? attributes(p) : []; });
  readonly attr: string = $derived.by(() => {
    const a = this.attrs;
    if (this.chosenAttr && a.includes(this.chosenAttr)) return this.chosenAttr;
    return a.find((x) => this.featureGroup.attributes.includes(x)) ?? a[0] ?? 'Dimmer';
  });
  /** True if the phaser moves Pan and Tilt (2D is possible). */
  /** True if the phaser moves Pan or Tilt: the 2D pad shows it (one axis = a line). */
  readonly panTilt: boolean = $derived.by(() => { const a = this.attrs; return a.includes('Pan') || a.includes('Tilt'); });
  // 2D only shows Pan / Tilt: a phaser that also moves Dimmer, Color... opens in 1D (all rows stacked).
  get view(): 'curve' | '2d' | 'sheet' { return this.#view ?? (this.panTilt && this.attrs.every((a) => a === 'Pan' || a === 'Tilt') ? '2d' : 'curve'); }
  set view(v: 'curve' | '2d' | 'sheet') { this.#view = v; }
  /** True if step values edit the relative layer (MA3 Relative), else the absolute one. */
  readonly relative: boolean = $derived.by(() => {
    const p = this.phaser;
    if (!p) return false;
    if (p.mode === 'relative') return this.#layer !== 'abs';
    if (this.#layer) return this.#layer === 'rel';
    const a = this.view === '2d' ? ['Pan', 'Tilt'] : [this.attr];
    const hasAbs = p.steps.some((s) => a.some((x) => s.values[x] !== undefined));
    const hasRel = p.steps.some((s) => a.some((x) => s.relative?.[x] !== undefined));
    return hasRel && !hasAbs;
  });
  set layer(l: 'abs' | 'rel') { this.#layer = l; }
  /** Attributes the 2D pad or the curve edits. */
  readonly edited: string[] = $derived.by(() => { return this.view === '2d' ? ['Pan', 'Tilt'] : [this.attr]; });
  /** Values of `a` per step in the edited layer (absolute gaps hold the step before, relative gaps are 0). */
  valuesOf(a: string): number[] {
    const hit = this.#valCache.get(a);
    if (hit) return hit;
    const out = this.#computeValues(a);
    this.#valCache.set(a, out);
    return out;
  }
  // Step values per attribute, recomputed when the phaser or the layer changes.
  #valCache: Map<string, number[]> = $derived.by(() => { void this.phaser; void this.relative; return new Map(); });
  #computeValues(a: string): number[] {
    const p = this.phaser, rel = this.relative;
    if (!p) return [];
    let last = p.steps.map((s) => shownOf(p, s, a, rel)).find((v) => v !== undefined) ?? this.baseOf(a);
    return p.steps.map((s) => (last = shownOf(p, s, a, rel) ?? (rel ? 0 : last)));
  }
  /** Where an axis the phaser does not move sits: 0 relative, else the target's programmer value (or the middle). */
  baseOf(a: string): number {
    if (this.relative) return 0;
    const vals = engine.snap?.state.programmer.values ?? {};
    for (const id of this.target.fixtures) {
      const v = vals[String(id)]?.[a] ?? vals[String(mainOf(id))]?.[a];
      if (v !== undefined) return v;
    }
    return 0.5;
  }
  /** Which layers step `i` holds: 'Abs', 'Rel' or 'Abs+Rel'. */
  layerName(i: number): string {
    const p = this.phaser, s = p?.steps[i];
    if (!p || !s) return '';
    // Only the attributes shown (2D: Pan / Tilt): a Dimmer value in the same step is not a Pan/Tilt Abs point.
    const shown = this.view === '2d' ? ['Pan', 'Tilt'] : [this.attr];
    const has = (m: Record<string, number> | undefined) => shown.some((a) => m?.[a] !== undefined);
    const fx = Object.values(s.fixtures ?? {}).some((v) => has(v));
    const rel = p.mode === 'relative' ? has(s.values) : has(s.relative);
    const abs = p.mode !== 'relative' && (has(s.values) || fx);
    return abs && rel ? 'Abs+Rel' : rel ? 'Rel' : 'Abs';
  }
  readonly starts: number[] = $derived.by(() => { const p = this.phaser; return p ? stepStarts(p, this.attr) : []; });
  /** Where the steps sit on the curve, Width applied (MA3: narrow steps follow on sooner). */
  readonly shown: number[] = $derived.by(() => { const p = this.phaser; return p ? timeline(p, this.attr)[0] : []; });
  /** Where the motion ends in the cycle (1 at full width). */
  readonly end: number = $derived.by(() => {
    const p = this.phaser;
    if (!p) return 1;
    return motionEnd(p);
  });
  /** A position dragged on the curve as a step start (widths are beats, so the curve shows starts as they are). */
  unshown(x: number): number { return x; }
  /** Value of the shown attribute per step (gaps hold the step before). */
  readonly stepValues: number[] = $derived.by(() => { return this.valuesOf(this.attr); });
  /** Selected step clamped to the phaser; null = All. */
  readonly selStep: number | null = $derived.by(() => {
    if (this.step === null) return null;
    const n = this.phaser?.steps.length ?? 1;
    return Math.max(0, Math.min(this.step, n - 1));
  });

  /** True if step `i` is picked (All, the current step, or one tapped on with it). */
  picked(i: number): boolean {
    const s = this.selStep;
    if (this.ghost) return false;
    return s === null || s === i || this.#extra.includes(i);
  }
  /** Picked steps in order (every step with All). */
  readonly pickedSteps: number[] = $derived.by(() => {
    const n = this.phaser?.steps.length ?? 0;
    return Array.from({ length: n }, (_, i) => i).filter((i) => this.picked(i));
  });
  /** Step bar text: "All", "2" or "1+3". */
  readonly pickLabel: string = $derived.by(() => (this.selStep === null ? 'All' : this.pickedSteps.map((i) => i + 1).join('+')));
  /** MA3 step bar tap: toggles step `i` (the last picked step stays). */
  togglePick(i: number) {
    const s = this.selStep;
    if (s === null || this.ghost) { this.step = i; return; }
    if (i === s) {
      if (this.#extra.length) { const [next, ...rest] = this.#extra; this.step = next; this.#extra = rest; }
      return;
    }
    this.#extra = this.#extra.includes(i) ? this.#extra.filter((x) => x !== i) : [...this.#extra, i];
  }
  /** MA3 Select (lasso): exactly these steps, the first one current. Empty = nothing changes. */
  pickOnly(list: number[]) {
    if (!list.length) return;
    const [first, ...rest] = [...new Set(list)].sort((a, b) => a - b);
    this.step = first;
    this.#extra = rest;
  }
  /** Adds steps to the pick (lasso with a step already picked). */
  pickAdd(list: number[]) {
    if (this.selStep === null) return;
    this.#extra = [...new Set([...this.#extra, ...list])].filter((i) => i !== this.selStep);
  }

  // ------------------------------------------------------------ 2D tools (MA3 2D Bar)
  /** Pan / Tilt the 2D tools may change (At Filter, and only what the phaser moves or a point can start). */
  #axes(): ('Pan' | 'Tilt')[] { return (['Pan', 'Tilt'] as const).filter((a) => this.on(a)); }
  /**
   * Changes the picked points' Pan / Tilt through `fn` (positions in the
   * edited layer; Free handle offsets go through the linear part `lin`).
   */
  #transform(fn: (x: number, y: number) => [number, number], lin: (x: number, y: number) => [number, number], around = true) {
    const pick = this.pickedSteps, rel = this.relative, axes = this.#axes();
    if (!pick.length || !axes.length) return;
    const pan = this.valuesOf('Pan'), tilt = this.valuesOf('Tilt');
    const cx = around ? pick.reduce((s, i) => s + pan[i], 0) / pick.length : 0;
    const cy = around ? pick.reduce((s, i) => s + tilt[i], 0) / pick.length : 0;
    const have = this.attrs;
    this.update((q) => {
      for (const i of pick) {
        const [x, y] = fn(pan[i] - cx, tilt[i] - cy);
        const next = { Pan: x + cx, Tilt: y + cy };
        for (const a of axes) if (have.includes(a) || Math.abs(next[a] - (a === 'Pan' ? pan[i] : tilt[i])) > 0.005) putLayer(q, i, a, rel, this.clampV(Math.round(next[a] * 1000) / 1000));
        const s = q.steps[i], fp = freeOf(q, s, 'Pan', rel), ft = freeOf(q, s, 'Tilt', rel);
        if (fp || ft) {
          const map = relLayer(q, rel) ? (s.free_rel ??= {}) : (s.free ??= {});
          const o = lin(fp?.[0] ?? 0, ft?.[0] ?? 0), n = lin(fp?.[1] ?? 0, ft?.[1] ?? 0);
          if (fp && axes.includes('Pan')) map.Pan = [o[0], n[0]];
          if (ft && axes.includes('Tilt')) map.Tilt = [o[1], n[1]];
        }
      }
    });
  }
  /** MoveX / MoveY: the picked points move by (dx, dy). */
  moveBy(dx: number, dy: number) { this.#transform((x, y) => [x + dx, y + dy], (x, y) => [x, y], false); }
  /** Size: the picked points scale from their middle (MA held: one axis only). */
  scaleBy(f: number, axis?: 'Pan' | 'Tilt') {
    const fx = axis === 'Tilt' ? 1 : f, fy = axis === 'Pan' ? 1 : f;
    this.#transform((x, y) => [x * fx, y * fy], (x, y) => [x * fx, y * fy]);
  }
  /** Rotate: the picked points turn around their middle (degrees, counter-clockwise). */
  turnBy(deg: number) {
    const c = Math.cos((deg * Math.PI) / 180), s = Math.sin((deg * Math.PI) / 180);
    const r = (x: number, y: number): [number, number] => [x * c - y * s, x * s + y * c];
    this.#transform(r, r);
  }
  /** Aspect: wider and flatter (or narrower and taller), points and handles together. */
  aspectBy(f: number) { this.#transform((x, y) => [x * f, y / f], (x, y) => [x * f, y / f]); }
  /** Handle: the picked points' Accel and Decel together, both axes (longer handles = rounder). */
  handleBy(d: number) {
    const axes = this.#axes().filter((a) => this.attrs.includes(a));
    this.update((q) => q.steps.forEach((s, i) => {
      if (!this.picked(i)) return;
      for (const a of axes) for (const k of ['accel', 'decel'] as const) {
        s.ease ??= {};
        s.ease[a] ??= [s.accel ?? -1, s.decel ?? -1];
        s.ease[a][k === 'accel' ? 0 : 1] = Math.max(-1, Math.min(2, Math.round((s.ease[a][k === 'accel' ? 0 : 1] + d) * 100) / 100));
      }
    }));
  }
  /** Size of the picked points (half their spread) for the encoder readout. */
  readonly spanText: string = $derived.by(() => {
    const pick = this.pickedSteps, pan = this.valuesOf('Pan'), tilt = this.valuesOf('Tilt');
    if (pick.length < 2) return '–';
    const w = Math.max(...pick.map((i) => pan[i])) - Math.min(...pick.map((i) => pan[i]));
    const h = Math.max(...pick.map((i) => tilt[i])) - Math.min(...pick.map((i) => tilt[i]));
    return `${Math.round(w * 100)} × ${Math.round(h * 100)}`;
  });

  // ------------------------------------------------------------ 1D rows and Sheet (per attribute)
  /** True if `a` is edited in the relative layer when it is shown on its own row. */
  relOf(a: string): boolean {
    const p = this.phaser;
    if (!p) return false;
    if (p.mode === 'relative') return this.#layer !== 'abs';
    if (this.#layer) return this.#layer === 'rel';
    const hasAbs = p.steps.some((s) => s.values[a] !== undefined);
    const hasRel = p.steps.some((s) => s.relative?.[a] !== undefined);
    return hasRel && !hasAbs;
  }
  /** Values of `a` per step in one layer (absolute gaps hold the step before, relative gaps are 0; none = 0 relative, else the base). */
  valuesIn(a: string, rel: boolean): number[] {
    const p = this.phaser;
    if (!p) return [];
    let last = p.steps.map((s) => shownOf(p, s, a, rel)).find((v) => v !== undefined) ?? (rel ? 0 : this.baseAbs(a));
    return p.steps.map((s) => (last = shownOf(p, s, a, rel) ?? (rel ? 0 : last)));
  }
  /** Where the fixtures point on `a` (programmer value of the first target fixture, else the middle). */
  baseAbs(a: string): number {
    const vals = engine.snap?.state.programmer.values ?? {};
    for (const id of this.target.fixtures) {
      const v = vals[String(id)]?.[a] ?? vals[String(mainOf(id))]?.[a];
      if (v !== undefined) return v;
    }
    return isIntensity(a) ? 0 : 0.5;
  }
  /** Writes `a` at step `i` in a given layer (inside pe.update). */
  putAt(q: Phaser, i: number, a: string, rel: boolean, v: number) {
    putLayer(q, i, a, rel, rel ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v)));
  }
  /** Moves the 2D point of step `i` in one layer (Abs+Rel view: each square edits its own layer). */
  setPointIn(i: number, rel: boolean, pan: number, tilt: number) {
    const cur = { Pan: this.valuesIn('Pan', rel)[i], Tilt: this.valuesIn('Tilt', rel)[i] }, have = this.attrs;
    this.#layer = rel ? 'rel' : 'abs';
    this.update((q) => {
      for (const [a, v] of [['Pan', pan], ['Tilt', tilt]] as const) {
        if (!this.on(a)) continue;
        if (have.includes(a) || Math.abs(v - cur[a]) > 0.005) this.putAt(q, i, a, rel, Math.round(v * 1000) / 1000);
      }
    });
  }

  /** MA3 step bar arrows: the previous / next step alone. */
  stepBy(d: number) {
    const n = this.phaser?.steps.length ?? 0;
    if (!n) return;
    if (this.ghost) { this.step = d > 0 ? 0 : n - 1; return; }
    this.step = (((this.selStep ?? (d > 0 ? -1 : 0)) + d) % n + n) % n;
  }

  /** Value range on screen: 0..1, or ±range for relative phasers. */
  readonly range: number = $derived.by(() => {
    if (!this.relative) return 1;
    if (this.frozenRange !== null) return this.frozenRange;
    // The points, the curve between them (a Free handle can swing it wide)
    // and every step's handles all stay on screen. All handles, not only the
    // selected step's, so picking another step never re-zooms the pad.
    const p = this.phaser;
    const flat = p ? ({ ...p, size: 1 } as Phaser) : null;
    const far: number[] = [];
    for (const a of this.edited) {
      far.push(...this.valuesOf(a).map(Math.abs));
      if (flat) for (let k = 0; k < 48; k++) far.push(Math.abs(layerValue(flat, a, k / 48, true) ?? 0));
    }
    if (this.view === '2d' && p && p.steps.length > 1) {
      for (let i = 0; i < p.steps.length; i++) {
        const h = this.handlesAt(i);
        far.push(Math.abs(h.out.Pan), Math.abs(h.out.Tilt), Math.abs(h.inn.Pan), Math.abs(h.inn.Tilt));
      }
    }
    const m = Math.min(1, Math.max(0, ...far));
    // 2D: zoom to the shape (a 10 % circle fills the pad); curve: at least ±25 %.
    return this.view === '2d' ? Math.max(0.05, Math.ceil(m * 1.4 * 20) / 20) : Math.max(0.25, Math.ceil(m * 1.25 * 20) / 20);
  });
  norm(v: number) { return this.relative ? (v / this.range + 1) / 2 : v; }
  denorm(u: number) { return this.relative ? (u * 2 - 1) * this.range : u; }
  clampV(v: number) { return this.relative ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v)); }
  pct(v: number | undefined) { return v === undefined ? '–' : `${this.relative && v > 0 ? '+' : ''}${Math.round(v * 100)}`; }

  /** Fixtures the group preview shows, with a label. */
  readonly target: { label: string; fixtures: FixtureId[] } = $derived.by(() => {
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
  });
  readonly usedGroup: number | null = $derived.by(() => {
    for (const l of engine.snap?.state.programmer.lines ?? []) if (this.runs(l) && 'group' in l.target) return l.target.group;
    return null;
  });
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
  readonly spread: Record<string, [number, number]> = $derived.by(() => {
    const out: Record<string, [number, number]> = {};
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (this.runs(l)) Object.assign(out, l.spread ?? {});
    }
    return out;
  });
  /** Per-fixture phases (MA3 Change Phase) on the edited phaser's programmer lines. */
  readonly ownPhase: Record<string, number> = $derived.by(() => {
    const out: Record<string, number> = {};
    const layers = engine.snap?.selection?.layers ?? {};
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (!this.runs(l)) continue;
      Object.assign(out, l.phase ?? {});
      // The MAtricks Phase layer wins, as in the engine (lines_with_layers).
      for (const [f, v] of Object.entries(layers)) if (v.phase != null) out[f] = ((v.phase % 360) + 360) % 360;
    }
    return out;
  });

  /** Phases come from the MAtricks Phase layer (window MAtricks). */
  readonly phaseFromMatricks: boolean = $derived(Object.values(engine.snap?.selection?.layers ?? {}).some((v) => v.phase != null));
  readonly phases: Map<FixtureId, number> = $derived.by(() => {
    const out = new Map<FixtureId, number>();
    const p = this.phaser, show = engine.show;
    if (!p || !show) return out;
    const layers = engine.snap?.selection?.layers;
    for (const l of engine.snap?.state.programmer.lines ?? []) {
      if (!this.runs(l)) continue;
      // Spread across the line's fixtures; cells share their fixture's
      // place (MA3), as the engine does.
      const { units: fx, count } = expandSlots(show, lineFixtures(show, l), this.attr);
      fx.forEach(([id, k]) => {
        // The MAtricks Phase layer wins, as in the engine (lines_with_layers).
        const lay = layers?.[String(id)]?.phase ?? layers?.[String(mainOf(id))]?.phase;
        if (lay != null) { out.set(id, ((lay % 360) + 360) % 360); return; }
        const own = l.phase?.[String(id)] ?? l.phase?.[String(mainOf(id))];
        if (own !== undefined) { out.set(id, own); return; }
        const [i, n] = lineSlot(p, l.spread, id, k, count);
        const from = p.phase_from ?? 0, to = p.phase_to ?? 0;
        out.set(id, from + (n ? ((to - from) * i) / n : 0));
      });
    }
    return out;
  });

  /** Speed multiplier from the phaser's own speed master link, as the
   * engine does (fader only: the editor shows the phaser's own BPM).
   * Unlinked phasers follow their sequence, which the editor can't know. */
  readonly speed: number = $derived.by(() => {
    const p = this.phaser;
    if (!p || p.speed_master == null) return 1;
    return speedLevel(engine.snap, p.speed_master) * 2;
  });

  // ------------------------------------------------------------ changes

  /** Changes the edited phaser through `fn` (on a copy). */
  update(fn: (p: Phaser) => void) {
    const cur = this.phaser, ref = this.ref;
    if (!cur || !ref || this.readOnly) return;
    const prev = $state.snapshot(cur) as Phaser;
    const next = structuredClone(prev) as Phaser;
    fn(next);
    // Linked to a shape: what was changed here by hand wins over the shape.
    markOwn(prev, next);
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
    } else if (this.#direct(r.preset)) {
      // Edit Preset: the preset itself changes (MA3 edit mode).
      const pr = engine.show?.presets.find((p) => p.id === r.preset);
      if (pr) engine.send({ cmd: 'edit', op: 'put_preset', preset: { ...$state.snapshot(pr), content: phaser } }).catch((e) => console.warn('put_preset', e.message));
    } else {
      // A called preset (MA3): the change goes into the programmer, cooked
      // from the preset; the preset stays until Update / Store.
      this.#cooking = r.preset;
      engine.send({ cmd: 'edit_preset_phaser', preset: r.preset, phaser }).then((res) => {
        const id = Number(res?.id ?? 0);
        if (!id) return;
        const to: PhaserRef = { prog: id };
        if (this.#local && sameRef(this.#local.ref, r)) this.#local = { ref: to, phaser: { ...stripFixed(this.#local.phaser), id, from_preset: r.preset } };
        if (sameRef(this.chosen, r) || this.chosen === null || sameRef(this.ref, r)) this.chosen = to;
      }).catch((e) => console.warn('edit_preset_phaser', e.message));
    }
    // Keep showing the local copy until the engine's show has caught up.
    if (this.#holdTimer) clearTimeout(this.#holdTimer);
    this.#holdTimer = setTimeout(() => { if (!this.#sendTimer) this.#local = null; }, HOLD_MS);
  }

  /** Picks a phaser to edit. */
  choose(r: PhaserRef, edit = false) {
    // Edits still waiting go out first, to the phaser they were made on.
    if (this.#sendTimer) this.flush();
    this.#local = null;
    this.chosen = r; this.step = 0; this.#layer = null; this.#view = null; this.#both = null;
    this.#editPreset = edit && 'preset' in r ? r.preset : null;
  }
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

  setStepValue(i: number, v: number, a = this.attr) {
    const rel = this.relative;
    this.update((q) => putLayer(q, i, a, rel, this.clampV(v)));
  }
  /** Writes `a` at step `i` of `q` in the edited layer (for pe.update callbacks). */
  put(q: Phaser, i: number, a: string, v: number) { putLayer(q, i, a, this.relative, this.clampV(v)); }
  /** Moves a point on the 2D pad: Pan and Tilt of step `i` in the edited layer. */
  setPoint(i: number, pan: number, tilt: number) {
    const rel = this.relative, have = this.attrs, cur = { Pan: this.valuesOf('Pan')[i], Tilt: this.valuesOf('Tilt')[i] };
    // An axis the phaser does not move yet joins only once the point really moves along it.
    const put = (q: Phaser, a: 'Pan' | 'Tilt', v: number) => { if (!this.on(a)) return; if (have.includes(a) || Math.abs(v - cur[a]) > 0.005) putLayer(q, i, a, rel, this.clampV(v)); };
    this.update((q) => { put(q, 'Pan', pan); put(q, 'Tilt', tilt); });
  }
  /** Encoder turn on the step value: the selected step, or every step with All. */
  nudgeStepValue(d: number, a = this.attr) {
    const vals = this.valuesOf(a), rel = this.relative;
    this.update((q) => q.steps.forEach((_, i) => { if (this.picked(i)) putLayer(q, i, a, rel, this.clampV(vals[i] + d)); }));
  }
  /** Adds a point after the selected step in the absolute or relative layer (2D tool row). */
  addPoint(rel: boolean) { this.#layer = rel ? 'rel' : 'abs'; this.addStep(); }
  /** Rotates the Pan/Tilt shape of the edited layer. */
  rotateBy(deg: number) { const rel = this.relative; this.update((q) => rotate(q, deg, rel)); }
  /** Accel / Decel of `a` at step `i` (per attribute if the step has one). */
  easeOf(i: number, a: string, k: 'accel' | 'decel'): number {
    const s = this.phaser?.steps[i];
    return s ? stepEase(s, a, k) : -1;
  }
  /** Sets one attribute's Accel / Decel at step `i` (2D handles). */
  setEaseOf(i: number, a: string, k: 'accel' | 'decel', v: number) {
    this.update((q) => {
      const s = q.steps[i];
      s.ease ??= {};
      s.ease[a] ??= [s.accel ?? -1, s.decel ?? -1];
      s.ease[a][k === 'accel' ? 0 : 1] = Math.max(-1, Math.min(2, Math.round(v * 100) / 100));
    });
  }
  /** Free handle offsets [out, in] of `a` at step `i` in the edited layer, if Free. */
  freeAt(i: number, a: string): [number, number] | undefined {
    const p = this.phaser, s = p?.steps[i];
    return p && s ? freeOf(p, s, a, this.relative) : undefined;
  }
  /**
   * Where the handles of step `i` sit on the pad (Hermite as Bezier: the
   * inner control points). Proportional: P + (1 + accel) · (next − P) / 3;
   * Free: the straight third plus the handle's own offset.
   */
  handlesAt(i: number): { out: { Pan: number; Tilt: number }; inn: { Pan: number; Tilt: number } } {
    const out = { Pan: 0, Tilt: 0 }, inn = { Pan: 0, Tilt: 0 };
    for (const a of ['Pan', 'Tilt'] as const) {
      const v = this.valuesOf(a), n = v.length, P = v[i], dn = v[(i + 1) % n] - P, dp = P - v[(i - 1 + n) % n];
      const f = this.freeAt(i, a);
      out[a] = f ? P + dn / 3 + f[0] : P + ((1 + this.easeOf(i, a, 'accel')) * dn) / 3;
      inn[a] = f ? P - dp / 3 + f[1] : P - ((1 + this.easeOf(i, a, 'decel')) * dp) / 3;
    }
    return { out, inn };
  }
  /**
   * Drags a handle of step `i` to (pan, tilt). Per axis: Proportional
   * (MA3 P) sets Accel / Decel; Free (MA3 F, the Spline mode, or wherever
   * the axis does not change between the steps, so a proportional handle
   * could not bend it) sets the handle's own offset. An axis the phaser
   * does not move yet joins at its base value once the handle leaves the
   * straight line along it: two points above each other + a handle dragged
   * sideways = a circle, as on MA3.
   */
  dragHandle(i: number, k: 'out' | 'in', to: { Pan: number; Tilt: number }) {
    const rel = this.relative, have = this.attrs;
    this.update((q) => {
      for (const a of ['Pan', 'Tilt'] as const) {
        const v = this.valuesOf(a), n = v.length, P = v[i];
        const d = k === 'out' ? v[(i + 1) % n] - P : P - v[(i - 1 + n) % n];
        const straight = k === 'out' ? P + d / 3 : P - d / 3;
        const off = Math.max(-1, Math.min(1, Math.round((to[a] - straight) * 1000) / 1000));
        if (!have.includes(a)) {
          if (Math.abs(off) <= 0.005) continue;
          const base = this.baseOf(a);
          q.steps.forEach((_, j) => putLayer(q, j, a, rel, base));
        }
        const s = q.steps[i];
        // Proportional reaches from the point to the next one along each
        // axis (Accel / Decel -100 … 200 %). Dragged past that, the handle
        // turns Free so it stays under the finger.
        const want = Math.abs(d) < 1e-4 ? NaN : (k === 'out' ? (3 * (to[a] - P)) / d - 1 : (3 * (P - to[a])) / d - 1);
        // (A little past the end still counts as the end, so a shaky finger does not switch it.)
        const past = Number.isNaN(want) ? Infinity : (Math.abs(want - Math.max(-1, Math.min(2, want))) * Math.abs(d)) / 3;
        const free = this.spline === 'f' || past > (rel ? this.range : 1) * 0.04 || !!freeOf(q, s, a, rel);
        if (free) {
          const cur = freeOf(q, s, a, rel) ?? this.#asFree(i, a);
          const next: [number, number] = k === 'out' ? [off, cur[1]] : [cur[0], off];
          const map = relLayer(q, rel) ? (s.free_rel ??= {}) : (s.free ??= {});
          map[a] = next;
        } else {
          const e = want;
          s.ease ??= {};
          s.ease[a] ??= [s.accel ?? -1, s.decel ?? -1];
          s.ease[a][k === 'out' ? 0 : 1] = Math.max(-1, Math.min(2, Math.round(e * 100) / 100));
        }
      }
    });
  }
  /** Free offsets that draw the same as step `i`'s proportional Accel / Decel on `a`. */
  #asFree(i: number, a: string): [number, number] {
    const v = this.valuesOf(a), n = v.length, P = v[i];
    const dn = v[(i + 1) % n] - P, dp = P - v[(i - 1 + n) % n];
    return [(this.easeOf(i, a, 'accel') * dn) / 3, (-this.easeOf(i, a, 'decel') * dp) / 3];
  }
  /** MA3 Reset (2D): the picked steps' Pan/Tilt splines back to the default (proportional, smooth). */
  resetSpline() {
    const rel = this.relative;
    this.update((q) => q.steps.forEach((s, i) => {
      if (!this.picked(i)) return;
      for (const a of this.edited) {
        delete (relLayer(q, rel) ? s.free_rel : s.free)?.[a];
        delete s.ease?.[a];
      }
      s.accel = -1; s.decel = -1;
    }));
  }
  /** MA3 Mirror X / Y: the picked points mirrored across their middle on `a` (Pan = X, Tilt = Y). */
  mirror(a: 'Pan' | 'Tilt') {
    if (!this.on(a)) return;
    const rel = this.relative, v = this.valuesOf(a), pick = this.pickedSteps;
    if (!pick.length) return;
    const lo = Math.min(...pick.map((i) => v[i])), hi = Math.max(...pick.map((i) => v[i])), mid = (lo + hi) / 2;
    this.update((q) => {
      for (const i of pick) {
        putLayer(q, i, a, rel, this.clampV(2 * mid - v[i]));
        const f = freeOf(q, q.steps[i], a, rel);
        if (f) { f[0] = -f[0]; f[1] = -f[1]; }
      }
    });
  }
  /** MA3 Mirror Time: the steps in reverse order (the movement runs backwards). */
  mirrorTime() {
    this.update((q) => {
      const n = q.steps.length;
      if (n < 2) return;
      const old = q.steps, w = old.map((_, i) => stepWidth(q, i));
      // New step k is old step n-1-k; it leaves towards old n-2-k, so it
      // takes that segment's width and transition. Out and in swap.
      q.steps = old.map((_, k) => {
        const src = structuredClone(old[n - 1 - k]), seg = old[(n - 2 - k + n) % n];
        src.width = w[(n - 2 - k + n) % n];
        src.transition = seg.transition ?? null;
        if (src.transition === null) delete src.transition;
        [src.accel, src.decel] = [src.decel ?? -1, src.accel ?? -1];
        for (const m of [src.ease, src.free, src.free_rel]) for (const key in m ?? {}) { const e = m![key]; m![key] = [e[1], e[0]]; }
        return src;
      });
    });
    this.step = 0;
  }
  /** MA3 Swap XY: Pan and Tilt swap places in the picked steps (values, Accel / Decel, Free handles). */
  swapXY() {
    this.update((q) => q.steps.forEach((s, i) => {
      if (!this.picked(i)) return;
      for (const m of [s.values, s.relative, s.ease, s.free, s.free_rel] as Record<string, unknown>[]) {
        if (!m) continue;
        const p = m.Pan, t = m.Tilt;
        delete m.Pan; delete m.Tilt;
        if (t !== undefined) m.Pan = t;
        if (p !== undefined) m.Tilt = p;
      }
    }));
  }
  /**
   * MA3 Flip: the other Pan/Tilt pair that points the same way (Pan ±180°,
   * Tilt mirrored), in the picked steps. Relative: Tilt offsets turn round.
   * Uses the first target fixture's Pan range (540° if unknown).
   */
  flip() {
    const show = engine.show, id = this.target.fixtures[0];
    const ph = show && id !== undefined ? channelOf(show, id, 'Pan')?.physical : undefined;
    const half = 180 / Math.max(1, ph ? Math.abs(ph[1] - ph[0]) : 540);
    const rel = this.relative, pan = this.valuesOf('Pan'), tilt = this.valuesOf('Tilt'), have = this.attrs;
    this.update((q) => q.steps.forEach((s, i) => {
      if (!this.picked(i)) return;
      if (!rel && have.includes('Pan')) putLayer(q, i, 'Pan', rel, pan[i] + half <= 1 ? pan[i] + half : Math.max(0, pan[i] - half));
      if (have.includes('Tilt')) {
        putLayer(q, i, 'Tilt', rel, this.clampV(rel ? -tilt[i] : 1 - tilt[i]));
        const f = freeOf(q, s, 'Tilt', rel);
        if (f) { f[0] = -f[0]; f[1] = -f[1]; }
      }
    }));
  }
  /** MA3 Change Speed: ×/÷ a factor, × Loop (the step count), ÷ Fixture (fixtures in the target). */
  speedBy(k: 'x2' | 'd2' | 'loop' | 'fixture') {
    const n = this.phaser?.steps.length ?? 1, fx = Math.max(1, this.target.fixtures.length);
    const f = { x2: 2, d2: 0.5, loop: n, fixture: 1 / fx }[k];
    this.update((q) => { q.bpm = Math.max(0, Math.round(q.bpm * f * 100) / 100); });
  }
  /** The shape the edited phaser is linked to, if any. */
  readonly shape = $derived.by(() => shapeOf(engine.show, this.phaser?.shape));
  /** Drops what was set by hand in a linked phaser (MA3 Reset to shape). */
  resetToShape() {
    const sh = this.shape;
    if (sh) { this.update((q) => resetToShape(q, sh)); this.flush(); }
  }
  unlinkShape() { this.update((q) => unlinkShape(q)); this.flush(); }
  /** MA3 Store Shape: the edited phaser's step timing and curves as a shape. */
  async storeShape(id: number, name?: string) {
    const p = this.phaser;
    if (!p) throw new Error('no phaser to store as a shape');
    const old = shapeOf(engine.show, id);
    const shape = shapeFrom($state.snapshot(p) as Phaser, id, name ?? old?.name ?? `Shape ${id}`);
    await engine.send({ cmd: 'edit', op: 'put_shape', shape });
  }
  /** Own speed (BPM) or phase of one attribute; undefined = the phaser's. */
  setAttrLayer(a: string, key: 'bpm' | 'phase_from' | 'phase_to', v: number | undefined) {
    this.update((q) => {
      q.layers ??= {};
      const l = { ...(q.layers[a] ?? {}) };
      if (v === undefined || !Number.isFinite(v)) delete l[key]; else l[key] = key === 'bpm' ? Math.max(0, v) : v;
      if (Object.keys(l).length) q.layers[a] = l; else delete q.layers[a];
    });
  }
  /** MA3 Change Phase on the programmer lines that run this phaser: 360 / Reset / Invert / Phase x Thru y. */
  async phaseOp(op: 'even' | 'reset' | 'invert' | { spread: { from: number; to: number } } | { nudge: number }) {
    const r = this.ref;
    return engine.send({ cmd: 'phaser_phase', op, ...(r && 'prog' in r ? { phaser: r.prog } : {}) });
  }
  setStart(i: number, x: number) {
    if (i === 0) return;
    this.update((q) => {
      const st = stepStarts(q);
      st[i] = Math.max(st[i - 1] + 0.01, Math.min((st[i + 1] ?? motionEnd(q)) - 0.01, x));
      setStarts(q, st);
    });
  }
  /** Adds a step after the selected one (or at the end), splitting its time. */
  addStep() {
    const p = this.phaser;
    if (!p) return;
    const i = this.selStep ?? p.steps.length - 1, rel = this.relative;
    // The new point sits on the curve halfway through step i (MA3: adding
    // a point keeps the shape), for every attribute and layer; not on the
    // straight line between the two points (a circle got a dent).
    const [starts, durs] = timeline(p);
    const t = starts[i] + durs[i] / 2, flat = { ...p, size: 1 } as Phaser;
    const on = (a: string, r: boolean) => layerValue(flat, a, t, r);
    const mids = this.edited.map((a) => { const v = on(a, rel) ?? (() => { const w = this.valuesOf(a); return (w[i] + w[(i + 1) % w.length]) / 2; })(); return [a, v] as const; });
    const own = p.mode === 'relative';
    const others = attributes(p).filter((a) => !this.edited.includes(a));
    this.update((q) => {
      const s = q.steps[i];
      s.width = stepWidth(q, i) / 2;
      const copy = structuredClone(s);
      q.steps.splice(i + 1, 0, copy);
      for (const [a, v] of mids) putLayer(q, i + 1, a, rel, round3(v));
      // Other attributes (and the other layer) keep their curve too.
      for (const a of attributes(p)) {
        for (const r of own ? [true] : [false, true]) {
          if (this.edited.includes(a) && r === rel) continue;
          const had = r && !own ? copy.relative?.[a] !== undefined : copy.values[a] !== undefined;
          const v = on(a, r);
          if (!had || v === undefined) continue;
          if (r && !own) copy.relative![a] = round3(v);
          else if (others.includes(a) || r !== rel) copy.values[a] = round3(v);
        }
        // Per-fixture values (a fan): halfway between the two points.
        const nx = q.steps[(i + 2) % q.steps.length];
        if (!others.includes(a)) continue;
        for (const [u, vals] of Object.entries(copy.fixtures ?? {})) {
          const b = nx.fixtures?.[u as never]?.[a] ?? nx.values[a];
          if (vals[a] !== undefined && b !== undefined) vals[a] = round3((vals[a] + b) / 2);
        }
      }
    });
    this.step = i + 1;
  }
  deleteStep() {
    const p = this.phaser, i = this.selStep;
    if (!p || i === null || this.ghost || p.steps.length <= 1) return;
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
    // A fresh wave in the layer being edited; nothing of the old phaser's shape stays.
    const rel = this.relative;
    this.update((q) => {
      Object.assign(q, fresh, { mode: rel ? 'relative' : 'absolute', bpm: q.bpm, speed_master: q.speed_master });
      delete q.shape; delete q.layers; delete q.nshot; delete q.stay; delete q.direction;
    });
    this.#layer = null;
    this.step = 0;
  }
  /** Accel / Decel of the selected step (or the first with All) for the shown attribute. */
  ease(k: 'accel' | 'decel'): number {
    const s = this.phaser?.steps[this.selStep ?? 0];
    return s ? stepEase(s, this.attr, k) : -1;
  }
  /** Encoder turn on Accel / Decel: the selected step, or every step with All. */
  nudgeEase(k: 'accel' | 'decel', d: number) {
    // 2D: both axes turn together (each keeps its own value).
    const attrs = this.view === '2d' ? this.edited.filter((a) => this.attrs.includes(a)) : [this.attr];
    this.update((q) => q.steps.forEach((s, i) => {
      if (!this.picked(i)) return;
      const own = attrs.filter((a) => s.ease?.[a]);
      if (own.length) for (const a of own) putEase(s, a, k, Math.round((stepEase(s, a, k) + d) * 100) / 100);
      else s[k] = Math.max(-1, Math.min(2, Math.round(((s[k] ?? -1) + d) * 100) / 100));
    }));
  }
  /** MA3 Accel / Decel of step `i` (-1 = eased, 0 = linear, 2 = abrupt) for the shown attribute. */
  setEase(i: number, k: 'accel' | 'decel', v: number) {
    const a = this.attr;
    this.update((q) => putEase(q.steps[i], a, k, v));
  }
  /**
   * Base value: absolute ↔ relative. The shape stays as drawn: going
   * relative it swings around its middle, going absolute around where
   * the fixtures point (programmer value, else the middle of the range).
   */
  toggleMode() {
    // By what the phaser holds, not by the layer the editor happens to show.
    const cur = this.phaser;
    if (!cur) return;
    const toRel = cur.mode !== 'relative' && cur.steps.some((st) => Object.keys(st.values).length > 0);
    const base = Object.fromEntries(this.attrs.map((a) => [a, this.baseOf(a)]));
    this.update((q) => {
      const attrs = attributes(q);
      if (toRel) {
        if (q.mode === 'relative') return;
        for (const a of attrs) {
          const v = q.steps.map((s) => s.values[a]).filter((x): x is number => x !== undefined);
          if (!v.length) continue;
          const mid = isIntensity(a) ? 0 : (Math.min(...v) + Math.max(...v)) / 2;
          for (const s of q.steps) {
            if (s.values[a] === undefined) continue;
            (s.relative ??= {})[a] = Math.max(-1, Math.min(1, s.values[a] - mid + (s.relative?.[a] ?? 0)));
            delete s.values[a];
          }
        }
        for (const s of q.steps) {
          s.values = { ...(s.relative ?? {}) }; delete s.relative;
          s.free = { ...(s.free ?? {}), ...(s.free_rel ?? {}) }; delete s.free_rel;
          if (!Object.keys(s.free).length) delete s.free;
        }
        q.mode = 'relative';
      } else {
        toLayered(q);
        for (const s of q.steps) {
          for (const a of Object.keys(s.relative ?? {})) {
            const b = isIntensity(a) ? 0 : base[a] ?? 0.5;
            s.values[a] = Math.max(0, Math.min(1, (s.values[a] ?? b) + s.relative![a]));
          }
          delete s.relative;
          if (s.free_rel) { s.free = { ...(s.free ?? {}), ...s.free_rel }; delete s.free_rel; }
        }
      }
    });
    this.#layer = null;
  }
  addAttr(a: string) {
    const rel = this.relative;
    const [lo, hi] = defaultSwing(a, rel);
    this.update((q) => q.steps.forEach((_, i) => putLayer(q, i, a, rel, i % 2 ? hi : lo)));
    this.chosenAttr = a;
  }
  removeAttr(a: string) {
    if (this.attrs.length <= 1) return;
    this.update((q) => q.steps.forEach((s) => {
      for (const m of [s.values, s.relative, s.ease, s.free, s.free_rel]) if (m) delete m[a];
    }));
    this.chosenAttr = null;
  }
}

/** Writes `a` at step `i` in the absolute or relative layer (MA3: one step can hold both). */
function putLayer(q: Phaser, i: number, a: string, rel: boolean, v: number) {
  const s = q.steps[i];
  if (!s) return;
  if (rel) { if (q.mode === 'relative') s.values[a] = v; else (s.relative ??= {})[a] = v; return; }
  toLayered(q);
  // Programmer steps keep a value per fixture (a fan): they all move by
  // the same amount, so the fan stays.
  const own = Object.values(s.fixtures ?? {}).filter((x) => x[a] !== undefined);
  if (own.length) {
    const was = s.values[a] ?? own[0][a];
    for (const x of own) x[a] = Math.max(0, Math.min(1, x[a] + v - was));
    if (s.values[a] === undefined) return;
  }
  s.values[a] = v;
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

const round3 = (v: number) => Math.round(v * 1000) / 1000;
