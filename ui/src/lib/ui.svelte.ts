// Screen-side state: the command line, the selected executor.
// None of this is in the engine; a reload starts fresh and the show keeps going.

import { storePrefs } from './storePrefs.svelte';
import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import { currentName, parse, pressFunction, plan, shiftMoves, tokenize, type Context, type CopyAsk, type CopyOption, type StoreAsk, type PresetScope } from './commandline';
import { FEATURE_GROUPS, type FeatureGroup } from './attributes';
import type { Executor, PresetKind } from './types';
import { phaserEdit } from './phaserEdit.svelte';
import { patchDraft } from './patchDraft.svelte';
import { help } from './help.svelte';
import { putMacro, readMacros, waitSeconds, type Macro } from './macros';
import type { AppearanceAction, LayoutAction, MacroAction, MatricksAction, ShapeAction } from './commandline';
import { withLook } from './appearance';
import { matricks } from './matricksState.svelte';
import { arrange, freeRow, nextElem, place, readLayouts, type Layout } from './layouts';
import { shapeEdit } from './shapeEdit.svelte';
import { shapeOf } from './shapes';
import type { Layer } from './steps';

const seqOf = (e: Executor | undefined) =>
  e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;

/** Store settings' Tracking Shield for a Store from the pop-up. */
const shieldOf = () => { const sh = storePrefs.get().shield; return sh !== 'off' ? { shield: sh } : {}; };

