// Screen-side state: the command line, the selected executor.
// None of this is in the engine; a reload starts fresh and the show keeps going.

import { layoutHistory } from './layoutHistory.svelte';
import { storePrefs } from './storePrefs.svelte';
import { engine } from './engine.svelte';
import { screens, type PoolSettings } from './screen.svelte';
import { currentName, parse, pressFunction, plan, tokenize, type Context, type CopyAsk, type CopyOption, type DeleteAsk, type StoreAsk, type PresetScope } from './commandline';
import { FEATURE_GROUPS, type FeatureGroup } from './attributes';
import { untrack } from 'svelte';
import { PRESET_POOLS, type Executor, type PresetKind } from './types';
import { phaserEdit } from './phaserEdit.svelte';
import { patchDraft } from './patchDraft.svelte';
import { help } from './help.svelte';
import { putMacro, readMacros, waitSeconds, type Macro } from './macros';
import type { AppearanceAction, LayoutAction } from './commandline';
import { POOLS, copyInList, copyManyInList, deleteInList, followInLayouts, followLooks, labelInList, netMoves, shiftMoves, type Follow, type PoolAction, type PoolKind } from './pools';
import { withLook } from './appearance';
import { matricks } from './matricksState.svelte';
import { arrange, copyElements, freeRow, nextElem, place, readLayouts, type Layout, type LayoutItem } from './layouts';
import { shapeEdit } from './shapeEdit.svelte';
import { shapeOf } from './shapes';
import type { Layer } from './steps';

/** A pool number the verb needs (Store Macro without a number has none). */
const need = (id: number | undefined, word: string) => { if (id === undefined) throw new Error(`Store ${word} <n>`); return id; };

const seqOf = (e: Executor | undefined) =>
  e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;

/** Store settings' Tracking Shield for a Store from the pop-up. */
/** Store settings Source: Output. */
export const sourceOf = () => (storePrefs.get().source === 'output' ? { output: true } : {});
const shieldOf = () => { const sh = storePrefs.get().shield; return sh !== 'off' ? { shield: sh } : {}; };

