<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { scrollbar, followCurrent } from '../lib/scrollbar';
  // Sequence sheet (MA3 name; was the Cue sheet of the v4 "Cue sheet" board
  // until 13 Dec, when it replaced the playback-only Sequence sheet too):
  // the cue list of one sequence, the lines of the selected cue (recipes,
  // MA3 Show Recipes) and the cue settings. Sequence settings are not here:
  // they are a pop-up from the title bar's Settings or Edit Sequence n (MA3),
  // so a tap meant for a cue never changes the whole sequence.
  // Window setting Panels: all, Lines only, or the cue list only (the calm
  // playback list; with Tap again = Go to, a tap on the selected cue goes there).
  // Layout (Moriz 20 Dec, after MA3's Content sheet): cue list on the left,
  // the Values panel on the right showing the selected cue as Lines (recipes),
  // Content (fixtures x attributes, what the cue stores and tracks) or Cue
  // settings. The title bar's Values button hides it; the list then takes
  // the whole width and shows more columns. Drag the divider to share the
  // width. On a small window the panel slides over the list.
  // "Blind edit" is MA3's Edit Cue: the
  // cue goes into the programmer, Blind is on and Preview shows the cue, so
  // the stage keeps what it had until Store.
  import { engine } from '../lib/engine.svelte';
  import { sourceOf, ui } from '../lib/ui.svelte';
  import { linePhaser } from '../lib/phaser';
  import type { WindowSettings } from '../lib/layout';
  import { presetAddress, type Cue, type CueLine, type FixtureId, type PresetKind, type Sequence, type Show, type Trigger } from '../lib/types';
  import { FEATURE_GROUPS } from '../lib/attributes';
  import { cmpFid, parts } from '../lib/fixtureId';
  import { sizeClass, cellsContext, layoutPx } from '../lib/winSize';
  import { presetMatricksText } from '../lib/presetMatricks';
  const presetOf = (s: Show, l: CueLine) => ('preset' in l.content ? s.presets.find((x) => x.id === (l.content as { preset: number }).preset) : undefined);
  import { isRecipe, matricksText } from '../lib/recipe';
  import { tick } from 'svelte';
  import RecipeLine from '../components/RecipeLine.svelte';
  import PickDropdown, { type PickSpec } from '../components/PickDropdown.svelte';
  import LineCellDropdown from '../components/LineCellDropdown.svelte';
  import { appearanceSpec } from '../lib/pickSpecs';
  import { holdAction } from '../lib/swipey.svelte';
  import { clearCell, withCell, type LineCell } from '../lib/lineCells';
  import { recook, why } from '../lib/recook.svelte';
  import { calc } from '../lib/calc.svelte';
  import { focus as valueFocus, stepper } from '../lib/focus.svelte';
  import { listSelect, tapSel, type ListSelectOptions } from '../lib/listSelect';
  import { screens } from '../lib/screen.svelte';
  import Look from '../components/Look.svelte';
  import { findLook } from '../lib/appearance';
  import { cueNum } from '../lib/execDisplay';
  import CueContent from '../components/CueContent.svelte';

  let { settings = {}, winId, onset }: { settings?: WindowSettings; winId?: string; /** In the sequence editor (no window): keeps what the window settings would. */ onset?: (s: WindowSettings) => void } = $props();
  const setWin = (s: WindowSettings) => (winId ? screens.setWindowSettings(winId, s) : onset?.(s));

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  // Fixed sequence from the settings, else MA3's selected sequence (link "Selected").
  const seqId = $derived(typeof settings.sequence === 'number' ? settings.sequence : ui.selectedSequence);
  const seq = $derived(show?.sequences.find((s) => s.id === seqId) ?? null);
  const pb = $derived(snap?.playbacks.find((p) => p.sequence === seqId) ?? null);
  // Window settings: which panels show, and what a tap on a selected cue does.
  const panels = $derived<'all' | 'lines' | 'list'>(settings.panels === 'lines' || settings.panels === 'list' ? settings.panels : 'all');
  // Title-bar Values toggle (window setting `lines`, its old name).
  const side = $derived(panels !== 'list' && settings.lines !== false);
  const listOnly = $derived(panels === 'list');
  const showCueSet = $derived(panels === 'all');
  const tapGoto = $derived(settings.tap === 'goto');
  // MA3 Link LastGo (window setting `link`): each Go selects the cue it went to.
  const lastGo = $derived(settings.link === 'lastgo');
  let lastIdx: number | undefined;
  $effect(() => {
    const i = pb?.cue_index;
    if (!lastGo || i === undefined || i === lastIdx) { lastIdx = i; return; }
    lastIdx = i;
    const c = seq?.cues[i];
    if (c) pick(c);
  });
  // Content's Cue Only (MA3 Content sheet toggle): edits keep the next cue as it was.
  let cueOnly = $state(false);
  // Big touch rows (window setting `rows`, default big).
  const big = $derived(settings.rows !== 'normal');
  // What the Values panel shows (window setting `view`, kept with the window).
  type PanelView = 'lines' | 'content' | 'cue';
  const view = $derived<PanelView>(settings.view === 'content' || (settings.view === 'cue' && showCueSet) ? settings.view : 'lines');
  // Lines or Content, whichever was shown last: where Cue settings goes back to.
  const lastView = $derived<'lines' | 'content'>(settings.lastView === 'content' ? 'content' : 'lines');
  const setView = (v: PanelView) => setWin({ view: v, ...(v === 'cue' ? {} : { lastView: v }), ...(side ? {} : { lines: true }) });
  let showTracked = $state(true);

  // The selected cue is shared (ui.selectedCue, per sequence): every window
  // showing this sequence follows it (MA3 link Selected).
  const selNo = {
    get v(): number | null { return seq ? ui.selectedCue[seq.id] ?? null : null; },
    set v(n: number | null) { if (seq) ui.selectedCue[seq.id] = n; },
  };
  let selLine = $state<number | null>(null);
  // The edited cue wins; else keep the tapped cue while it exists; else the running one, else the first.
  const cue = $derived.by<Cue | null>(() => {
    if (!seq) return null;
    const ed = ui.editing?.sequence === seq.id ? ui.editing.number : null;
    const want = ed ?? selNo.v;
    return seq.cues.find((c) => c.number === want) ?? (pb ? seq.cues[pb.cue_index] : seq.cues[0]) ?? null;
  });
  const editing = $derived(!!ui.editing && ui.editing.sequence === seq?.id && ui.editing.number === cue?.number);
  const line = $derived(cue && selLine !== null ? cue.lines[selLine] ?? null : null);

  function pick(c: Cue) { selNo.v = c.number; selNos = [c.number]; selLine = null; }
  // Several cues can be selected (shared list gestures, lib/listSelect):
  // drag, Ctrl/Cmd, Shift. `cue` stays the one tapped last; Fade and Delay
  // edits go to every selected cue.
  let selNos = $state<number[]>([]);
  let anchor: string | null = null;
  const picked = $derived.by(() => {
    const have = new Set(seq?.cues.map((c) => c.number) ?? []);
    const s = selNos.filter((n) => have.has(n));
    return cue && !s.includes(cue.number) ? [cue.number] : s.length ? s : cue ? [cue.number] : [];
  });
  // Another cue (edited from the command line, renumbered …): no line selected.
  let lastCue: number | undefined;
  $effect(() => { const n = cue?.number; if (n !== lastCue) { lastCue = n; selLine = null; } });

  // ---- text for the tables
  function target(s: Show, l: CueLine) {
    if ('group' in l.target) { const id = l.target.group; return `Group ${id} ${s.groups.find((g) => g.id === id)?.name ?? ''}`; }
    const f = [...l.target.fixtures].sort(cmpFid);
    // Runs read as MA3 ranges: 101 Thru 104, 301.1 Thru 301.10.
    const next = (a: FixtureId, b: FixtureId) => {
      const x = parts(a), y = parts(b);
      return x.cell === 0 && y.cell === 0 ? y.fixture === x.fixture + 1 : x.fixture === y.fixture && x.cell > 0 && y.cell === x.cell + 1;
    };
    const runs: string[] = [];
    for (let i = 0; i < f.length; ) {
      let j = i;
      while (j + 1 < f.length && next(f[j], f[j + 1])) j++;
      runs.push(j > i ? `${f[i]} Thru ${f[j]}` : `${f[i]}`);
      i = j + 1;
    }
    return `Fixture ${runs.join(' + ')}`;
  }
  function content(s: Show, l: CueLine) {
    const c = l.content;
    if ('preset' in c) { const p = s.presets.find((x) => x.id === c.preset); return p ? `Preset ${presetAddress(p)} ${p.name}` : `Preset ${c.preset}`; }
    if ('phaser' in c) return `Phaser ${c.phaser.name}`;
    if ('release' in c) return c.release.length ? `Release ${c.release.join(' · ')}` : 'Release (all)';
    return Object.entries(c.values).map(([a, v]) => `${a} ${Math.round(v * 100)}`).join(' · ');
  }
  /** Line time; individual per-fixture times show as their range ("0…3"). */
  const tm = (l: CueLine, k: 'fade' | 'delay') => {
    if (l[k] !== undefined) return String(l[k]);
    const v = Object.values(l.timing ?? {}).map((t) => t[k]).filter((x): x is number => x !== undefined);
    if (!v.length) return '';
    const lo = Math.min(...v), hi = Math.max(...v);
    return lo === hi ? String(lo) : `${lo}…${hi}`;
  };
  /** Line time column: the line's own, else a recipe fan ("0 → 2"), else per-fixture times. */
  const lineTm = (l: CueLine, k: 'fade' | 'delay') => {
    const f = l.matricks?.[k];
    if (l[k] === undefined && f && !Object.values(l.timing ?? {}).some((t) => t[k] !== undefined)) return f[0] === f[1] ? String(f[0]) : `${f[0]} → ${f[1]}`;
    return tm(l, k);
  };
  const trig = (t: Trigger) => (t.kind === 'wait' ? `Wait ${t.seconds}` : t.kind === 'follow' ? 'Follow' : 'Go');
  const num = (v: number) => String(Math.round(v * 100) / 100);
  // MA3 split time: "0/5" = in 0 s, out 5 s (intensity going down); a
  // plain "2" when the out time follows the in time.
  const outOf = (c: Cue, k: 'fade' | 'delay') => (k === 'fade' ? c.out_fade : c.out_delay);
  const tsplit = (c: Cue, k: 'fade' | 'delay') => { const o = outOf(c, k); return o == null ? num(c[k]) : `${num(c[k])}/${num(o)}`; };

  // ---- sending
  const run = async (c: Record<string, unknown>) => {
    try { return await engine.send({ cmd: 'edit', ...c } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  // Every selected cue in one edit (one Oops step), as MA3 edits all selected cells.
  const updPicked = async (f: Record<string, unknown>) => {
    if (!seq) return;
    const nums = picked.length ? picked : cue ? [cue.number] : [];
    if (!nums.length) return;
    const edits = nums.map((number) => ({ op: 'update_cue', sequence: seq!.id, number, ...f }));
    if (edits.length === 1) return run(edits[0]);
    try { return await engine.send({ cmd: 'edit_batch', edits } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  const sendEdits = async (edits: Record<string, unknown>[]) => {
    if (!edits.length) return;
    if (edits.length === 1) return run(edits[0]);
    try { return await engine.send({ cmd: 'edit_batch', edits } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  // With several cues selected, a line edit goes to the same line number in
  // each of them (Moriz, 14 Dec), as one edit (one Oops). Other cues get only
  // the parts that changed; cues without that line are left alone.
  const otherCues = (i: number) => (seq && cue ? picked.filter((n) => n !== cue!.number)
    .map((n) => seq!.cues.find((c) => c.number === n)).filter((c): c is Cue => !!c && i < c.lines.length) : []);
  function changedParts(prev: CueLine, next: CueLine, other: CueLine): CueLine {
    const o = { ...other } as Record<string, unknown>;
    const a = prev as unknown as Record<string, unknown>, b = next as unknown as Record<string, unknown>;
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      if (JSON.stringify(a[k]) === JSON.stringify(b[k])) continue;
      if (k in b) o[k] = structuredClone(b[k]); else delete o[k];
    }
    return o as unknown as CueLine;
  }
  function putLine(i: number, prev: CueLine, next: CueLine) {
    if (!seq || !cue) return;
    const id = seq.id;
    return sendEdits([{ op: 'put_cue_line', sequence: id, number: cue.number, index: i, line: next },
      ...otherCues(i).map((c) => ({ op: 'put_cue_line', sequence: id, number: c.number, index: i, line: changedParts(prev, next, c.lines[i]) }))]);
  }

  // + Add cue / + Add line take two taps (Moriz 19 Dec: too easy to hit): the
  // first selects the row ("Tap again to add"), the second adds. No pop-up.
  // MA3 has no one-tap add row. Anything else, or 4 s, takes the arm away.
  let armed = $state<'cue' | 'line' | 'prog' | null>(null);
  let armTimer: ReturnType<typeof setTimeout> | undefined;
  function armed2(k: 'cue' | 'line' | 'prog', run: () => void) {
    clearTimeout(armTimer);
    if (armed === k) { armed = null; run(); return; }
    armed = k;
    armTimer = setTimeout(() => (armed = null), 4000);
  }
  $effect(() => () => clearTimeout(armTimer));

  // ---- sequence buttons
  // The "+ Add cue" row (MA3: the empty row at the end of the sheet): the next
  // whole cue number; Store puts the programmer in, or an empty cue when it is empty.
  async function addCue() {
    if (!seq) return;
    const n = Math.floor(seq.cues.at(-1)?.number ?? 0) + 1;
    try { await engine.send({ cmd: 'store_cue', sequence: seq.id, number: n, ...sourceOf() }); selNo.v = n; selNos = [n]; selLine = null; }
    catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  // The Off row (MA3 OffCue): its fade is the sequence's off fade; its
  // trigger (none → Follow → Wait) turns the sequence off after the last cue.
  const offTrig = (q: Sequence) => { const t = q.off_trigger; return !t || t.kind === 'go' ? '' : trig(t); };
  function cycleOffTrigger(q: Sequence, at: Element) {
    const t = q.off_trigger?.kind ?? 'go';
    if (t === 'go') return void run({ op: 'update_sequence', id: q.id, off_trigger: { kind: 'follow' } });
    if (t === 'follow') {
      const id = q.id;
      return void calc.open({ title: `Sequence ${id} Off cue wait`, kind: 'time', value: 2, min: 0, unit: 's', anchor: at.getBoundingClientRect(),
        apply: (v) => run({ op: 'update_sequence', id, off_trigger: { kind: 'wait', seconds: v } }) });
    }
    void run({ op: 'update_sequence', id: q.id, off_trigger: { kind: 'go' } });
  }
  function offFade(at: Element) {
    if (!seq) return;
    const id = seq.id;
    calc.open({ title: `Sequence ${id} Off fade`, kind: 'time', value: seq.off_fade, min: 0, unit: 's', anchor: at.getBoundingClientRect(),
      apply: (v) => run({ op: 'update_sequence', id, off_fade: v }) });
  }
  // Label: the Label tile of the cue settings, or the command line where that panel is hidden.
  function label() {
    if (!cue || !seq) return;
    if (!showCueSet) { ui.line = `Label Sequence ${seq.id} Cue ${cue.number} `; setTimeout(() => document.getElementById('cmdline')?.focus()); return; }
    field = 'name'; setView('cue');
  }

  // ---- lines
  const isEmptyProgrammer = () => { const p = engine.snap?.state.programmer; return !p || (Object.keys(p.values ?? {}).length === 0 && !(p.lines ?? []).length); };
  // The add row under the lines has two halves (Moriz 31 Dec): Empty line adds an
  // empty recipe line and opens its Selection list (MA3 Edit Cue > Recipes: add a
  // line, then pick Selection / Values / MAtricks); From programmer puts the
  // programmer in as new lines at the end (append: a merge changes or replaces
  // lines and may add none).
  async function addEmptyLine() {
    if (!cue || !seq) return;
    const at = cue.lines.length;
    try {
      await engine.send({ cmd: 'edit', op: 'put_cue_line', sequence: seq.id, number: cue.number, line: { target: { fixtures: [] }, content: { values: {} } } } as never);
      openNew = at;
    } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  async function addProgrammer() {
    if (!cue || !seq || noProg) return;
    try { await engine.send({ cmd: 'store_cue', sequence: seq.id, number: cue.number, mode: 'append', ...sourceOf() }); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  /** Why From programmer has nothing to add ('' = it has). While the cue is edited the programmer holds the cue itself. */
  const noProg = $derived(editing ? 'The programmer holds this cue while you edit it: use Store' : isEmptyProgrammer() ? 'The programmer is empty' : '');
  // The line editor pop-up (boards 17A/17B).
  let lineEdit = $state(false);
  /** A line Add line just made: select it and open the editor once the show has it. */
  let openNew = $state<number | null>(null);
  /** The line editor is showing a line Add line just made. */
  let freshLine = $state<number | null>(null);
  $effect(() => { if (openNew !== null && cue && cue.lines.length > openNew) { const at = openNew; freshLine = at; openNew = null; tick().then(() => openCell(at, 'sel')); } });
  $effect(() => { if (openNew === null && (selLine === null || !line)) lineEdit = false; });
  async function cook() {
    if (!cue || !seq) return;
    const what = selLine !== null ? `line ${selLine + 1} of Cue ${cueNum(cue.number)}` : `Cue ${cueNum(cue.number)}`;
    try {
      const id = seq.id, i = selLine;
      if (i === null) await engine.send({ cmd: 'edit', op: 'cook', sequence: id, number: cue.number } as never);
      else await sendEdits([cue.number, ...otherCues(i).map((c) => c.number)].map((number) => ({ op: 'cook', sequence: id, number, line: i })));
      selLine = null;
      ui.echo = { text: `Cook ${what}: its recipe lines are fixed values now`, error: false };
    } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  function delLine() {
    if (!cue || !seq || selLine === null) return;
    const id = seq.id, i = selLine;
    sendEdits([cue.number, ...otherCues(i).map((c) => c.number)].map((number) => ({ op: 'delete_cue_line', sequence: id, number, index: i }))).then(() => (selLine = null));
  }
  /** A line's own fade or delay; undefined = follow the cue's time again. */
  function lineTime(i: number, key: 'fade' | 'delay', n: number | undefined) {
    const l0 = cue?.lines[i];
    if (!cue || !seq || !l0 || (n !== undefined && !(n >= 0))) return;
    const l: CueLine = { ...l0 };
    if (n === undefined) delete l[key]; else l[key] = n;
    // The line time replaces per-fixture times of that kind (they would win
    // over it); empty = follow the cue's time again.
    if (l.timing) {
      const t: NonNullable<CueLine['timing']> = {};
      for (const [f, x] of Object.entries(l.timing)) { const y = { ...x }; delete y[key]; if (Object.keys(y).length) t[f as keyof typeof t] = y; }
      if (Object.keys(t).length) l.timing = t; else delete l.timing;
    }
    putLine(i, l0, l);
  }
  // A line's Fade / Delay cell opens the calculator on the first tap (and
  // selects the line), so several lines can be timed one after the other.
  // It is the focused value too: a browse encoder steps it by 0.1 s.
  function openLineTime(i: number, key: 'fade' | 'delay', at: Element) {
    if (!cue || !seq) return;
    selLine = i;
    const sq = seq.id, num0 = cue.number, steps = stepper(0.01);
    const many = picked.length > 1 ? ` (${picked.length} cues)` : '';
    const title = `Line ${i + 1} ${key === 'fade' ? 'Fade' : 'Delay'}${many}`;
    const here = () => (seq?.id === sq && cue?.number === num0 ? cue.lines[i] : undefined);
    const cur = () => { const l = here(); return l ? l[key] ?? (parseFloat(tm(l, key)) || (cue?.[key] ?? 0)) : 0; };
    valueFocus.set({ id: `line:${sq}:${num0}:${i}:${key}`, label: title, text: () => `${num(cur())} s`,
      turn: (d) => { const n = steps(d); if (n && here()) lineTime(i, key, Math.max(0, Math.round((cur() + n * 0.1) * 100) / 100)); },
      calc: () => openLineTime(i, key, at) });
    const clear = { label: 'Cue time', run: () => { if (here()) lineTime(i, key, undefined); } };
    calc.open({ title, kind: 'time', value: cur(), min: 0, unit: 's', anchor: at.getBoundingClientRect(),
      apply: (v) => { if (here()) lineTime(i, key, v); }, clear, specials: [clear] });
  }

  // ---- settings tiles: tap to type a value, Enter or leaving the field stores it.
  let field = $state<string | null>(null);
  /** `was`: what the field showed when it opened. Leaving it unchanged stores nothing,
   *  so a click away never writes one cue's name over all the selected cues. */
  function commit(key: string, raw: string, was?: string) {
    field = null;
    if (!cue || !seq) return;
    if (was !== undefined && raw === was) return;
    const n = parseFloat(raw);
    switch (key) {
      case 'fade': case 'delay': if (n >= 0) updPicked({ [key]: n }); break;
      case 'name': updPicked({ name: raw }); break;
      case 'note': updPicked({ note: raw }); break;
      case 'wait': if (n >= 0) updPicked({ trigger: { kind: 'wait', seconds: n } }); break;
    }
  }
  function cycleTrigger(c: Cue | null = cue) {
    if (!c) return;
    const t = c.trigger;
    updPicked({ trigger: t.kind === 'go' ? { kind: 'follow' } : t.kind === 'follow' ? { kind: 'wait', seconds: 2 } : { kind: 'go' } });
  }
  // MA3 Assert: None, Assert (tracked values with their own timing), X-Assert (with this cue's timing).
  const ASSERT_TEXT: Record<NonNullable<Cue['assert']>, string> = { none: 'None', assert: 'Assert', x_assert: 'X-Assert' };
  const ASSERTS = ['none', 'assert', 'x_assert'] as const;
  const nextAssert = (c: Cue) => ASSERTS[(ASSERTS.indexOf(c.assert ?? 'none') + 1) % ASSERTS.length];
  // MA3 Break: null = none, [] = every attribute, else these feature groups.
  const breakText = (c: Cue) => c.break == null ? '' : c.break.length ? c.break.map((k) => FEATURE_GROUPS.find((g) => g.kind === k)?.name ?? k).join(', ') : 'All';
  function setBreak(v: PresetKind[] | null) { updPicked({ break: v }); }
  function toggleBreak(c: Cue, k: PresetKind) {
    const cur = c.break?.length ? c.break : [];
    const next = cur.includes(k) ? cur.filter((x) => x !== k) : [...cur, k];
    setBreak(next.length ? next : null);
  }
  const keys = (e: KeyboardEvent, key: string, was?: string) => {
    if (e.key === 'Enter') commit(key, (e.currentTarget as HTMLInputElement).value, was);
    if (e.key === 'Escape') field = null;
  };
  // A freshly shown field takes focus so the keyboard comes up.
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };

  // Times and numbers open the calculator (MA3 time calculator: s, m:s,
  // frames; D H M S F keys) instead of an on-screen keyboard.
  const TIME_KEYS = new Set(['fade', 'delay', 'wait']);
  function openCalc(key: string, title: string, value: number, at?: Element) {
    // Also the focused value: a browse encoder steps it by 0.1 s, on this cue only.
    const num0 = cue?.number, steps = stepper(0.01);
    const cur = () => (key === 'wait' ? (cue?.trigger.kind === 'wait' ? cue.trigger.seconds : 0) : cue?.[key as 'fade' | 'delay']) ?? 0;
    if (TIME_KEYS.has(key)) valueFocus.set({ id: `cue:${seq?.id}:${num0}:${key}`, label: title, text: () => `${num(cur())} s`,
      turn: (d) => { const n = steps(d); if (n && cue?.number === num0) commit(key, String(Math.max(0, Math.round((cur() + n * 0.1) * 100) / 100))); },
      calc: () => openCalc(key, title, cur()) });
    const split = (key === 'fade' || key === 'delay') && cue ? key : null;
    calc.open({
      title, kind: TIME_KEYS.has(key) ? 'time' : 'number', value, min: 0, unit: 's',
      anchor: at?.getBoundingClientRect(),
      apply: (v) => commit(key, String(v)),
      // MA3 in/out: 0/5, 2/ (in only), /5 (out only); a plain time links out to in.
      ...(split && cue ? {
        text: outOf(cue, split) == null ? undefined : tsplit(cue, split),
        split: (inV: number | undefined, out: number | null | undefined) => {
          const f: Record<string, unknown> = {};
          if (inV !== undefined) f[split] = inV;
          if (out !== undefined) f[split === 'fade' ? 'out_fade' : 'out_delay'] = out;
          updPicked(f);
        },
      } : {}),
    });
  }
  // Out Fade / Out Delay alone: a time sets it, Link (or "Same as In") makes
  // it follow the in time again (MA3 "None").
  function openOut(k: 'out_fade' | 'out_delay', c: Cue, many: string, at: Element) {
    const inK = k === 'out_fade' ? 'fade' : 'delay';
    calc.open({
      title: `Cue ${cueNum(c.number)} Out ${inK === 'fade' ? 'Fade' : 'Delay'}${many}`, kind: 'time', value: c[k] ?? c[inK], min: 0, unit: 's',
      anchor: at.getBoundingClientRect(),
      apply: (v) => updPicked({ [k]: v }),
      specials: [{ label: 'Same as In', sub: 'link', run: () => updPicked({ [k]: null }) }],
    });
  }
  // Tap a selected cue again (or right-click it): Fade / Delay open the
  // calculator for all selected cues, Name labels it (MA3: tap a selected cell again to edit).
  function editCell(c: Cue, target: Element) {
    const k = target.closest<HTMLElement>('td[data-k]')?.dataset.k;
    const many = picked.length > 1 ? ` (${picked.length} cues)` : '';
    if (k === 'fade' || k === 'delay') openCalc(k, `Cue ${cueNum(c.number)} ${k === 'fade' ? 'Fade' : 'Delay'}${many}`, c[k], target);
    else if (k === 'out_fade' || k === 'out_delay') openOut(k, c, many, target);
    else if (k === 'name') label();
    else if (k === 'trig') cycleTrigger(c);
    else if (k === 'assert') updPicked({ assert: nextAssert(c) });
    else if (k === 'release') updPicked({ release: !c.release });
    else if (k === 'brk') cueDd = { make: breakSpec, at: target.getBoundingClientRect(), k: 'BREAK' };
  }
  // Lines: one at a time (Up / Down / Edit line act on one); tap it again,
  // or right-click, to edit it.
  // MA3 recipe sheet: tap a selected line's Selection / Values / MAtricks cell again
  // (or right-click it) and pick from a dropdown right there; other cells open the line editor.
  const CELL_OF: Record<string, LineCell> = { target: 'sel', content: 'val', mx: 'mx' };
  const CELL_TITLE: Record<LineCell, string> = { sel: 'Selection', val: 'Values', mx: 'MAtricks' };
  let cellPick = $state<{ i: number; cell: LineCell; at: DOMRect } | null>(null);
  function editLineCell(i: number, target: Element | null | undefined) {
    const td = target?.closest<HTMLElement>('td[data-k]');
    const cell = td ? CELL_OF[td.dataset.k ?? ''] : undefined;
    selLine = i;
    if (cell && td) { cellPick = { i, cell, at: td.getBoundingClientRect() }; }
    else lineEdit = true;
  }
  function openCell(i: number, cell: LineCell) {
    const k = Object.keys(CELL_OF).find((x) => CELL_OF[x] === cell);
    const td = document.querySelector<HTMLElement>(`tr.ln[data-sel="${i}"] td[data-k="${k}"]`)
      ?? document.querySelector<HTMLElement>(`tr.ln[data-sel="${i}"]`);
    if (!td) return;
    selLine = i; cellPick = { i, cell, at: td.getBoundingClientRect() };
  }
  async function pickCell(words: string | null) {
    const cp = cellPick;
    if (!cp || !cue || !seq || !engine.show) return;
    const l0 = cue.lines[cp.i];
    if (!l0) { cellPick = null; return; }
    const l = words === null ? clearCell(l0, cp.cell) : withCell(engine.show, l0, cp.cell, words);
    if (!l) return;
    cellPick = null;
    await putLine(cp.i, l0, l);
    // A new line goes on to Values once its Selection is set.
    if (freshLine === cp.i && cp.cell === 'sel' && 'values' in l.content && !Object.keys(l.content.values).length) {
      await tick();
      openCell(cp.i, 'val');
    } else if (cp.cell !== 'sel') freshLine = null;
  }
  // A command waiting on the line, then a tap on a line: Delete and Cook act on
  // that line, any other verb (Store, Update, Edit …) on its cue (MA3: key, then tap).
  function lineCommand(i: number) {
    const verb = ui.line.trim().split(/\s+/)[0]?.toLowerCase() ?? '';
    if (!verb || !cue || !seq) return false;
    selLine = i;
    if (verb.startsWith('del')) { const n = cue.number; ui.line = ''; delLine(); ui.echo = { text: `Delete line ${i + 1} of Cue ${n}`, error: false }; return true; }
    if (verb === 'cook') { ui.line = ''; void cook(); return true; }
    void ui.object(`Sequence ${seq.id} Cue ${cue.number}`);
    return true;
  }
  // Drag a line onto another row to move it there (replaces Up / Down).
  let dropAt = $state<number | null>(null);
  const lineSel: ListSelectOptions = {
    cursorExtra: '[data-cur]',
    order: () => cue?.lines.map((_, i) => String(i)) ?? [],
    tap: (k, _m, target) => {
      const i = Number(k);
      if (lineCommand(i)) return;
      const tk = target?.closest<HTMLElement>('td[data-k]');
      if (tk && (tk.dataset.k === 'fade' || tk.dataset.k === 'delay')) return openLineTime(i, tk.dataset.k, tk);
      if (selLine === i) editLineCell(i, target); else selLine = i;
    },
    mark: () => { const l = selLine; return () => { selLine = l; dropAt = null; }; },
    drag: (range, _a, start) => { selLine = Number(start); dropAt = Number(range.at(-1)); },
    dragEnd: (a, b) => {
      dropAt = null;
      const from = Number(a), to = Number(b);
      if (!cue || !seq || from === to) return;
      run({ op: 'move_cue_line', sequence: seq.id, number: cue.number, from, to }).then(() => (selLine = to));
    },
    edit: (k, target) => editLineCell(Number(k), target),
  };
  const cueSel: ListSelectOptions = {
    cursorExtra: '[data-cur]',
    order: () => seq?.cues.map((c) => String(c.number)) ?? [],
    tap: (k, m, target) => {
      const c = seq?.cues.find((x) => String(x.number) === k);
      if (!c) return;
      // A command waiting on the line (Store, Label, Delete, Goto, Copy …),
      // then a cue: the cue completes it (MA3), here in this sheet's sequence.
      // Store on an existing cue opens the Store options pop-up.
      if (seq && ui.line.trim()) { pick(c); void ui.object(`Sequence ${seq.id} Cue ${c.number}`); return; }
      const r = tapSel(cueSel.order(), { keys: picked.map(String), anchor }, k, m);
      if (r.edit && anchor === null) anchor = k; // Shift-tap ranges from here next
      // Several selected: a tap on a cell that can't be edited (Cue number, Lines …)
      // keeps only that cue; editable cells still edit them all. A tap on Name
      // also just keeps that cue (Moriz, 14 Dec: a click must not start renaming
      // every selected cue); right-click or the Label tile renames them all.
      const k0 = target.closest<HTMLElement>('td[data-k]')?.dataset.k;
      if (r.edit && picked.length > 1 && (!k0 || k0 === 'name')) {
        selNos = [c.number]; anchor = k; selNo.v = c.number; selLine = null; return;
      }
      if (r.edit) {
        // Tap again = Go to (the playback list, as the old Sequence sheet did), else edit the cell.
        if (tapGoto) { const i = seq?.cues.indexOf(c) ?? -1; if (seq && i >= 0) void engine.fire({ cmd: 'goto', sequence: seq.id, cue: i }); return; }
        selNo.v = c.number; editCell(c, target); return;
      }
      selNos = r.sel.keys.map(Number); anchor = r.sel.anchor;
      if (selNos.length) { selNo.v = selNos.includes(c.number) ? c.number : selNos.at(-1)!; selLine = null; }
    },
    mark: () => { const s = selNos, a = anchor, n = selNo.v, l = selLine; return () => { selNos = s; anchor = a; selNo.v = n; selLine = l; }; },
    drag: (range, _a, start) => { selNos = range.map(Number); anchor = start; selNo.v = selNos.at(-1) ?? selNo.v; selLine = null; },
    edit: (k, target) => {
      const c = seq?.cues.find((x) => String(x.number) === k);
      if (!c) return;
      if (!picked.includes(c.number)) pick(c); else selNo.v = c.number;
      editCell(c, target);
    },
  };

  const calcTitle = (_key: string) => `Cue ${cue?.number ?? ''}`;
  // A tile with `dd` opens it in Pult's Dropdown: on tap when it has no `tap`
  // (Appearance, Break), on hold or right-click when tap cycles (Trigger, Assert).
  type Tile = { k: string; v: string; key?: string; raw?: string; hint?: string; numeric?: boolean; tap?: () => void; on?: boolean; dd?: () => PickSpec };
  let cueDd = $state<{ make: () => PickSpec; at: DOMRect; k: string } | null>(null);
  let holdAt: DOMRect | null = null;
  const optSpec = (title: string, opts: [string, string][], cur: string, set: (id: string) => void): PickSpec =>
    ({ title, numbers: false, choices: opts.map(([id, label]) => ({ words: id, no: '', name: label, on: id === cur })), onpick: (w) => w != null && set(w) });
  const forCues = () => (picked.length > 1 ? ` · ${picked.length} cues` : cue ? ` · cue ${cueNum(cue.number)}` : '');
  // MA3 cue Appearance (cue sheet Appearance column): on every picked cue.
  const setCueLook = (n: number | null) => seq && run({ op: 'set_appearance', targets: picked.map((number) => ({ kind: 'cue', sequence: seq.id, number })), appearance: n });
  $effect(() => { if (!seq?.tracking && cueDd?.k === 'BREAK') cueDd = null; });
  // MA3 Break: None, All, or feature groups (toggles, the list stays open).
  const breakSpec = (): PickSpec => {
    const c = cue;
    return { title: `Break${forCues()}`, numbers: false, multi: true, none: true, noneOn: c?.break == null,
      choices: [{ words: '*', no: '', name: 'All', on: c?.break != null && !c.break.length },
        ...FEATURE_GROUPS.map((g) => ({ words: g.kind, no: '', name: g.name, on: !!c?.break?.includes(g.kind) }))],
      onpick: (w) => { if (!c) return; if (w == null) setBreak(null); else if (w === '*') setBreak([]); else toggleBreak(c, w as PresetKind); } };
  };
  // Name / Note of several selected cues: when they differ the field starts
  // empty ("Mixed"), and only what is typed goes to all of them.
  const pickedCues = $derived(seq ? picked.map((n) => seq!.cues.find((c) => c.number === n)).filter((c): c is Cue => !!c) : []);
  function textTile(key: string, vals: string[], own: string, what: string) {
    const mixed = vals.length > 1 && vals.some((v) => v !== vals[0]);
    return mixed ? { v: `Mixed · ${vals.length} cues`, key, raw: '', hint: `Mixed · type to set all ${vals.length}` }
      : { v: own || '–', key, raw: own };
  }
  const cueTiles = $derived<Tile[]>(cue ? [
    { k: 'TRIGGER', v: trig(cue.trigger), tap: () => cycleTrigger(),
      dd: () => optSpec(`Trigger${forCues()}`, [['go', 'Go'], ['follow', 'Follow'], ['wait', 'Wait (Trig time)']], cue?.trigger.kind ?? 'go',
        (k) => updPicked({ trigger: k === 'wait' ? { kind: 'wait', seconds: cue?.trigger.kind === 'wait' ? cue.trigger.seconds : 2 } : { kind: k as 'go' | 'follow' } })) },
    { k: 'FADE', v: `${tsplit(cue, 'fade')} s`, key: 'fade', raw: String(cue.fade), numeric: true },
    { k: 'DELAY', v: `${tsplit(cue, 'delay')} s`, key: 'delay', raw: String(cue.delay), numeric: true },
    { k: 'LABEL', ...textTile('name', pickedCues.map((c) => c.name), cue.name, 'names') },
    { k: 'TRIG TIME', v: cue.trigger.kind === 'wait' ? `${cue.trigger.seconds} s` : 'none', key: 'wait', raw: cue.trigger.kind === 'wait' ? String(cue.trigger.seconds) : '2', numeric: true },
    { k: 'NOTE', ...textTile('note', pickedCues.map((c) => c.note ?? ''), cue.note ?? '', 'notes') },
    { k: 'APPEARANCE', v: (() => { const l = findLook(engine.show, cue.appearance); return l ? `${l.id} ${l.name}` : 'None'; })(), on: cueDd?.k === 'APPEARANCE',
      dd: () => appearanceSpec(engine.show, `Appearance${forCues()}`, cue?.appearance, 'None', setCueLook) },
    // MA3 Block / Unblock (tracking only): restate tracked values, or drop
    // values that only repeat what tracks in.
    // MA3 cue tracking settings (Sequence sheet columns Assert, Release, Break).
    ...(seq?.tracking ? [
      { k: 'ASSERT', v: ASSERT_TEXT[cue.assert ?? 'none'], on: (cue.assert ?? 'none') !== 'none', tap: () => updPicked({ assert: nextAssert(cue) }),
        dd: () => optSpec(`Assert${forCues()}`, ASSERTS.map((a) => [a, ASSERT_TEXT[a]]), cue?.assert ?? 'none', (a) => updPicked({ assert: a as NonNullable<Cue['assert']> })) },
      { k: 'RELEASE', v: cue.release ? 'Yes · starts clean' : 'No', on: !!cue.release, tap: () => updPicked({ release: !cue.release }) },
      { k: 'BREAK', v: breakText(cue) || 'None', on: cueDd?.k === 'BREAK' || cue.break != null, dd: breakSpec },
      { k: 'BLOCK', v: 'Restate', tap: () => run({ op: 'block_cue', sequence: seq.id, number: cue.number }) },
      { k: 'UNBLOCK', v: 'Drop repeats', tap: () => run({ op: 'unblock_cue', sequence: seq.id, number: cue.number }) },
    ] : []),
  ] : []);

  // ---- size (boards 15A-C)
  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(sizeClass(W, H, 340) === 'small' ? 'small' : 'large');
  // Narrow (under 640 px wide): the Values panel slides over the list
  // instead of sitting next to it. Height does not matter here.
  const over = $derived(W < 640);
  // The divider between list and Values panel (window setting `split` = the
  // list's share of the width, 0 = 36 %). Double-click resets it.
  let dragSplit = $state<number | null>(null);
  const share = $derived(dragSplit ?? (typeof settings.split === 'number' && settings.split > 0 ? Math.min(0.7, Math.max(0.2, settings.split)) : 0.36));
  function splitDown(e: PointerEvent) {
    const bar = e.currentTarget as HTMLElement, box = bar.parentElement?.getBoundingClientRect();
    if (!box || e.button !== 0) return;
    e.preventDefault(); e.stopPropagation();
    bar.setPointerCapture(e.pointerId);
    const at = (x: number) => Math.min(0.7, Math.max(0.2, (x - box.left) / box.width));
    const move = (ev: PointerEvent) => { dragSplit = at(ev.clientX); };
    const up = () => {
      bar.removeEventListener('pointermove', move); bar.removeEventListener('pointerup', up); bar.removeEventListener('pointercancel', up);
      if (dragSplit !== null) setWin({ split: Math.round(dragSplit * 1000) / 1000 });
      dragSplit = null;
    };
    bar.addEventListener('pointermove', move); bar.addEventListener('pointerup', up); bar.addEventListener('pointercancel', up);
  }

  // Every column shows; the tables scroll sideways when they do not fit.
  // In / Out fade and delay as their own columns (MA3 Sequence sheet with
  // condensed timing off, dot2 cue list). Out shows dim while it follows In.
  type CueCol = 'no' | 'name' | 'trig' | 'fade' | 'out_fade' | 'delay' | 'out_delay' | 'lines' | 'assert' | 'release' | 'brk' | 'note' | 'look';
  // Assert, Release and Break only with tracking (they change what tracks).
  const CUE_ALL: CueCol[] = ['no', 'name', 'trig', 'fade', 'out_fade', 'delay', 'out_delay', 'lines', 'assert', 'release', 'brk', 'note', 'look'];
  const TRACK_COLS = new Set<CueCol>(['assert', 'release', 'brk']);
  const CUE_ORDER = $derived(CUE_ALL.filter((k) => seq?.tracking || !TRACK_COLS.has(k)));
  const CUE_HEAD: Record<CueCol, string> = { no: 'Cue', name: 'Name', trig: 'Trig', fade: 'In Fade', out_fade: 'Out Fade', delay: 'In Delay',
    out_delay: 'Out Delay', lines: 'Lines', assert: 'Assert', release: 'Release', brk: 'Break', note: 'Note', look: 'Appearance' };
  // MA3 recipe columns: Selection, Values, MAtricks, Fade, Delay.
  type LineCol = 'no' | 'target' | 'content' | 'mx' | 'fade' | 'delay';
  const LINE_ORDER: LineCol[] = ['no', 'target', 'content', 'mx', 'fade', 'delay'];
  const LINE_HEAD: Record<LineCol, string> = { no: '#', target: 'Selection', content: 'Values', mx: 'MAtricks', fade: 'Fade', delay: 'Delay' };
  // Width of the Values panel: the rest of the window (86 % when it slides over).
  const panelW = $derived(over ? W * 0.86 : W * (1 - share));
  // The cue list shows every column and scrolls sideways (Moriz 20 Dec);
  // the cue number stays pinned on the left.
  const cueCols = $derived(CUE_ORDER);
  // The add row's halves stay in view while the lines scroll sideways: they are
  // as wide as the visible part of the table (without the scrollbar rail).
  let addW = $state(0);
  function innerWidth(node: HTMLElement) {
    const set = () => { addW = Math.floor(node.clientWidth - (parseFloat(getComputedStyle(node).paddingRight) || 0)); };
    const ro = new ResizeObserver(set);
    ro.observe(node); set();
    return { destroy: () => ro.disconnect() };
  }
  // Lines show every column too and scroll sideways (no +N button).
  const lineCols = LINE_ORDER;
</script>


{#snippet cueList(s: Show, q: Sequence)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scroll" use:scrollbar use:followCurrent={{ key: `${q.id}:${pb?.cue_index}`, auto: settings.follow !== 'off' }}
    onclick={(e) => { if (e.target === e.currentTarget && picked.length > 1) { const n = selNo.v ?? picked[0]; selNos = [n]; anchor = String(n); } }}><table>
    <thead><tr>{#each cueCols as k (k)}<th class:pin={k === 'no'}>{CUE_HEAD[k]}</th>{/each}</tr></thead>
    <tbody use:listSelect={cueSel}>
      {#each q.cues as c, i (c.number)}
        <tr class:cur={pb?.cue_index === i} class:lrn={picked.includes(c.number)} data-sel={String(c.number)}>
          {#each cueCols as k (k)}
            {#if k === 'no'}<td class="m pin">{#if recook.isStale(q.id, c.number)}<span class="ood" title="Out of date: {why(s, [recook.of(q.id, c.number)!])}">!</span>{/if}{#if snap?.state.loaded?.[String(q.id)] === c.number}<span class="ld" title="Loaded: the next Go / Flash / Temp starts here (MA3 Load)">L</span>{/if}{cueNum(c.number)}</td>
            {:else if k === 'name'}<td class="nm" data-k="name">{#if c.lines.some(isRecipe)}{@render pot()}{/if}{c.name}</td>
            {:else if k === 'trig'}<td class="ed" data-k="trig" class:edt={!tapGoto && picked.includes(c.number)}>{trig(c.trigger)}</td>
            {:else if k === 'fade' || k === 'delay'}<td class="m ed" data-k={k} class:edt={!tapGoto && picked.includes(c.number)}>{cueCols.includes(k === 'fade' ? 'out_fade' : 'out_delay') ? num(c[k]) : tsplit(c, k)}</td>
            {:else if k === 'out_fade' || k === 'out_delay'}{@const o = c[k]}{@const linked = o == null}<td class="m ed" class:dim={linked} data-k={k} class:edt={!tapGoto && picked.includes(c.number)} title={linked ? 'Same as In' : ''}>{num(o ?? c[k === 'out_fade' ? 'fade' : 'delay'])}</td>
            {:else if k === 'lines'}<td class="m">{c.lines.length}</td>
            {:else if k === 'assert'}<td class="ed" data-k="assert" class:edt={!tapGoto && picked.includes(c.number)}>{(c.assert ?? 'none') === 'none' ? '' : ASSERT_TEXT[c.assert!]}</td>
            {:else if k === 'release'}<td class="ed" data-k="release" class:edt={!tapGoto && picked.includes(c.number)}>{c.release ? 'Yes' : ''}</td>
            {:else if k === 'brk'}<td class="ed nm" data-k="brk" class:edt={!tapGoto && picked.includes(c.number)}>{breakText(c)}</td>
            {:else if k === 'look'}{@const l = findLook(s, c.appearance)}<td class="lkc">{#if l}<span class="lks"><Look look={l} inset={1} /></span>{l.name || l.id}{/if}</td>
            {:else}<td class="note">{c.note ?? ''}</td>{/if}
          {/each}
        </tr>
      {/each}
      <!-- MA3 OffCue: Off plays it; its fade is the off fade. Tap = sequence settings. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <tr class="offc" data-cur="off" onclick={(e) => { const td = (e.target as Element).closest<HTMLElement>('td'); if (td?.dataset.k === 'fade') offFade(td); else if (td?.dataset.k === 'trig') cycleOffTrigger(q, td); else screens.popup = { kind: 'sequence', id: q.id, settings: true }; }}>
        {#each cueCols as k (k)}
          {#if k === 'no'}<td class="m offn pin">Off</td>{:else if k === 'name'}<td class="dim">Off cue</td>{:else if k === 'trig'}<td data-k="trig" title="Follow / Wait: the sequence turns itself off after the last cue">{offTrig(q)}</td>{:else if k === 'fade'}<td class="m" data-k="fade">{num(q.off_fade)}</td>{:else}<td></td>{/if}
        {/each}
      </tr>
      {#if !listOnly}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <tr class="addr" class:arm={armed === 'cue'} data-cur="add" onclick={() => armed2('cue', addCue)}><td class="pin"></td><td colspan={cueCols.length - 1}><span class="plus">+</span> {armed === 'cue' ? 'Tap again to add a cue' : 'Add cue'}</td></tr>
      {/if}
    </tbody>
  </table></div>
{/snippet}

{#snippet linesTable(s: Show)}
  <div class="scroll" use:scrollbar use:innerWidth><table>
    <thead><tr>{#each lineCols as k (k)}<th>{LINE_HEAD[k]}</th>{/each}</tr></thead>
    <tbody use:listSelect={lineSel}>
      {#if cue}
        {#each cue.lines as l, i}
          <tr class="ln" class:lrn={selLine === i} class:drop={dropAt === i && selLine !== i} data-sel={String(i)}>
            {#each lineCols as k (k)}
              {#if k === 'no'}<td class="m">{i + 1}</td>
              {:else if k === 'target'}{@const st = seq && cue ? recook.of(seq.id, cue.number) : null}<td class="nm pk" data-k="target" class:oodc={!!st?.lines.includes(i)}>{#if st?.lines.includes(i)}<span class="ood" title="Out of date">!</span>{/if}{#if isRecipe(l)}{@render pot()}{/if}{target(s, l)}</td>
              {:else if k === 'content'}<td class="nm pk" data-k="content" class:phz={!!linePhaser(s, l)}>{content(s, l)}</td>
              {:else if k === 'mx'}<td class="nm pk" data-k="mx">{#if l.matricks_pool !== undefined}<span class="yl">MAtricks {l.matricks_pool} {(s.matricks ?? []).find((x) => x.id === l.matricks_pool)?.name ?? ''}</span>{:else if l.matricks}<span class="yl">{matricksText(l.matricks, !lineCols.includes('delay'))}</span>{:else if 'preset' in l.content && presetMatricksText(presetOf(s, l))}<span class="dim" title="From the preset">{presetMatricksText(presetOf(s, l))}</span>{:else}<span class="dim">–</span>{/if}</td>
              {:else}<td class="m" data-k={k}>{lineTm(l, k)}</td>{/if}
            {/each}
          </tr>
        {/each}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <tr class="addr two"><td colspan={lineCols.length}><div class="halves" style="width:{addW}px">
          <div class="half" role="button" tabindex="-1" class:arm={armed === 'line'} data-cur="add" onclick={() => armed2('line', addEmptyLine)} title="Adds an empty line: pick a group, preset, MAtricks"><span class="plus">+</span> {armed === 'line' ? 'Tap again' : 'Empty line'}</div>
          <div class="half" role="button" tabindex="-1" class:arm={armed === 'prog' && !noProg} class:off={!!noProg} aria-disabled={!!noProg} data-cur="add-prog" onclick={() => { if (noProg) ui.echo = { text: noProg, error: false }; else armed2('prog', addProgrammer); }} title={noProg || 'Adds the programmer as new lines at the end'}><span class="plus">+</span> {armed === 'prog' && !noProg ? 'Tap again' : 'From programmer'}</div>
        </div></td></tr>
      {/if}
    </tbody>
  </table></div>
{/snippet}

{#snippet splitter()}
  <!-- Drag to share the width between cue list and Values panel; double-click = 36 % again. -->
  <div class="split" class:on={dragSplit !== null} role="separator" aria-orientation="vertical" aria-label="Drag to resize the cue list"
    title="Drag to resize · double-click: reset" onpointerdown={splitDown}
    ondblclick={() => setWin({ split: 0 })}><span class="grip"></span></div>
{/snippet}

{#snippet pot()}
  <svg class="pot" viewBox="0 0 12 11" role="img" aria-label="recipe"><title>Recipe: cooked at Store (group fixtures, preset attributes); preset values stay linked</title><path d="M1 3h10M2 3v5a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2V3M0 4.5h1M11 4.5h1M4 1.5c0-1 1-1 1 0M7 1.5c0-1 1-1 1 0" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>
{/snippet}

{#snippet tiles(list: Tile[], cols = 4)}
  <div class="grid4" style="grid-template-columns:repeat({cols},minmax(0,1fr))">
    {#each list as t (t.k)}
      {#if t.key && field === t.key}
        <label class="tile sel"><span class="n">{t.k}</span>
          <input use:focus class:m={t.numeric} inputmode={t.numeric ? 'decimal' : 'text'} value={t.raw} placeholder={t.hint}
            onkeydown={(e) => keys(e, t.key!, t.raw)} onblur={(e) => field === t.key && commit(t.key!, e.currentTarget.value, t.raw)} /></label>
      {:else}
        <button type="button" class="tile" class:on={t.on} aria-haspopup={t.dd ? 'listbox' : undefined}
          use:holdAction={t.dd ? () => holdAt && t.dd && (cueDd = { make: t.dd, at: holdAt, k: t.k }) : null}
          onpointerdown={(e) => { if (t.dd) holdAt = e.currentTarget.getBoundingClientRect(); }}
          onclick={(e) => (t.tap ? t.tap() : t.dd ? (cueDd = { make: t.dd, at: e.currentTarget.getBoundingClientRect(), k: t.k }) : t.numeric && t.key ? openCalc(t.key, `${calcTitle(t.key)} ${t.k[0]}${t.k.slice(1).toLowerCase()}`, parseFloat(t.raw ?? '0') || 0, e.currentTarget) : (field = t.key ?? null))}><span class="n">{t.k}</span><span class="l">{t.v}</span></button>
      {/if}
    {/each}
  </div>
{/snippet}


{#snippet cueHead(q: Sequence)}
  <!-- The sequence's own row (same height as the Values top row, so the two
       read as one band): name left, Settings (sequence settings) right. -->
  {@const ood = recook.stale.filter((c) => c.sequence === q.id)}
  <div class="qhead">
    <div class="vcue">
      <b>{onset ? 'Cues' : `Sequence ${q.id}`}</b>
      <span class="vnm">{onset ? '' : `${q.name} · `}{q.cues.length} cue{q.cues.length === 1 ? '' : 's'}</span>
    </div>
    {#if ood.length}<span class="oodbar"><span class="ood">!</span>{ood.length}<button type="button" class="tb" onclick={() => recook.update(ood)}>Update all</button></span>{/if}
    {#if ui.editing}<button type="button" class="vt yl" onclick={() => ui.endEdit()}>End blind edit</button>{/if}
    {#if !onset}<button type="button" class="vt" title="Sequence settings" onclick={() => (screens.popup = { kind: 'sequence', id: q.id, settings: true })}><span class="iw"><Icon n="settings" /> Settings</span></button>{/if}
  </div>
{/snippet}



{#snippet viewPanel(s: Show, q: Sequence)}
  <!-- Top row (Moriz 20 Dec): the cue left; Lines | Content and Cue settings
       together on the right (Cue settings tapped again goes back). -->
  <div class="vbar">
    <div class="vcue">
      <b>{cue ? `Cue ${cueNum(cue.number)}` : 'No cue'}{#if seq && cue && recook.of(seq.id, cue.number)}{@const st = recook.of(seq.id, cue.number)!}<span class="ood" title="Out of date: {why(s, [st])}">!</span>{/if}</b>
      <span class="vnm">{#if editing}<span class="yl">Blind edit{pb ? ` · output on cue ${cueNum(pb.cue_number)}` : ''}</span>{:else}{cue?.name || ' '}{/if}</span>
    </div>
    <div class="vbtns">
      <div class="vdbl" role="tablist">
        <button type="button" role="tab" class="vt" class:on={view === 'lines'} aria-selected={view === 'lines'} onclick={() => setView('lines')}>Lines</button>
        <button type="button" role="tab" class="vt" class:on={view === 'content'} aria-selected={view === 'content'} onclick={() => setView('content')}>Content</button>
      </div>
      {#if showCueSet}<button type="button" class="vt vset" class:on={view === 'cue'} aria-pressed={view === 'cue'} title="Settings of the selected cue"
      onclick={() => setView(view === 'cue' ? lastView : 'cue')}>Cue settings</button>{/if}
    </div>
  </div>
  {#if view === 'lines'}{@render linesTable(s)}
  {:else if view === 'content'}<CueContent sequence={q.id} number={cue?.number ?? null} tracking={q.tracking} bind:tracked={showTracked} bind:cueOnly line={selLine} onshowline={(n, i) => { const c = q.cues.find((x) => x.number === n); if (c) { pick(c); selLine = i; setView('lines'); } }} />
  {:else}<div class="tscroll" use:scrollbar>{@render tiles(cueTiles, Math.max(2, Math.floor(panelW / 150)))}</div>{/if}
{/snippet}
<!-- A tap anywhere else takes the Add arm away. -->
<svelte:document onpointerdown={(e) => { if (armed && !(e.target as Element).closest?.('tr.addr')) armed = null; }} />
<div class="root" class:big bind:clientWidth={rawW} bind:clientHeight={rawH}>
{#if !seq || !show}
  <div class="empty dim">No sequence. Store a cue (Store Cue 1) or pick a sequence in the window settings.</div>
{:else}
  <div class="side">
    <section class="left" style={side && !over ? `flex: 0 0 ${(share * 100).toFixed(1)}%` : ''}>
      {@render cueHead(seq)}
      {@render cueList(show, seq)}
    </section>
    {#if side}
      {#if !over}{@render splitter()}{/if}
      <section class="right" class:over>{@render viewPanel(show, seq)}</section>
    {/if}
  </div>
{/if}
</div>
{#if cueDd && cue}<PickDropdown at={cueDd.at} spec={cueDd.make} onclose={() => (cueDd = null)} />{/if}
{#if cellPick && cue && engine.show && cue.lines[cellPick.i]}
  {#key `${cellPick.i}:${cellPick.cell}`}<LineCellDropdown at={cellPick.at} title="Line {cellPick.i + 1} · {CELL_TITLE[cellPick.cell]}" show={engine.show} line={cue.lines[cellPick.i]} cell={cellPick.cell}
    none={cellPick.cell === 'mx' && cue.lines[cellPick.i].matricks_pool !== undefined}
    onpick={pickCell} ontype={pickCell} onclose={() => { cellPick = null; freshLine = null; }} />{/key}
{/if}
{#if lineEdit && line && cue && seq && show && selLine !== null}
  <RecipeLine {show} sequence={seq.id} number={cue.number} index={selLine} {line} count={cue.lines.length} compact={size !== 'large'}
    label={(l, part) => (part === 'target' ? target(show, l) : content(show, l))}
    onput={(l) => putLine(selLine!, line, l)}
    onclose={() => (lineEdit = false)} onnav={(i) => (selLine = i)} />
{/if}


<style>
  .root { height: 100%; min-height: 0; position: relative; }
  /* Cue list left, Values panel right (Moriz 20 Dec). */
  .side { height: 100%; display: flex; min-height: 0; position: relative; }
  .left { flex: 1; display: flex; flex-direction: column; min-width: 0; overflow: hidden; }
  .right { flex: 1; min-width: 0; display: flex; flex-direction: column; background: #161616; }
  /* Small: the panel slides over the list, the cue numbers stay visible. */
  .right.over { position: absolute; top: 44px; right: 0; bottom: 0; width: 86%; z-index: 3; border-left: 1px solid #4a4a4a; box-shadow: -8px 0 24px rgba(0, 0, 0, .7); }
  /* The divider: a 10 px touch strip with a grip in the middle. */
  .split { flex: none; width: 10px; margin: 0 -4px; position: relative; z-index: 2; cursor: col-resize; touch-action: none;
    display: grid; place-items: center; background: linear-gradient(90deg, #0000 4px, #3a3a3a 4px, #3a3a3a 6px, #0000 6px); }
  .split .grip { width: 4px; height: 36px; border-radius: 2px; background: #666; }
  .split:hover .grip, .split.on .grip { background: var(--sel); }
  .qhead { flex: none; display: flex; align-items: center; gap: 2px; height: 44px; padding: 0 4px; border-bottom: 1px solid #333; background: #1d1d1d; min-width: 0; }
  .qhead .vcue { flex: 1; margin-right: 6px; }
  .qhead .vt { flex: none; min-width: 76px; }
  .vbar { flex: none; display: flex; align-items: center; gap: 10px;
    height: 44px; padding: 0 4px; border-bottom: 1px solid #333; background: #1d1d1d; }
  .vcue { flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: center; line-height: 1.2; padding-left: 4px; white-space: nowrap; overflow: hidden; }
  .vcue b { color: #e8e8e8; font-size: 14px; font-weight: 600; }
  .vnm { color: var(--dim); font-size: 11px; overflow: hidden; text-overflow: ellipsis; }
  /* Double button: two joined halves, the shown one lit. */
  .vbtns { flex: none; display: flex; gap: 6px; }
  .vdbl { display: flex; }
  .vdbl .vt { min-width: 92px; border-radius: 0; }
  .vdbl .vt:first-child { border-radius: 2px 0 0 2px; }
  .vdbl .vt:last-child { border-radius: 0 2px 2px 0; border-left: 0; }
  .vset { min-width: 110px; }
  .vt { height: 34px; padding: 0 12px; border: 1px solid #3a3a3a; background: #222; color: #bdbdbd; border-radius: 2px; font-size: 12px; white-space: nowrap; }
  .vt.on { background: #2b2a14; color: var(--sel); border-color: #6b6420; }
  /* Cue number column stays put while the list scrolls sideways. */
  th.pin, td.pin { position: sticky; left: 0; z-index: 1; background: var(--win); }
  th.pin { z-index: 3; background: #171717; }
  tr.cur td.pin { background: #16201a; }
  tr.lrn td.pin { background: var(--sel-bg); }
  tr.offc td.pin { background: #161616; }
  .root.big { --row: 36px; }
  .root.big :global(td) { height: 36px; font-size: 14px; }
  .root.big :global(th) { height: 30px; font-size: 12px; }
  .tscroll { flex: 1; min-height: 0; overflow: auto; }
  .tb { height: 20px; padding: 0 7px; border: 1px solid #3a3a3a; background: #262626; color: #d6d6d6; border-radius: 2px; font-size: 10px; flex: none; }
  .tb:disabled { opacity: .35; }
  td.nm { max-width: 240px; overflow: hidden; text-overflow: ellipsis; }
  tr.offc td { background: #161616; border-top: 1px solid #333; color: #a9a9a9; cursor: pointer; }
  tr.offc td.offn { color: #c98b8b; font-size: 11px; }
  /* + Add cue / + Add line: a plain row in white, like MA3's add row (Moriz picked, 13 Dec). */
  tr.addr td { color: #e6e6e6; cursor: pointer; height: 34px; border-top: 1px solid #2a2a2a; border-bottom: 0; }
  tr.addr:hover td { color: var(--sel); }
  tr.addr.arm td { color: var(--run); background: #16301c; }
  tr.addr.two td, tr.addr.two:hover td { padding: 0; color: #e6e6e6; }
  .halves { position: sticky; left: 0; display: flex; height: 100%; min-height: 34px; }
  .half { flex: 1 1 0; min-width: 0; padding: 0 8px; display: flex; align-items: center; white-space: nowrap; overflow: hidden; }
  .half + .half { border-left: 1px solid #2a2a2a; }
  .half:hover { color: var(--sel); }
  .half.off { color: #6a6a6a; }
  .half.arm { color: var(--run); background: #16301c; }
  .plus { font-size: 16px; line-height: 1; margin-right: 4px; }
  tr.ln.drop td { box-shadow: inset 0 2px var(--sel); }
  .scroll { flex: 1; min-height: 0; min-width: 0; max-width: 100%; overflow: auto; touch-action: pan-x pan-y; }
  tr { cursor: pointer; }
  tr.lrn td { background: var(--sel-bg); color: var(--sel); }
  /* Fade / Delay of the selected cue: tap again to type a time. */
  tr.lrn td.edt { text-decoration: underline dotted; text-underline-offset: 3px; cursor: pointer; }
  .note { color: var(--dim); max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
  .lkc { white-space: nowrap; }
  .lks { position: relative; display: inline-block; width: 22px; height: 14px; vertical-align: -2px; margin-right: 6px; background: #363636; overflow: hidden; }
  .pot { width: 12px; height: 11px; vertical-align: -1px; margin-right: 4px; color: var(--run); flex: none; }
  td.phz { color: var(--phaser); }
  .yl { color: var(--sel); }
  tr.lrn td.pk::after { content: ' ▾'; color: var(--dim); }
  .rec { display: inline-flex; align-items: center; gap: 2px; }
  .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .grid4 .tile { height: 50px; }
  .tile.on .l { color: var(--run); }
  .tile input { width: 100%; height: 24px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .empty { margin: 20px; }
  /* Out of date: a group or preset changed since the cue was cooked (kept on purpose). */
  .ood { display: inline-grid; place-items: center; width: 13px; height: 13px; margin-right: 5px; border-radius: 2px;
    background: #e0a030; color: #111; font: 700 10px/1 var(--mono, monospace); vertical-align: 1px; }
  .ld { display: inline-grid; place-items: center; width: 13px; height: 13px; margin-right: 5px; border-radius: 2px;
    background: #4fb3d9; color: #111; font: 700 10px/1 var(--mono, monospace); vertical-align: 1px; }
  .oodc { color: #e8c070; }
  .oodbar { display: inline-flex; align-items: center; gap: 6px; color: #e8c070; font-size: 11px; }
  .oodbar .tb { height: 22px; padding: 0 8px; font-size: 11px; }
</style>