class Ui {
  line = $state('');
  /** Last result: what ran, or what went wrong. */
  echo = $state<{ text: string; error: boolean }>({ text: '', error: false });
  history = $state<string[]>([]);
  #exec = $state<number | null>(null);
  #seq = $state<number | null>(null);
  /** Selected executor. Selecting one also selects its sequence (MA3). */
  get selectedExecutor() { return this.#exec; }
  set selectedExecutor(id: number | null) {
    this.#exec = id;
    const s = seqOf(engine.show?.executors.find((x) => x.id === id));
    if (s != null) this.#seq = s;
  }
  /** MA3 selected sequence: the target for Store Cue, Goto Cue …, and what
   * sheets linked to "Selected" show. Set by Select Sequence n, a tap in the
   * Sequence pool or by selecting an executor; a sequence needs no executor.
   * Until one is chosen: executor 1.1's sequence, else the first sequence. */
  get selectedSequence(): number | null {
    const show = engine.show;
    if (!show) return null;
    if (this.#seq != null && show.sequences.some((s) => s.id === this.#seq)) return this.#seq;
    return seqOf(show.executors.find((x) => x.id === this.#exec))
      ?? seqOf(show.executors.find((x) => x.page === 1 && x.slot === 1))
      ?? show.sequences[0]?.id ?? null;
  }
  /** Select Sequence n: the selected executor becomes the one holding it
   * (current page first), or none when it sits on no executor. */
  selectSequence(id: number) {
    const show = engine.show, page = engine.snap?.state.page ?? 1;
    const on = (show?.executors ?? []).filter((x) => seqOf(x) === id);
    this.#exec = (on.find((x) => x.page === page) ?? on[0])?.id ?? null;
    this.#seq = id;
  }
  /** Store options pop-up: storing into something that exists. */
  storeAsk = $state<StoreAsk | null>(null);
  /** Copy / Move onto a taken slot: the line and what the pop-up offers. */
  copyAsk = $state<(CopyAsk & { text: string; verb: string }) | null>(null);
  /** Preset whose settings pop-up is open (Swipey Settings on a preset tile). */
  presetSettings = $state<number | null>(null);
  /** Cue being edited in Blind (Edit Cue). */
  editing = $state<{ sequence: number; number: number } | null>(null);
  /** Encoder bar layer (MA3 layer toolbar): values, timing, or a phaser layer (lib/steps). */
  encoderLayer = $state<Layer>('absolute');
  /** MA3 Readout: how encoder values read (percent, natural units / slot names, DMX).
   * Natural by default (Moriz, 9 Dec); attributes with no natural unit read in percent. */
  readout = $state<'percent' | 'natural' | 'dmx'>('natural');
  /** MA3 Link Values: Feature = one encoder turns every attribute on the bar. */
  linkValues = $state<'single' | 'feature'>('single');
  /** Encoder resolution (C coarse, F fine = a tenth). */
  resolution = $state<'coarse' | 'fine'>('coarse');
  /** MA3 hold Step + tap presets: each preset fills its own step. Latched
   * from the step bar, or held from a mapped key. */
  stepHeld = $state(false);
  #featureGroup = $state.raw<FeatureGroup>(FEATURE_GROUPS[0]);
  /** Preset pool shown in Program; follows the feature group, as on MA3. */
  presetPool = $state<PresetKind>(FEATURE_GROUPS[0].kind);

  get featureGroup() { return this.#featureGroup; }
  /** Feature group step from a controller key (wraps). */
  stepFeatureGroup(dir: number) {
    const i = FEATURE_GROUPS.indexOf(this.#featureGroup);
    this.featureGroup = FEATURE_GROUPS[(i + dir + FEATURE_GROUPS.length) % FEATURE_GROUPS.length];
  }
  set featureGroup(g: FeatureGroup) { this.#featureGroup = g; this.presetPool = g.kind; phaserEdit.featureGroup = g; }

  context(): Context | null {
    const show = engine.show, st = engine.snap?.state;
    if (!show) return null;
    return {
      show,
      selection: st?.programmer.selection ?? [],
      page: st?.page ?? 1,
      selectedExecutor: this.selectedExecutor,
      selectedSequence: this.selectedSequence,
      presetKind: this.featureGroup.kind,
      modes: { blind: st?.blind, highlight: st?.highlight, freeze: st?.freeze, preview: !!st?.preview },
      editing: this.editing,
      matricks: st?.programmer.matricks,
      stepped: this.stepHeld,
      storeDefaults: storePrefs.get(),
      views: screens.views.map((v) => v.id),
      macros: this.macros.map((m) => m.id),
    };
  }

  /** Runs a command line now. Returns true when it ran without error. */
  /** `quiet`: a macro line, which leaves the typed line and history alone. */
  async run(text = this.line, quiet = false, depth = 0): Promise<boolean> {
    text = text.trim();
    if (!text) return false;
    const ctx = this.context();
    if (!ctx) { this.fail('not connected to the engine'); return false; }
    let p;
    try {
      p = plan(parse(text), ctx);
    } catch (e) {
      this.fail((e as Error).message);
      return false;
    }
    try {
      for (const c of p.commands) await engine.send(c);
      if (p.view) screens.act(p.view);
      if (p.macro) await this.macro(p.macro, depth);
      if (p.shape) await this.shape(p.shape);
      if (p.layout) await this.layout(p.layout);
      if (p.matricks) await this.matricksPool(p.matricks);
      if (p.appearance) await this.appearance(p.appearance, p.lookGone);
      if (p.selectExecutor !== undefined) this.selectedExecutor = p.selectExecutor;
      if (p.selectSequence !== undefined) this.selectSequence(p.selectSequence);
      if (p.editExecutor !== undefined) screens.popup = { kind: 'executor' };
      if (p.editSequence !== undefined) screens.popup = { kind: 'sequence', id: p.editSequence };
      if (p.storeAsk) this.storeAsk = p.storeAsk;
      if (p.copyAsk) {
        this.copyAsk = { ...p.copyAsk, text: text.replace(/\s+\/(merge|overwrite|swap)\b/gi, ''), verb: tokenize(text)[0]?.toLowerCase().startsWith('mo') ? 'Move' : 'Copy' };
        this.echo = { text: `${text}: ${p.copyAsk.target} is not empty`, error: false };
        if (!quiet && this.line.trim() === text) this.line = '';
        return true;
      }
      if (p.editCue) await this.editCue(p.editCue.sequence, p.editCue.number);
      if (p.help) { if (p.help.query) help.find(p.help.query); else help.tab = 'search'; screens.popup = { kind: 'help' }; }
      if (p.editPhaser !== undefined) {
        // MA3: Edit on a phaser preset opens it in the Phaser layer; the editor window,
        // where placed, follows it.
        phaserEdit.choose({ preset: p.editPhaser });
        screens.popup = { kind: 'phaser' };
      }
      this.echo = { text, error: false };
      if (p.patch) {
        const n = patchDraft.stagePatch(p.patch.fixtures, p.patch.address);
        this.echo = { text: `${n} change${n === 1 ? '' : 's'} staged: Apply in Patch`, error: false };
      }
      // A macro line (quiet) leaves the typed line and history alone. Else
      // clear the line only if it still holds what ran, so text typed while a
      // macro waited, or a half-typed line when a key runs Blind, stays.
      if (!quiet) {
        this.history = [text, ...this.history.slice(0, 49)];
        if (this.line.trim() === text) this.line = '';
      }
      return true;
    } catch (e) {
      this.fail((e as Error).message);
      return false;
    }
  }

  // ------------------------------------------------------------ shapes ----

  /** Layout n / Store / Delete / Label Layout (MA3 Layouts pool). */
  async matricksPool(a: MatricksAction) {
    switch (a.op) {
      case 'call': return matricks.call(a.id);
      case 'store': return matricks.store(a.id, a.name);
      case 'delete': return matricks.remove(a.ids);
      case 'label': return matricks.label(a.id, a.name);
    }
  }

  async layout(a: LayoutAction) {
    const ls = readLayouts(engine.show?.ui);
    const save = (next: Layout[]) => engine.send({ cmd: 'set_ui', key: 'layouts', value: next.length ? next : null });
    const one = ls.find((l) => a.op !== 'delete' && l.id === a.id);
    switch (a.op) {
      case 'select': {
        if (!one) throw new Error(`no layout ${a.id}`);
        const wins = screens.screen.windows.filter((w) => w.type === 'layout');
        if (!wins.length) throw new Error('no Layout view window on this screen');
        for (const w of wins) screens.setWindowSettings(w.id, { layout: a.id });
        return;
      }
      case 'assign': {
        if (!one) throw new Error(`no layout ${a.id}`);
        const at = freeRow(one), e = nextElem(one);
        await save(ls.map((x) => (x.id === a.id ? { ...one, items: [...one.items, { e, obj: a.obj, x: at.x + 1, y: at.y }] } : x)));
        return;
      }
      case 'store': {
        const sel = engine.snap?.state.programmer.selection ?? [];
        // MA3 stores anything empty: no selection makes an empty layout.
        let l: Layout = one ?? { id: a.id, name: `Layout ${a.id}`, items: arrange('grid', sel) };
        if (one && sel.length) {
          const add = sel.filter((f) => !one.items.some((i) => String(i.fixture) === String(f)));
          const at = freeRow(one);
          if (add.length) l = place(one, arrange('row', add, at.x, at.y));
        }
        if (a.name) l = { ...l, name: a.name };
        await save(one ? ls.map((x) => (x.id === l.id ? l : x)) : [...ls, l].sort((x, y) => x.id - y.id));
        return;
      }
      case 'delete': {
        const left = ls.filter((l) => !a.ids.includes(l.id));
        if (left.length === ls.length) throw new Error(`no layout ${a.ids.join(', ')}`);
        await save(left);
        return;
      }
      case 'label': {
        if (!one) throw new Error(`no layout ${a.id}`);
        await save(ls.map((x) => (x.id === a.id ? { ...x, name: a.name || `Layout ${a.id}` } : x)));
        return;
      }
    }
  }

  async shape(a: ShapeAction) {
    const show = engine.show;
    if (a.op === 'store') { await phaserEdit.storeShape(a.id, a.name); shapeEdit.choose(a.id); return; }
    const sh = shapeOf(show, a.id);
    if (!sh) throw new Error(`no shape ${a.id}`);
    if (a.op === 'edit') { shapeEdit.choose(a.id); return; }
    if (a.op === 'label') { await engine.send({ cmd: 'edit', op: 'put_shape', shape: { ...sh, name: a.name } }); return; }
    // Link: with no phaser yet, start one on the selection first.
    if (!phaserEdit.phaser) {
      if (!engine.snap?.state.programmer.selection.length) throw new Error('no phaser to link; select fixtures first');
      await phaserEdit.startNew();
    }
    phaserEdit.linkShape(a.id);
    shapeEdit.choose(a.id);
  }

  // ------------------------------------------------------- appearances ----

  private async appearance(a: AppearanceAction, gone?: number[]) {
    if (a.op === 'edit') { screens.popup = { kind: 'appearance', id: a.id }; return; }
    if (a.op === 'label') {
      const cur = engine.show?.appearances?.find((x) => x.id === a.id);
      if (!cur) throw new Error(`no appearance ${a.id}`);
      await engine.send({ cmd: 'edit', op: 'put_appearance', appearance: { ...cur, name: a.name } });
      return;
    }
    // Macros, views and layouts keep their appearance in the ui map.
    const uiIds = (k: 'macro' | 'view' | 'layout') => a.ui.filter((u) => u.kind === k).flatMap((u) => u.ids);
    const drop = <T extends { id: number; appearance?: number | null }>(l: T[]) => (gone?.length ? withLook(l, l.filter((x) => x.appearance != null && gone.includes(x.appearance)).map((x) => x.id), null) : l);
    const macros = withLook(drop(this.macros), uiIds('macro'), a.look);
    if (JSON.stringify(macros) !== JSON.stringify(this.macros)) await this.saveMacros(macros);
    screens.setLooks(uiIds('view'), a.look, gone);
    const ls = readLayouts(engine.show?.ui);
    let next = withLook(drop(ls), uiIds('layout'), a.look);
    // Single elements (Layout 1.5), and deleted appearances leave elements too.
    const els = a.elements ?? [];
    for (const { layout } of els) if (!next.some((l) => l.id === layout)) throw new Error(`no layout ${layout}`);
    next = next.map((l) => {
      const hit = els.filter((x) => x.layout === l.id).flatMap((x) => x.e);
      if (!hit.length && !gone?.length) return l;
      return { ...l, items: l.items.map((it) => {
        if (it.litAppearance != null && gone?.includes(it.litAppearance)) { const { litAppearance: _, ...r } = it; it = r; }
        const lose = it.appearance != null && gone?.includes(it.appearance);
        const on = it.e != null && hit.includes(it.e);
        if (!on && !lose) return it;
        const { appearance: _, ...rest } = it;
        return on && a.look ? { ...rest, appearance: a.look } : rest;
      }) };
    });
    if (JSON.stringify(next) !== JSON.stringify(ls)) await engine.send({ cmd: 'set_ui', key: 'layouts', value: next.length ? next : null });
  }

  // ------------------------------------------------------------ macros ----

  /** Our last macro write until the show echoes it back (set_ui replies
   * before the next show broadcast). */
  #localMacros = $state<{ list: Macro[]; until: number } | null>(null);
  get macros(): Macro[] {
    const shown = readMacros(engine.show?.ui);
    const l = this.#localMacros;
    if (l && Date.now() < l.until && JSON.stringify(shown) !== JSON.stringify(l.list)) return l.list;
    return shown;
  }
  /** Macros running now (ids), for the pool's highlight. */
  runningMacros = $state<number[]>([]);

  saveMacros(list: Macro[]) {
    this.#localMacros = { list, until: Date.now() + 3000 };
    return engine.send({ cmd: 'set_ui', key: 'macros', value: list.length ? list : null });
  }
  async putMacro(m: Macro) { await this.saveMacros(putMacro(this.macros, m)); }

  private async macro(a: MacroAction, depth: number) {
    switch (a.op) {
      case 'run': return this.runMacro(a.id, depth);
      case 'edit':
        if (!this.macros.some((m) => m.id === a.id)) await this.putMacro({ id: a.id, name: `Macro ${a.id}`, lines: [] });
        screens.popup = { kind: 'macro', id: a.id };
        return;
      case 'delete': {
        const left = this.macros.filter((m) => !a.ids.includes(m.id));
        if (left.length === this.macros.length) throw new Error(`no macro ${a.ids.join(', ')}`);
        return void (await this.saveMacros(left));
      }
      case 'label': {
        const m = this.macros.find((x) => x.id === a.id);
        if (!m) throw new Error(`no macro ${a.id}`);
        return this.putMacro({ ...m, name: a.name });
      }
      case 'copy': case 'move': {
        const m = this.macros.find((x) => x.id === a.id);
        if (!m) throw new Error(`no macro ${a.id}`);
        if (a.id === a.to) return;
        if (this.macros.some((x) => x.id === a.to)) {
          if (a.op === 'copy') {
            if (!a.overwrite) throw new Error(`macro ${a.to} is not empty: Copy Macro ${a.id} At ${a.to} /Overwrite`);
            return void (await this.saveMacros(putMacro(this.macros, { ...m, id: a.to })));
          }
          // MA3 Move onto a taken slot: the macros there shift on one slot.
          const ids = this.macros.map((x) => x.id);
          let list = this.macros;
          for (const [f, t] of shiftMoves(ids, a.id, a.to, Math.max(...ids) + 1)) {
            const x = list.find((y) => y.id === f)!;
            list = putMacro(list.filter((y) => y.id !== f), { ...x, id: t });
          }
          return void (await this.saveMacros(list));
        }
        const rest = a.op === 'move' ? this.macros.filter((x) => x.id !== a.id) : this.macros;
        return void (await this.saveMacros(putMacro(rest, { ...m, id: a.to })));
      }
    }
  }

  /** Runs a macro's lines in order; "Wait n" pauses. Stops at the first
   * error. `depth` counts macros calling macros along one chain. */
  async runMacro(id: number, depth = 0, macro?: Macro) {
    const m = macro ?? this.macros.find((x) => x.id === id);
    if (!m) throw new Error(`no macro ${id}`);
    if (depth >= 4) throw new Error('macros call each other too deep');
    this.runningMacros = [...this.runningMacros, id];
    this.stopping.delete(id);
    try {
      for (const [i, line] of m.lines.entries()) {
        if (this.stopping.has(id)) break;
        if (!line.trim()) continue;
        const wait = waitSeconds(line);
        if (wait !== null) { await new Promise((r) => setTimeout(r, wait * 1000)); continue; }
        if (!(await this.run(line, true, depth + 1))) throw new Error(`Macro ${id} line ${i + 1}: ${this.echo.text}`);
      }
    } finally {
      const k = this.runningMacros.indexOf(id);
      if (k >= 0) this.runningMacros = this.runningMacros.filter((_, j) => j !== k);
      if (!this.runningMacros.includes(id)) this.stopping.delete(id);
    }
  }

  /** Macros asked to stop: they end before their next line (Running playbacks Off). */
  private stopping = new Set<number>();
  stopMacro(id: number) { if (this.runningMacros.includes(id)) this.stopping.add(id); }

  /**
   * MA3 Edit Cue: the cue's lines go into the programmer, Blind goes on and
   * Preview shows the cue, so the stage keeps what it had while editing.
   */
  async editCue(sequence: number, number: number) {
    await engine.send({ cmd: 'load_cue', sequence, number });
    await engine.send({ cmd: 'blind', on: true });
    await engine.send({ cmd: 'preview', sequence, cue: number });
    this.editing = { sequence, number };
  }

  /** Leaves Edit Cue: programmer cleared, Blind and Preview off. */
  async endEdit() {
    this.editing = null;
    await engine.send({ cmd: 'clear_all' });
    await engine.send({ cmd: 'preview', sequence: null });
    await engine.send({ cmd: 'blind', on: false });
  }

  /** Carries out the Store options pop-up's choice. */
  async store(ask: StoreAsk, mode: 'merge' | 'overwrite' | 'remove', opts: { cueOnly?: boolean; skipTracked?: boolean; scope?: PresetScope; filter?: PresetKind[] } = {}) {
    try {
      if (ask.kind === 'cue') {
        await engine.send({ cmd: 'store_cue', sequence: ask.sequence, number: ask.number, mode,
          ...(opts.cueOnly ? { cue_only: true } : {}), ...(opts.skipTracked ? { skip_tracked: true } : {}), ...(shieldOf()), ...(opts.filter?.length ? { filter: opts.filter } : {}), ...(ask.name ? { name: ask.name } : {}) });
        const e = this.editing;
        if (e && e.sequence === ask.sequence && e.number === ask.number) await this.endEdit();
        this.echo = { text: `Store Cue ${ask.number} /${mode}${opts.cueOnly ? ' /cueonly' : ''}${opts.skipTracked ? ' /skiptracked' : ''}${(opts.filter ?? []).map((f) => ` /${f}`).join('')}`, error: false };
      } else {
        await engine.send({ cmd: 'store_preset', preset: ask.preset, mode, ...(opts.scope ? { scope: opts.scope } : {}), ...(ask.name ? { name: ask.name } : {}) });
        this.echo = { text: `Store Preset ${ask.preset} /${mode}${opts.scope ? ` /${opts.scope}` : ''}`, error: false };
      }
      this.storeAsk = null;
    } catch (e) {
      this.fail((e as Error).message);
    }
  }

  /** Carries out the Copy / Move pop-up's choice. */
  async copyWith(option: CopyOption | null) {
    const a = this.copyAsk;
    this.copyAsk = null;
    if (a && option) await this.run(`${a.text} /${option}`);
  }

  private fail(msg: string) {
    this.echo = { text: msg, error: true };
  }

  /** Appends a word from a key, keeping one space between words. */
  type(word: string) {
    const glue = /^[\d.]$/.test(word) && /[\d.]$/.test(this.line) ? '' : ' ';
    this.line = (this.line ? this.line + glue : '') + word;
  }

  /** A function key (Store, Delete, Copy …): replaces a lone pending
   * function keyword instead of stacking it (MA3 / dot2). */
  fn(word: string) {
    this.line = pressFunction(this.line, word);
  }

  /** Removes the last word (Oops on a non-empty line). */
  backspace() {
    const toks = tokenize(this.line);
    toks.pop();
    this.line = toks.map((t) => (t.startsWith('"') ? `${t}"` : t)).join(' ');
  }

  /**
   * A pool tile or executor was tapped. With an empty line it does the
   * tile's default action; otherwise the object completes the command
   * (Store Group 5, Delete Preset 3 …) and runs, as on MA3.
   */
  /** A recipe-line box waiting for a pool tile (Group, Preset, Phaser,
   * Fixture …): a tap hands its words here instead of running them. `take`
   * returns false for words it does not want. */
  pick = $state<{ label: string; take: (words: string) => boolean } | null>(null);

  /** Opens the Label name pop-up (set by the Swipey module, which draws it). */
  askLabel: ((words: string, name: string) => void) | null = null;

  async object(words: string, fallback?: () => void) {
    if (this.pick && !this.line.trim() && this.pick.take(words)) return;
    if (!this.line.trim()) {
      if (fallback) fallback();
      else await this.run(words);
      return;
    }
    // MA3: Label, then a tap, asks for the name in a pop-up (no quotes).
    const toks = tokenize(this.line);
    if (toks.length === 1 && ['label', 'lab', 'la'].includes(toks[0].toLowerCase()) && this.askLabel) {
      const ctx = this.context();
      this.line = '';
      const m = /^(Macro|View) (\d+)$/.exec(words);
      const local = m && (m[1] === 'Macro' ? this.macros : screens.views).find((x) => x.id === +m[2])?.name;
      this.askLabel(words, local ?? (ctx && currentName(ctx, words)) ?? '');
      return;
    }
    // MA3 Copy / Move: the first tap is the source, the second the target
    // (it fills in At and runs).
    const verb0 = toks[0]?.toLowerCase() ?? '';
    const copying = ['copy', 'cop', 'co', 'move', 'mov', 'mo'].includes(verb0);
    const hasAt = toks.some((t) => /^(at|@)$/i.test(t));
    if (copying && toks.length > 1 && !hasAt) this.type('At');
    // MA3 Assign, tap an appearance, tap the object: At goes in between and it runs.
    if (/^ass\w*\s+(appearance|ap\w*)\s+\d+$/i.test(this.line.trim()) && !/^Appearance /.test(words)) {
      this.type('At');
      this.type(words);
      await this.run();
      return;
    }
    this.type(words);
    const verb = tokenize(this.line)[0]?.toLowerCase() ?? '';
    const waitForMore = verb.startsWith('lab') || (verb.startsWith('ass') && !/exec|exe|ex|\be\b/i.test(words)) || (copying && toks.length === 1);
    if (copying && toks.length === 1) this.echo = { text: `${this.line}: now tap where it goes`, error: false };
    if (!waitForMore) await this.run();
  }
}

export const ui = new Ui();
// A phaser called into the programmer brings its feature group to the encoder bar.
phaserEdit.onFeature = (g) => { ui.featureGroup = g; };