class Ui {
  line = $state('');
  /** Executor setup mode (gear in the Playbacks title bar / playback bar):
   *  tapping an executor opens its settings instead of playing it. */
  execSetup = $state(false);
  /** Last result: what ran, or what went wrong. */
  echo = $state<{ text: string; error: boolean }>({ text: '', error: false });
  /** Extra words for the echo of the line that just ran (Move View, Move ViewButton). */
  private note: string | undefined;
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
  /** Selected cue of each sequence (MA3 selected cue): sequence id -> cue
   *  number. Shared by every window, so the Sequence sheet, its Values panel
   *  and the Tracking sheet show the same cue. Until reload. */
  selectedCue = $state<Record<number, number | null>>({});
  /** Store options pop-up: storing into something that exists. */
  #storeAsk = $state<StoreAsk | null>(null);
  get storeAsk() { return this.#storeAsk; }
  set storeAsk(v: StoreAsk | null) { if (v && screens.sendAway?.({ storeAsk: v })) return; this.#storeAsk = v; }
  /** Merge / Overwrite / Remove picked for a one-cue sequence: the next Store onto it does the same without asking (MA3). Until reload; /c still makes cue 2. */
  oneCueChoice: Record<number, 'merge' | 'overwrite' | 'remove'> = {};
  /** Copy / Move onto a taken slot: the line and what the pop-up offers. */
  #copyAsk = $state<(CopyAsk & { text: string; verb: string }) | null>(null);
  get copyAsk() { return this.#copyAsk; }
  set copyAsk(v: (CopyAsk & { text: string; verb: string }) | null) { if (v && screens.sendAway?.({ copyAsk: v })) return; this.#copyAsk = v; }
  /** Delete of sequences on executors or running: the pop-up asks first. */
  #deleteAsk = $state<(DeleteAsk & { text: string }) | null>(null);
  get deleteAsk() { return this.#deleteAsk; }
  set deleteAsk(v: (DeleteAsk & { text: string }) | null) { if (v && screens.sendAway?.({ deleteAsk: v })) return; this.#deleteAsk = v; }
  /** Preset or shape whose settings pop-up is open (Swipey Settings on its tile). */
  #poolSettings = $state<PoolSettings | null>(null);
  get poolSettings() { return this.#poolSettings; }
  set poolSettings(v: PoolSettings | null) { if (v != null && screens.sendAway?.({ poolSettings: v })) return; this.#poolSettings = v; }
  /** A pop-up sent here from another screen (lib/popupRoute): opened whatever this screen's Pop-ups setting says. */
  askHere(k: 'storeAsk' | 'copyAsk' | 'deleteAsk' | 'poolSettings', v: unknown) {
    if (k === 'storeAsk') this.#storeAsk = v as StoreAsk;
    else if (k === 'copyAsk') this.#copyAsk = v as CopyAsk & { text: string; verb: string };
    else if (k === 'deleteAsk') this.#deleteAsk = v as DeleteAsk & { text: string };
    else this.#poolSettings = v as PoolSettings;
  }
  /** Cue being edited in Blind (Edit Cue). */
  editing = $state<{ sequence: number; number: number } | null>(null);
  /** Encoder bar layer (MA3 layer toolbar): values, timing, or a phaser layer (lib/steps). */
  encoderLayer = $state<Layer>('absolute');
  /** MA3 Readout: how encoder values read (percent, natural units / slot names, DMX).
   * Natural by default (Moriz, 9 Dec); attributes with no natural unit read in percent. */
  readout = $state<'percent' | 'natural' | 'dmx'>('natural');
  /** MA3 Link Values: Feature = one encoder turns every attribute on the bar. */
  linkValues = $state<'single' | 'feature'>('single');
  /** Encoder resolution (RES key, double push of a knob). */
  resolution = $state<'coarse' | 'fine'>('coarse');
  /** What a turn is multiplied by. One click is 0.01 of the range, so
   *  Coarse = 2 % (MA3 has 1 %, too fine for Moriz, 28 Dec), Fine = 0.1 %. */
  get encoderScale(): number { return this.resolution === 'fine' ? 0.1 : 2; }
  /** MA3 hold Step + tap presets: each preset fills its own step. Latched
   * from the step bar, or held from a mapped key. */
  stepHeld = $state(false);
  #featureGroup = $state.raw<FeatureGroup>(FEATURE_GROUPS[0]);
  #presetPool = $state<PresetKind>(FEATURE_GROUPS[0].kind);

  get featureGroup() { return this.#featureGroup; }
  /** Preset pool the dynamic preset pools show; follows the feature group, as on MA3. */
  get presetPool() { return this.#presetPool; }
  /** Picked on this screen: every screen follows (the engine keeps it, like MA3's user profile). */
  set presetPool(k: PresetKind) {
    this.#presetPool = k;
    engine.fire({ cmd: 'programmer_feature', pool: k });
  }
  /** Feature group step from a controller key (wraps). */
  stepFeatureGroup(dir: number) {
    const i = FEATURE_GROUPS.indexOf(this.#featureGroup);
    this.featureGroup = FEATURE_GROUPS[(i + dir + FEATURE_GROUPS.length) % FEATURE_GROUPS.length];
  }
  /** Picked on this screen: every screen follows (the engine keeps it, like MA3's user profile). */
  set featureGroup(g: FeatureGroup) {
    this.followFeature(g.name, g.kind);
    engine.fire({ cmd: 'programmer_feature', feature: g.name, pool: g.kind });
  }
  /** Takes the feature group and dynamic pool the engine holds (picked on
   * this or another screen) without sending them back. */
  followFeature(name?: string, pool?: string) { untrack(() => {
    const g = FEATURE_GROUPS.find((x) => x.name === name);
    if (g && g !== this.#featureGroup) {
      this.#featureGroup = g; phaserEdit.featureGroup = g;
      // The Phaser editor follows the feature: an attribute picked on another feature lets go.
      if (phaserEdit.chosenAttr && !g.attributes.includes(phaserEdit.chosenAttr)) phaserEdit.chosenAttr = null;
    }
    if (pool && PRESET_POOLS.some((p) => p.kind === pool)) this.#presetPool = pool as PresetKind;
  }); }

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
      oneCueChoice: this.oneCueChoice,
      pools: { view: screens.views, macro: this.macros, layout: readLayouts(show.ui) },
      running: engine.snap?.playbacks.map((pb) => pb.sequence) ?? [],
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
      const before = engine.show;
      for (const c of p.commands) await engine.send(c);
      // A new object's editor opens on the object, so wait until the show has it.
      for (let i = 0; p.created && engine.show === before && i < 50; i++) await new Promise((r) => setTimeout(r, 20));
      if (p.follow) await this.follow(p.follow);
      this.note = undefined;
      if (p.view) this.note = screens.act(p.view) || undefined;
      if (p.pool) await this.pool(p.pool, depth);
      if (p.layout) await this.layout(p.layout);
      if (p.appearance) await this.appearance(p.appearance, p.lookGone);
      if (p.selectExecutor !== undefined) this.selectedExecutor = p.selectExecutor;
      if (p.selectSequence !== undefined) this.selectSequence(p.selectSequence);
      if (p.editExecutor !== undefined) screens.popup = { kind: 'executor' };
      if (p.editSequence !== undefined) screens.popup = { kind: 'sequence', id: p.editSequence };
      if (p.editPreset !== undefined) this.poolSettings = { pool: 'preset', id: p.editPreset };
      if (p.storeAsk) this.storeAsk = p.storeAsk;
      if (p.copyAsk) {
        this.copyAsk = { ...p.copyAsk, text: text.replace(/\s+\/(merge|overwrite|swap)\b/gi, ''), verb: tokenize(text)[0]?.toLowerCase().startsWith('mo') ? 'Move' : 'Copy' };
        this.echo = { text: `${text}: ${p.copyAsk.target} is not empty`, error: false };
        if (!quiet && this.line.trim() === text) this.line = '';
        return true;
      }
      if (p.deleteAsk) {
        this.deleteAsk = { ...p.deleteAsk, text };
        this.echo = { text: `${text}: changes the stage output`, error: false };
        if (!quiet && this.line.trim() === text) this.line = '';
        return true;
      }
      if (p.editCue) await this.editCue(p.editCue.sequence, p.editCue.number);
      if (p.help) { if (p.help.query) help.find(p.help.query); else help.tab = 'search'; screens.popup = { kind: 'help' }; }
      if (p.editPhaser !== undefined) {
        // MA3: Edit on a phaser preset opens it in the Phaser layer; the editor window,
        // where placed, follows it. Edit mode: changes go straight into the preset.
        phaserEdit.choose({ preset: p.editPhaser }, true);
        this.poolSettings = { pool: 'preset', id: p.editPhaser };
      }
      this.echo = { text: this.note ? `${text}: ${this.note}` : text, error: false };
      this.note = undefined;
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

  // ------------------------------------------------------------- pools ----

  /** Store / Call / Edit of the pools the screen runs (POOLS[kind].screen).
   * Copy, Move, Delete and Label are the same for every pool: engine edits
   * for show pools, `uiPool` below for views, macros and layouts. */
  private verbs: Partial<Record<PoolKind, { call?: (id: number, depth: number) => unknown; store?: (id: number | undefined, name?: string) => unknown; edit?: (id: number) => unknown }>> = {
    view: {
      call: (id) => screens.recall(id),
      store: (id, name) => screens.act({ op: 'store', id, name }),
      edit: (id) => screens.act({ op: 'edit', id }),
    },
    macro: {
      call: (id, depth) => this.runMacro(id, depth),
      // MA3 Store Macro n: a new macro, opened to write its lines.
      store: (id) => this.editMacro(need(id, 'Macro')),
      edit: (id) => this.editMacro(id),
    },
    layout: {
      // MA3: selects the layout; Layout views set to "Selected" follow, fixed ones keep theirs.
      call: (id) => { if (!readLayouts(engine.show?.ui).some((l) => l.id === id)) throw new Error(`no layout ${id}`); screens.selectLayout(id); },
      store: (id, name) => this.storeLayout(need(id, 'Layout'), name),
      // Selects it, so Layout views set to "Selected" show it; an empty slot gets an empty layout first (MA3).
      edit: async (id) => {
        const ls = readLayouts(engine.show?.ui);
        if (!ls.some((l) => l.id === id)) await this.saveLayouts([...ls, { id, name: `Layout ${id}`, items: [] }].sort((x, y) => x.id - y.id));
        screens.selectLayout(id);
      },
    },
    shape: {
      call: (id) => this.callShape(id),
      // The edited phaser's step timing and curves as a shape.
      store: async (id, name) => { await phaserEdit.storeShape(need(id, 'Shape'), name); shapeEdit.choose(id!); },
      edit: (id) => { if (!shapeOf(engine.show, id)) throw new Error(`no shape ${id}`); shapeEdit.choose(id); },
    },
    group: { edit: (id) => { screens.popup = { kind: 'group', id }; } },
    matricks: {
      call: (id) => matricks.call(id),
      store: (id, name) => matricks.store(need(id, 'MAtricks'), name),
      edit: (id) => { screens.popup = { kind: 'matricks-edit', id }; },
    },
    appearance: {
      // MA3: an appearance opens its editor whatever you do with it.
      call: (id) => { screens.popup = { kind: 'appearance', id }; },
      store: (id) => { screens.popup = { kind: 'appearance', id: need(id, 'Appearance') }; },
      edit: (id) => { screens.popup = { kind: 'appearance', id }; },
    },
  };

  async pool(a: PoolAction, depth = 0) {
    const word = POOLS[a.kind].word;
    if (a.op === 'copy' || a.op === 'move' || a.op === 'delete' || a.op === 'label') return this.uiPool(a);
    const v = this.verbs[a.kind];
    if (a.op === 'store') { if (!v?.store) throw new Error(`can't store a ${word}`); return v.store(a.id, a.name); }
    const f = v?.[a.op];
    if (!f) throw new Error(`can't ${a.op} a ${word}`);
    return f(a.id, depth);
  }

  /** The ui-map pools as lists: what Copy / Move / Delete / Label change. Views go
   * through the screen, which knows locks and view buttons. */
  private uiLists = {
    macro: { list: () => this.macros, save: (l: Macro[]) => this.saveMacros(l) },
    layout: { list: () => readLayouts(engine.show?.ui), save: (l: Layout[]) => this.saveLayouts(l) },
  };

  private async uiPool(a: Extract<PoolAction, { op: 'copy' | 'move' | 'delete' | 'label' }>) {
    const word = POOLS[a.kind].word;
    if (a.kind === 'view') {
      if (a.op === 'delete') return screens.deleteViews(a.ids);
      if (a.op === 'label') return screens.label(a.id, a.name);
      if (a.ids && a.ids.length > 1) {
        const moves = screens.copyViews(a.ids, a.to, a.op === 'move', a.overwrite);
        if (moves.length) await this.follow({ kind: 'view', moves: moves.map(([x, y]) => [String(x), String(y)]) });
        return;
      }
      const ids = screens.views.map((v) => v.id);
      const moves: [number, number][] = a.op === 'move' && a.id !== a.to ? (ids.includes(a.to) ? netMoves(shiftMoves(ids, a.id, a.to, Math.max(...ids) + 1)) : [[a.id, a.to]]) : [];
      const onButton = screens.screen.buttons.indexOf(a.id);
      screens.copyView(a.id, a.to, a.op === 'move', a.overwrite);
      if (moves.length) await this.follow({ kind: 'view', moves: moves.map(([x, y]) => [String(x), String(y)]) });
      // Move View renumbers the view in the pool; its view button keeps it, so the
      // view bar looks the same. Say so, and how to move the button instead.
      if (a.op === 'move' && moves.length) {
        this.note = `now View ${a.to} in the pool${onButton >= 0 ? `, still on ViewButton ${screens.number}.${onButton + 1}. To move the button: Move ViewButton ${screens.number}.${onButton + 1} At <button>, or Move, tap the button, tap the other` : ''}`;
      }
      return;
    }
    if (a.kind !== 'macro' && a.kind !== 'layout') throw new Error(`${word}: not a screen pool`);
    const L = this.uiLists[a.kind] as unknown as { list: () => { id: number; name?: string }[]; save: (l: { id: number; name?: string }[]) => Promise<unknown> };
    if (a.op === 'delete') return void (await L.save(deleteInList(L.list(), word, a.ids)));
    if (a.op === 'label') return void (await L.save(labelInList(L.list(), word, a.id, a.name || (a.kind === 'layout' ? `Layout ${a.id}` : ''))));
    const r = a.ids && a.ids.length > 1 ? copyManyInList(L.list(), word, a.ids, a.to, a.op === 'move', a.overwrite) : copyInList(L.list(), word, a.id, a.to, a.op === 'move', a.overwrite);
    await L.save(r.list);
    if (r.moves.length) await this.follow({ kind: a.kind, moves: r.moves.map(([x, y]) => [String(x), String(y)]) });
  }

  /** After a Move: what points at the moved objects in the ui map follows
   * (layout elements, Layout windows, looks of macros / views / layouts). */
  async follow(f: Follow) {
    const ls = readLayouts(engine.show?.ui);
    const next = followInLayouts(ls, f);
    if (next.some((l, i) => l !== ls[i])) await this.saveLayouts(next);
    const nums = new Map(f.moves.map(([a, b]) => [Number(a), Number(b)]));
    if (f.kind === 'layout') screens.followLayouts(nums);
    if (f.kind === 'appearance') {
      const ms = followLooks(this.macros, f);
      if (ms.some((m, i) => m !== this.macros[i])) await this.saveMacros(ms);
      screens.followLooks(nums);
    }
  }

  private saveLayouts(next: Layout[]) { layoutHistory.track(readLayouts(engine.show?.ui), next); return engine.send({ cmd: 'set_ui', key: 'layouts', value: next.length ? next : null }); }

  private async editMacro(id: number) {
    if (!this.macros.some((m) => m.id === id)) await this.putMacro({ id, name: `Macro ${id}`, lines: [] });
    screens.popup = { kind: 'macro', id };
  }

  /** Store Layout 2: the selection into that layout (new or added to). */
  private async storeLayout(id: number, name?: string) {
    const ls = readLayouts(engine.show?.ui);
    const one = ls.find((l) => l.id === id);
    const sel = engine.snap?.state.programmer.selection ?? [];
    // MA3 stores anything empty: no selection makes an empty layout.
    let l: Layout = one ?? { id, name: `Layout ${id}`, items: arrange('grid', sel) };
    if (one && sel.length) {
      const add = sel.filter((f) => !one.items.some((i) => String(i.fixture) === String(f)));
      const at = freeRow(one);
      if (add.length) l = place(one, arrange('row', add, at.x, at.y));
    }
    if (name) l = { ...l, name };
    await this.saveLayouts(one ? ls.map((x) => (x.id === l.id ? l : x)) : [...ls, l].sort((x, y) => x.id - y.id));
  }

  /** Assign Group 1 At Layout 2: the object becomes an element of the layout. */
  async layout(a: LayoutAction) {
    const ls = readLayouts(engine.show?.ui);
    if (a.op === 'copyElements') return this.copyLayoutElements(a, ls);
    const one = ls.find((l) => l.id === a.id);
    if (!one) throw new Error(`no layout ${a.id}`);
    const at = freeRow(one), e = nextElem(one);
    await this.saveLayouts(ls.map((x) => (x.id === a.id ? { ...one, items: [...one.items, { e, obj: a.obj, x: at.x + 1, y: at.y }] } : x)));
  }

  /** Copy / Move Layout 1.3 Thru 1.8 At Layout 2 (lib/layouts copyElements). */
  private async copyLayoutElements(a: Extract<LayoutAction, { op: 'copyElements' }>, ls: Layout[]) {
    const dst = ls.find((l) => l.id === a.to);
    if (!dst) throw new Error(`no layout ${a.to}`);
    const taken = new Map<number, Set<number>>();
    const src: LayoutItem[] = [];
    for (const f of a.from) {
      const l = ls.find((x) => x.id === f.layout);
      if (!l) throw new Error(`no layout ${f.layout}`);
      if (f.layout === a.to && a.move) continue;
      const want = new Set(f.e);
      const its = l.items.filter((i) => i.e !== undefined && want.has(i.e));
      for (const i of its) { if (!taken.has(l.id)) taken.set(l.id, new Set()); taken.get(l.id)!.add(i.e!); }
      src.push(...its);
    }
    if (!src.length) throw new Error('no elements there');
    const { layout } = copyElements(dst, src);
    const out = ls.map((l) => {
      if (l.id === a.to) return layout;
      const gone = a.move ? taken.get(l.id) : undefined;
      return gone ? { ...l, items: l.items.filter((i) => i.e === undefined || !gone.has(i.e)) } : l;
    });
    await this.saveLayouts(out);
  }

  /** Shape n: calls the shape on the edited phaser or the selection. */
  private async callShape(id: number) {
    const sh = shapeOf(engine.show, id);
    if (!sh) throw new Error(`no shape ${id}`);
    if (!(await phaserEdit.callShape(sh))) throw new Error('select fixtures first: a shape starts a phaser on the selection');
    shapeEdit.choose(id);
  }

  /**
   * One tap on a pool tile, the same in every pool window. With nothing
   * typed: an empty tile does nothing (Store, then tap, fills it; Moriz
   * 14 Dec), a full one runs its `fallback` (or calls it). With something typed, the tile
   * completes the line (Store / Delete / Copy … Macro 3), as on MA3.
   */
  poolTap(kind: PoolKind, id: number, empty: boolean, fallback?: () => void) {
    const words = `${POOLS[kind].word} ${id}`;
    // MA3 Lock: a locked view ignores a Delete left armed: the tap just recalls it.
    if (kind === 'view' && screens.isLocked(id) && /^del/i.test(this.line.trim()) && !/\d/.test(this.line)) {
      this.line = '';
      try { screens.recall(id); this.echo = { text: `View ${id} is locked: Delete dropped, switched to it`, error: false }; }
      catch (e) { this.fail((e as Error).message); }
      return;
    }
    return this.object(words, empty ? () => {} : fallback);
  }

  // ------------------------------------------------------- appearances ----

  /** Assign Appearance n At …: looks of ui-map objects (macros, views, layouts, elements); `gone`: deleted ones come off. */
  private async appearance(a: AppearanceAction, gone?: number[]) {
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
    if (JSON.stringify(next) === JSON.stringify(ls)) return;
    // Looks of deleted appearances coming off is no step of the layout editor's Undo.
    if (gone?.length) await engine.send({ cmd: 'set_ui', key: 'layouts', value: next.length ? next : null });
    else await this.saveLayouts(next);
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

  /** Runs a macro's lines in order; "Wait n" pauses, Execute off only types
   * the line. Stops at the first error. `depth` counts macros calling macros along one chain. */
  async runMacro(id: number, depth = 0, macro?: Macro) {
    const m = macro ?? this.macros.find((x) => x.id === id);
    if (!m) throw new Error(`no macro ${id}`);
    if (depth >= 4) throw new Error('macros call each other too deep');
    this.runningMacros = [...this.runningMacros, id];
    this.stopping.delete(id);
    try {
      for (const [i, line] of m.lines.entries()) {
        if (this.stopping.has(id)) break;
        const cmd = line.cmd.trim();
        if (!cmd) continue;
        const wait = waitSeconds(cmd);
        if (wait !== null) { await new Promise((r) => setTimeout(r, wait * 1000)); continue; }
        // MA3 Execute off: the line waits on the command line for a tap or Please.
        if (!line.execute) { this.line = cmd; continue; }
        if (!(await this.run(cmd, true, depth + 1))) throw new Error(`Macro ${id} line ${i + 1}: ${this.echo.text}`);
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
  async store(ask: StoreAsk, mode: 'merge' | 'overwrite' | 'remove' | 'second', opts: { cueOnly?: boolean; skipTracked?: boolean; scope?: PresetScope; filter?: PresetKind[] } = {}) {
    try {
      if (ask.kind === 'cue') {
        // Create second cue: no number, the engine stores the next whole cue.
        await engine.send({ cmd: 'store_cue', sequence: ask.sequence, ...(mode === 'second' ? {} : { number: ask.number, mode }), ...sourceOf(),
          ...(opts.cueOnly ? { cue_only: true } : {}), ...(opts.skipTracked ? { skip_tracked: true } : {}), ...(shieldOf()), ...(opts.filter?.length ? { filter: opts.filter } : {}), ...(ask.name ? { name: ask.name } : {}) });
        if (ask.second && mode !== 'second') this.oneCueChoice[ask.sequence] = mode;
        const e = this.editing;
        if (e && e.sequence === ask.sequence && e.number === ask.number) await this.endEdit();
        this.echo = { text: `${mode === 'second' ? `Store Sequence ${ask.sequence} /CreateSecondCue` : `Store Cue ${ask.number} /${mode}`}${opts.cueOnly ? ' /cueonly' : ''}${opts.skipTracked ? ' /skiptracked' : ''}${(opts.filter ?? []).map((f) => ` /${f}`).join('')}`, error: false };
      } else {
        await engine.send({ cmd: 'store_preset', preset: ask.preset, mode, ...sourceOf(), ...(storePrefs.get().matricks === false ? { matricks: false } : {}), ...(opts.scope ? { scope: opts.scope } : {}), ...(ask.name ? { name: ask.name } : {}) });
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

  /** Carries out the Delete pop-up's choice. */
  async deleteWith(ok: boolean) {
    const a = this.deleteAsk;
    this.deleteAsk = null;
    if (a && ok) await this.run(`${a.text} /force`);
    else if (a) this.echo = { text: `${a.text}: cancelled`, error: false };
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

  /** A lasso with only + or - on the command line (MA3: - then a lasso takes fixtures out). */
  get lassoMode(): 'add' | 'remove' { return /^(fixture\s*|fix\s*|f\s*)?-$/i.test(this.line.trim()) ? 'remove' : 'add'; }
  /** The lasso did it: the + or - is used up, and the echo says what happened. */
  lassoDone(ids: (number | string)[], mode: 'add' | 'remove') {
    if (/^(fixture\s*|fix\s*|f\s*)?[+-]$/i.test(this.line.trim())) this.line = '';
    if (ids.length) this.echo = { text: `Lasso: ${mode === 'remove' ? '-' : '+'} Fixture ${ids.join(' + ')}`, error: false };
  }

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
      this.askLabel(words, (ctx && currentName(ctx, words)) ?? '');
      return;
    }
    // MA3 Copy / Move: the first tap is the source, the second the target
    // (it fills in At and runs).
    const verb0 = toks[0]?.toLowerCase() ?? '';
    const copying = ['copy', 'cop', 'co', 'move', 'mov', 'mo'].includes(verb0);
    const hasAt = toks.some((t) => /^(at|@)$/i.test(t));
    // Copy, tap, Thru (or + / -), tap: the tap ends the range of sources
    // (MA3); the next tap is the target.
    const kind = words.split(/\s+/)[0]?.toLowerCase();
    if (copying && !hasAt && toks.length > 2 && /^(thru|through|t|\+|-)$/i.test(toks[toks.length - 1]) && !!kind && kind.startsWith(toks[1].toLowerCase())) {
      this.type(words.split(/\s+/).slice(1).join(' '));
      this.echo = { text: `${this.line}: now tap where they go`, error: false };
      return;
    }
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
