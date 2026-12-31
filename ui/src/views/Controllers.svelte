<script lang="ts">
  import { clearCloses } from '../lib/popups.svelte';
  import type { IconName } from '../lib/icons';
  // Menu > Surfaces (canvas "Pult · Surfaces and executors", screen E):
  // the surfaces of the show. A surface is a controller drawn like the
  // hardware (or a built-in one), or a touch-only surface (button page,
  // fader bank, knob row). Surfaces define which executors exist: every
  // control group is one executor (a key; a fader with one key; a knob
  // with one key), numbered n01-n99 in reading order on surface n.
  // Select a fader / knob and a key to group them, a key to stand alone.
  // Extras are controls that play no executor (command keys, page …).
  // Saved in the show (set_ui `controllers`); every change writes the
  // device's bindings for it (input_surface).
  import { onDestroy, untrack } from 'svelte';
  import '../center.css';
  import SetCell from '../components/SetCell.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import SurfaceView from '../components/SurfaceView.svelte';
  import { engine } from '../lib/engine.svelte';
  import { gridWidth, rings as ringList, RING_COLORS, ringFirst } from '../lib/ring.svelte';
  import { MODES } from '../lib/input';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  const KEY_LABELS = [...new Set([...COMMAND_KEYS, ...CONTROLLER_KEYS].map((k) => k.l))];
  import {
    bindingsFor, controlKey, controlLabel, ctlName, EXEC_COLOR, EXTRA_COLOR, execGroup, groupsOf, nextGroupColor, extraIds, extraLabel, extraPlays, firstSlot, fromTemplate, isTurn, newId, nextNumber,
    readControllers, surfaceExecs, TEMPLATES, type Controller, type Ctl, type CtlKind, type ExtraPlay, type Section,
    learnedRange, rangeText, autoRing, RING_LABEL, heightOf, bottomOf, covers, MAX_HEIGHT,
  } from '../lib/controllers';
  import type { InputControl, InputMode } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import { controller } from '../lib/controller.svelte';
  import { webControllers } from '../lib/webControllers.svelte';

  const show = $derived(engine.show);
  const inp = $derived(engine.snap?.input);
  const list = $derived(readControllers(show));
  let selId = $state<string | null>(null);
  /** Steps: the list of surfaces, a new one, or one surface open (c). */
  let adding = $state(false);
  const c = $derived(list.find((x) => x.id === selId) ?? null);
  function open(id: string | null) {
    if (queue.length) learnStop();
    selId = id; adding = false; sel = []; tool = 'select'; several = false; err = '';
  }
  let err = $state('');
  const learn = (on: boolean) => engine.fire({ cmd: 'input_learn', on });

  // Controllers: plugged in or not, those without a surface, and why this screen can't read any.
  const plugged = $derived([...(inp?.devices ?? []).filter((d) => d.online), ...controller.gamepads.filter((g) => !inp?.devices.some((d) => d.name === g)).map((name) => ({ name }))]);
  const online = (name: string) => plugged.some((d) => d.name === name);
  const loose = $derived(plugged.filter((d) => !list.some((k) => k.device === d.name)));
  const httpsUrl = `https://${location.hostname}:7443${location.pathname}`;
  const notRead = $derived(inp?.error || webControllers.error || (!controller.wantsInput ? '' : webControllers.midi === 'insecure' ? 'To read controllers plugged in here, open'
    : webControllers.midi === 'denied' ? 'The browser was not allowed to use MIDI.' : webControllers.midi === 'unsupported' && webControllers.hid === 'unsupported' ? 'This browser can\'t read controllers: use Chrome, Edge or the Pult app.' : ''));

  async function saveList(next: Controller[]) {
    try { await engine.send({ cmd: 'set_ui', key: 'controllers', value: next.length ? next : null }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }
  /** Writes the surface's bindings (replaces the ones it made before); the ring surface also sets the rings' grid. */
  async function apply(k: Controller, empty = false) {
    try {
      await engine.send({ cmd: 'input_surface', surface: k.id, bindings: empty ? [] : bindingsFor(k) });
      if (!empty && !show?.input?.rings_off && firstSlot(k) === ringFirst(show?.input)) await ringsHere(k);
    } catch (e) { err = (e as Error).message; }
  }
  /** Controller rings move on this surface: its width is the ring grid. */
  async function ringsHere(k: Controller) {
    const width = Math.max(1, new Set(surfaceExecs(k).map((e) => (e.main ?? e.key)!.x)).size);
    await engine.send({ cmd: 'button_grid', width, first: firstSlot(k), off: false });
  }
  const ringsOff = () => engine.send({ cmd: 'button_grid', width: show?.input?.button_grid ?? 8, off: true }).catch((e) => (err = e.message));
  async function update(fn: (k: Controller) => Controller) {
    if (!c) return;
    const next = fn(structuredClone($state.snapshot(c)) as Controller);
    await saveList(list.map((x) => (x.id === next.id ? next : x)));
    await apply(next);
  }
  async function add(t: (typeof TEMPLATES)[number]) {
    const k = fromTemplate(t, (inp?.devices ?? []).map((d) => d.name), nextNumber(list));
    await saveList([...list, k]);
    await apply(k);
    open(k.id);
  }
  let delArmed = $state(false);
  async function remove() {
    if (!c) return;
    if (!delArmed) { delArmed = true; setTimeout(() => (delArmed = false), 3000); return; }
    delArmed = false;
    const k = c;
    await apply(k, true);
    await saveList(list.filter((x) => x.id !== k.id));
    open(null);
  }
  function setNumber(v: string) {
    const n = Math.round(Number(v));
    if (!c || !(n >= 1 && n <= 99)) return;
    if (list.some((x) => x.id !== c.id && x.number === n)) { err = `Surface ${n} already exists.`; return; }
    update((k) => ({ ...k, number: n }));
  }

  // Opening the page writes every surface's bindings again, so older
  // ones pick up what newer Pult versions add.
  let reapplied = false;
  $effect(() => { if (!reapplied && show) { reapplied = true; untrack(() => list.forEach((k) => apply(k))); } });

  // ---- the ring of this surface's device -----------------------------------
  const devRing = $derived(c?.device ? ringList(show).find((r) => r.device === c.device) : undefined);
  const RING_SIZES = ['4x4', '8x8', '8x2', '4x2', '2x2', '8x1', '4x1'];
  async function putRing(patch: Partial<{ cols: number; rows: number; color: string }>) {
    if (!devRing) return;
    // A colour picked by order (none set) stays unset until one is chosen.
    const { device, area, origin, cols, rows, faders } = devRing, color = show?.input?.rings?.find((r) => r.device === device)?.color;
    try { await engine.send({ cmd: 'input_ring', ring: { device, area, origin, cols, rows, ...(faders ? { faders } : {}), ...(color ? { color } : {}), ...patch } }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }

  // ---- touch ---------------------------------------------------------------
  // The next note from the device becomes the selected fader's touch message.
  let touchFor = $state<string | null>(null);
  const stopTouch = () => { if (touchFor) { touchFor = null; learn(false); } };
  $effect(() => {
    const l = inp?.learned, id = touchFor;
    if (!id || !l || l.device !== c?.device || l.control.type !== 'note') return;
    untrack(() => { stopTouch(); void setCtl(id, { touch: l.control }); });
  });
  $effect(() => { const ids = sel; untrack(() => { if (touchFor && !ids.includes(touchFor)) stopTouch(); }); });

  // ---- drawing -----------------------------------------------------------
  const KIND_ICON: Record<'select' | CtlKind, IconName> = { select: 'pointer', knob: 'knob', encoder: 'encoder', fader: 'faders', key: 'key', pad: 'pad' };
  const KINDS: { id: CtlKind; label: string }[] = [
    { id: 'knob', label: 'Knob' }, { id: 'encoder', label: 'Encoder' }, { id: 'fader', label: 'Fader' }, { id: 'key', label: 'Button' }, { id: 'pad', label: 'Pad' },
  ];
  let tool = $state<'select' | CtlKind>('select');
  let sel = $state<string[]>([]);
  /** Touch has no Shift key: every tap adds to the selection. */
  let several = $state(false);
  const cols = $derived(Math.max(12, ...(c?.ctls ?? []).map((k) => k.x + 2)));
  const rows = $derived(Math.max(6, ...(c?.ctls ?? []).map((k) => bottomOf(k) + 2)));
  // Cells as big as the drawing area allows, so the whole surface shows without scrolling.
  let bw = $state(0), bh = $state(0);
  const CELL = $derived(Math.floor(Math.max(44, Math.min(96, (bw || 700) / cols, (bh || 400) / rows))));
  const extras = $derived(c ? extraIds(c) : new Set<string>());
  const execs = $derived(c ? surfaceExecs(c) : []);
  /** Executor each control plays (its slot), and its partner in the group. */
  const execOf = $derived(new Map(execs.flatMap((e) => [e.main, e.key].filter((k): k is Ctl => !!k).map((k) => [k.id, e] as const))));
  // Colours are groups (Moriz): controls that belong together (a knob row,
  // a button page, the faders) share their group's colour, in the drawing,
  // on screen and on the controller's LEDs. A fader / knob and its key are
  // shown as one executor by a plain frame around both.
  const colorOf = (id: string) => {
    if (extras.has(id)) return EXTRA_COLOR;
    const e = execOf.get(id);
    return e && c ? execGroup(c, e)?.color ?? EXEC_COLOR : '';
  };
  const groups = $derived(c ? groupsOf(c) : []);
  /** Selected controls (and the keys / faders linked to them) become a new group. */
  function makeGroup() {
    if (!c) return;
    const color = nextGroupColor(c);
    if (!color) { err = 'Every group colour is taken (8 groups): delete a group first.'; return; }
    const ids = withPartners();
    const g: Section = { id: newId('g'), kind: 'group', name: `Group ${groups.length + 1}`, ctls: [...ids], color };
    update((k) => ({ ...k, sections: [...k.sections.map((s) => (s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.has(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length), g] }));
  }
  function leaveGroup() {
    const ids = withPartners();
    update((k) => ({ ...k, sections: k.sections.map((s) => (s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.has(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length) }));
  }
  const setGroup = (id: string, p: Partial<Section>) => update((k) => ({ ...k, sections: k.sections.map((s) => (s.id === id ? { ...s, ...p } : s)) }));
  const deleteGroup = (id: string) => update((k) => ({ ...k, sections: k.sections.filter((s) => s.id !== id) }));
  /** Next colour no other group has (colours stay exclusive). */
  const cycleColor = (g: Section) => { const x = c && nextGroupColor(c, g.color); if (x) setGroup(g.id, { color: x }); };
  const exLabel = (k: Ctl) => {
    const e = execOf.get(k.id);
    if (!e) return extras.has(k.id) ? (extraOf(k.id) === 'none' ? 'nothing' : extraLabel(extraOf(k.id))) : '';
    if (e.main && e.key) return e.key.id === k.id ? `${e.slot} key` : `${e.slot}`;
    return e.main ? `${e.slot} · no key` : `${e.slot}`;
  };
  const label = (k: Ctl) => k.name || (c ? ctlName(c, k) : '');

  let board = $state<HTMLDivElement>();
  let lasso = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  let moving = $state<{ id: string; dx: number; dy: number } | null>(null);
  const cellAt = (ev: PointerEvent) => {
    const r = board!.getBoundingClientRect();
    return { x: Math.floor((ev.clientX - r.left) / CELL), y: Math.floor((ev.clientY - r.top) / CELL), px: ev.clientX - r.left, py: ev.clientY - r.top };
  };
  function boardDown(ev: PointerEvent) {
    if (!c || ev.button !== 0) return;
    const at = cellAt(ev);
    const hit = c.ctls.find((k) => covers(k, at.x, at.y));
    if (tool !== 'select') {
      (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
      laying = { x0: at.x, y0: at.y, x1: at.x, y1: at.y };
      return;
    }
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    if (hit) {
      if (several || ev.shiftKey || ev.metaKey || ev.ctrlKey) { sel = sel.includes(hit.id) ? sel.filter((x) => x !== hit.id) : [...sel, hit.id]; return; }
      if (!sel.includes(hit.id)) sel = [hit.id];
      moving = { id: hit.id, dx: 0, dy: 0 };
      start = at;
    } else {
      if (!(several || ev.shiftKey || ev.metaKey || ev.ctrlKey)) sel = [];
      lasso = { x0: at.px, y0: at.py, x1: at.px, y1: at.py };
    }
  }
  let start = { x: 0, y: 0 };
  // Placing: a tap puts down one control, a drag a row or a block. Cells that are taken stay as they are.
  let laying = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  let over = $state<{ x: number; y: number } | null>(null); // a mouse shows where the tap goes
  const inWay = (x: number, y: number) => !!c?.ctls.some((k) => covers(k, x, y));
  const block = $derived.by(() => {
    if (!laying || tool === 'select') return null;
    const { x0, x1, y0, y1 } = laying, x = Math.min(x0, x1), y = Math.min(y0, y1), w = Math.abs(x1 - x0) + 1, h = Math.abs(y1 - y0) + 1;
    return { x, y, w, h, cells: Array.from({ length: w * h }, (_, i) => ({ x: x + (i % w), y: y + Math.floor(i / w) })).filter((q) => !inWay(q.x, q.y)) };
  });
  const ghosts = $derived(block?.cells ?? (over && tool !== 'select' && !inWay(over.x, over.y) ? [over] : []));
  /** The first free row, where the hint stands. */
  const freeRow = $derived(c?.ctls.length ? Math.max(...c.ctls.map(bottomOf)) + 1 : 0);
  function lay() {
    const cells = block?.cells ?? [], kind = tool as CtlKind;
    laying = null; over = null;
    if (!cells.length) return;
    const put = cells.map((q) => ({ id: newId('c'), kind, ...q }));
    update((k) => ({ ...k, ctls: [...k.ctls, ...put] }));
    sel = put.map((k) => k.id);
  }
  function boardMove(ev: PointerEvent) {
    if (!board) return;
    const at = cellAt(ev);
    if (tool !== 'select') {
      const x = Math.max(0, Math.min(Math.floor(board.clientWidth / CELL) - 1, at.x)), y = Math.max(0, Math.min(Math.floor(board.clientHeight / CELL) - 1, at.y));
      if (laying) { if (x !== laying.x1 || y !== laying.y1) laying = { ...laying, x1: x, y1: y }; }
      else if (ev.pointerType === 'mouse' && (over?.x !== x || over?.y !== y)) over = { x, y };
      return;
    }
    if (moving) moving = { ...moving, dx: at.x - start.x, dy: at.y - start.y };
    else if (lasso) lasso = { ...lasso, x1: at.px, y1: at.py };
  }
  function boardUp() {
    if (laying) { lay(); return; }
    if (moving && c && (moving.dx || moving.dy)) {
      const { dx, dy } = moving;
      const ids = new Set(sel);
      const moved = c.ctls.map((k) => (ids.has(k.id) ? { ...k, x: k.x + dx, y: k.y + dy } : k));
      if (!clashes(moved)) update((k) => ({ ...k, ctls: moved }));
    }
    if (lasso && c) {
      const [l, r] = [Math.min(lasso.x0, lasso.x1), Math.max(lasso.x0, lasso.x1)];
      const [t, b] = [Math.min(lasso.y0, lasso.y1), Math.max(lasso.y0, lasso.y1)];
      if (r - l > 6 || b - t > 6) {
        const inside = c.ctls.filter((k) => (k.x + 0.5) * CELL >= l && (k.x + 0.5) * CELL <= r && (k.y + heightOf(k) / 2) * CELL >= t && (k.y + heightOf(k) / 2) * CELL <= b).map((k) => k.id);
        sel = [...new Set([...sel, ...inside])];
      }
    }
    moving = null; lasso = null;
  }
  const shift = (k: Ctl) => (moving && sel.includes(k.id) ? { x: k.x + moving.dx, y: k.y + moving.dy } : sized?.get(k.id) ?? k);
  /** Off the grid, or two controls on one cell (tall controls cover all their cells). */
  const clashes = (ctls: Ctl[]) => ctls.some((k, i) => k.x < 0 || k.y < 0 || ctls.some((o, j) => j !== i && o.x === k.x && o.y <= bottomOf(k) && k.y <= bottomOf(o)));

  // ---- height --------------------------------------------------------------
  // A control can be several cells tall (Moriz): a fader as tall as the column
  // of keys next to it, so the keys keep their own height on screen. Drag the
  // handle on its bottom edge, or pick Height; with several selected they all change.
  /** The controls after giving `ids` height h: a fader / knob's own key right under it moves with its
   *  bottom edge; each stops short of whatever else is in the way. */
  function withHeight(ctls: Ctl[], ids: string[], h: number): Ctl[] {
    let out = ctls;
    for (const id of ids) {
      const x = out.find((k) => k.id === id);
      if (!x) continue;
      const own = execs.find((e) => e.main?.id === id && e.key && e.key.x === x.x && e.key.y === bottomOf(x) + 1)?.key;
      for (let n = Math.max(1, Math.min(MAX_HEIGHT, h)); n >= 1; n--) {
        const next = out.map((k) => (k.id === id ? { ...k, h: n > 1 ? n : undefined } : own && k.id === own.id ? { ...k, y: x.y + n } : k));
        if (!clashes(next)) { out = next; break; }
      }
    }
    return out;
  }
  const setHeight = (ids: string[], h: number) => update((k) => ({ ...k, ctls: withHeight(k.ctls, ids, h) }));
  let sizing = $state<{ ids: string[]; y: number; h: number } | null>(null);
  function sizeDown(ev: PointerEvent, k: Ctl) {
    ev.stopPropagation();
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    sizing = { ids: sel.includes(k.id) ? [...sel] : [k.id], y: k.y, h: heightOf(k) };
  }
  function sizeMove(ev: PointerEvent) {
    if (!sizing || !board) return;
    const r = board.getBoundingClientRect();
    const h = Math.max(1, Math.min(MAX_HEIGHT, Math.round((ev.clientY - r.top) / CELL - sizing.y)));
    if (h !== sizing.h) sizing = { ...sizing, h };
  }
  function sizeUp() {
    if (sizing) setHeight(sizing.ids, sizing.h);
    sizing = null;
  }
  /** While dragging the handle: the controls as they will be. */
  const sized = $derived(sizing && c ? new Map(withHeight(c.ctls, sizing.ids, sizing.h).map((k) => [k.id, k])) : null);
  const drawnH = (k: Ctl) => heightOf(sized?.get(k.id) ?? k);

  function deleteSel() {
    const ids = new Set(sel);
    update((k) => ({ ...k, ctls: k.ctls.filter((x) => !ids.has(x.id)), sections: k.sections.map((s) => ({ ...s, ctls: s.ctls.filter((x) => !ids.has(x)) })).filter((s) => s.ctls.length) }));
    sel = [];
  }
  // Live hardware: a control lights while pressed or just moved; faders and knobs show their level.
  const hw = $derived(new Map((inp?.hw ?? []).map((h) => [controlKey(h.device, h.control), h])));
  function live(k: Ctl): { on: boolean; level: number | null } {
    if (!k.control || !c?.device) return { on: false, level: null };
    const h = hw.get(controlKey(c.device, k.control));
    if (!h) return { on: false, level: null };
    const button = k.control.type === 'note' || k.control.type === 'button' || ((k.kind === 'key' || k.kind === 'pad') && k.control.type === 'cc');
    const rel = !!k.mode && k.mode !== 'auto';
    return { on: h.ago < 0.4 || (button && h.value >= 0.5), level: button || rel ? null : h.value };
  }
  const one = $derived(sel.length === 1 ? c?.ctls.find((k) => k.id === sel[0]) ?? null : null);

  // ---- learn range ---------------------------------------------------------
  // Faders / knobs that stop short of their ends (or jitter there): move them
  // to both ends (one or all selected, in any order), Pult keeps the lowest and highest values it saw (plus a
  // small margin) as that control's 0 and full.
  let rangeL = $state<{ id: string; lo: number; hi: number }[] | null>(null);
  $effect(() => {
    if (!rangeL || !c?.device) return;
    const at = new Map(c.ctls.filter((k) => k.control).map((k) => [k.id, hw.get(controlKey(c.device, k.control!))?.value]));
    untrack(() => {
      const next = rangeL!.map((r) => { const v = at.get(r.id); return v == null ? r : { ...r, lo: Math.min(r.lo, v), hi: Math.max(r.hi, v) }; });
      if (next.some((r, i) => r.lo !== rangeL![i].lo || r.hi !== rangeL![i].hi)) rangeL = next;
    });
  });
  const rangeOk = (k: Ctl) => !c?.touch && !!k.control && (k.kind === 'fader' || k.kind === 'knob') && (!k.mode || k.mode === 'auto');
  /** Moved far enough to take its range. */
  const rangeMoved = $derived((rangeL ?? []).filter((r) => r.hi - r.lo > 0.2));
  function rangeDone() {
    const got = new Map(rangeMoved.map((r) => [r.id, learnedRange(r.lo, r.hi)]));
    rangeL = null;
    // Controls that were not moved keep the range they had.
    if (got.size) update((k) => ({ ...k, ctls: k.ctls.map((x) => (got.has(x.id) ? { ...x, range: got.get(x.id) } : x)) }));
  }
  const setCtls = (ids: string[], patch: Partial<Ctl>) => update((k) => ({ ...k, ctls: k.ctls.map((x) => (ids.includes(x.id) ? { ...x, ...patch } : x)) }));
  const setCtl = (id: string, patch: Partial<Ctl>) => setCtls([id], patch);
  // Mode and Range act on every selected control that has them.
  const modeCtls = $derived(c && !c.touch ? c.ctls.filter((k) => sel.includes(k.id) && (k.kind === 'encoder' || k.kind === 'knob')) : []);
  /** Selected controls that play an executor: they can stay on one page. */
  const execCtls = $derived((c?.ctls ?? []).filter((k) => sel.includes(k.id) && !extras.has(k.id)));
  const pagesUpTo = $derived(Array.from({ length: Math.max(8, ...execCtls.map((k) => k.page ?? 0)) }, (_, i) => i + 1));
  const rangeCtls = $derived((c?.ctls ?? []).filter((k) => sel.includes(k.id) && rangeOk(k)));
  /** The value all of them share, else undefined (mixed). */
  const shared = <T,>(list: T[]): T | undefined => (list.every((v) => v === list[0]) ? list[0] : undefined);
  // Another selection: the range being learned was for the old one.
  $effect(() => { const ids = sel; untrack(() => { if (rangeL?.some((r) => !ids.includes(r.id))) rangeL = null; }); });

  // ---- learn -------------------------------------------------------------
  /** Controls still to learn, in order; each control moved goes to the first. */
  let queue = $state<string[]>([]);
  let lastTaken: string | null = null;
  let justLearned: string | null = null;
  /** The knob being learned has to turn (both ways) until its mode is certain. */
  const unsure = $derived.by(() => {
    const l = inp?.learned, k = c?.ctls.find((x) => x.id === queue[0]);
    return !!l && l.settled === false && (k?.kind === 'encoder' || k?.kind === 'knob') && l.device === (c?.device || l.device)
      && !c?.ctls.some((x) => x.control && !queue.includes(x.id) && JSON.stringify(x.control) === JSON.stringify(l.control));
  });
  function learnStart(ids: string[]) {
    if (!c || !ids.length) return;
    const pos = new Map(c.ctls.map((k) => [k.id, k]));
    queue = [...ids].sort((a, b) => pos.get(a)!.y - pos.get(b)!.y || pos.get(a)!.x - pos.get(b)!.x);
    lastTaken = null;
    justLearned = null;
    learn(true);
  }
  function learnStop() { queue = []; learn(false); }
  const keyOf = (d: string, ct: InputControl) => `${d}|${JSON.stringify(ct)}`;
  $effect(() => {
    const l = inp?.learned;
    if (!l || !queue.length) return;
    untrack(() => {
      if (!c) return;
      const key = keyOf(l.device, l.control);
      if (key === lastTaken) return;
      if (c.device && c.device !== l.device) { err = `${l.device} is not this controller's device (${c.device}).`; return; }
      // Already on another control of this controller that is not being
      // learned again: skip (a fader sends many messages). Controls still in
      // the queue give theirs up, so a selection can be learned again.
      const owner = c.ctls.find((k) => k.control && !queue.includes(k.id) && c.device === l.device && JSON.stringify(k.control) === JSON.stringify(l.control));
      if (owner) { lastTaken = key; if (owner.id !== justLearned) err = `${l.label ?? 'That control'} is already on ${label(owner)}: move another one.`; return; }
      if (unsure) return;
      lastTaken = key;
      const id = queue[0];
      const same = (x: { control?: InputControl }) => !!x.control && JSON.stringify(x.control) === JSON.stringify(l.control);
      const mode: InputMode | undefined = l.mode !== 'auto' ? l.mode : undefined;
      queue = queue.slice(1);
      void update((k) => ({ ...k, device: k.device || l.device, ctls: k.ctls.map((x) => (x.id === id ? { ...x, control: l.control, mode, name: x.name || l.name || undefined }
        // a control still waiting in the queue gives the message up (it gets its own next)
        : queue.includes(x.id) && same(x) ? { ...x, control: undefined, mode: undefined } : x)) }));
      justLearned = id;
      err = '';
      if (!queue.length) learn(false);
      // Older engines stop learning when the surface is written: keep it on.
      else setTimeout(() => { if (queue.length && !engine.snap?.input?.learning) learn(true); }, 300);
    });
  });
  onDestroy(() => { if (engine.snap?.input?.learning) learn(false); });

  // While a controller's surface is open, controller input does nothing in the console;
  // the controls show their section colour (RGB pads) or a dim light, and
  // the selected ones blink. Refreshed every 2 s (the engine drops it after 5).
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const editLights = $derived(!c || c.touch ? null : !c.device ? [] : c.ctls.filter((k) => k.control).map((k) => {
    const col = colorOf(k.id);
    return { device: c.device, control: k.control, ...(col ? { color: rgb(col) } : {}), selected: sel.includes(k.id) };
  }));
  $effect(() => { engine.fire({ cmd: 'input_edit', lights: editLights }); });
  const keepAlive = setInterval(() => engine.fire({ cmd: 'input_edit', lights: $state.snapshot(editLights) }), 2000);
  onDestroy(() => { clearInterval(keepAlive); engine.fire({ cmd: 'input_edit', lights: null }); });

  // ---- grouping and extras -------------------------------------------------
  const selCtls = $derived(c ? c.ctls.filter((k) => sel.includes(k.id)) : []);
  /** One fader / knob and one key selected: they can be one executor. */
  const pair = $derived.by(() => {
    const m = selCtls.filter((k) => isTurn(k.kind)), ks = selCtls.filter((k) => !isTurn(k.kind));
    return m.length === 1 && ks.length === 1 && !extras.has(m[0].id) && !extras.has(ks[0].id) && execOf.get(ks[0].id)?.main !== m[0] ? { main: m[0], key: ks[0] } : null;
  });
  const grouped = $derived(selCtls.filter((k) => !extras.has(k.id) && (() => { const e = execOf.get(k.id); return !!e?.main && !!e.key; })()));
  function group() {
    const p = pair;
    if (!p) return;
    update((k) => {
      const links = { ...(k.links ?? {}) };
      // Whatever the key or the fader was grouped with goes free.
      for (const [a, b] of Object.entries(links)) if (b === p.main.id || a === p.main.id) delete links[a];
      links[p.key.id] = p.main.id;
      return { ...k, links };
    });
  }
  function ungroup() {
    const ids = grouped.map((k) => execOf.get(k.id)!).flatMap((e) => [e.key!.id, e.main!.id]);
    update((k) => ({ ...k, links: { ...(k.links ?? {}), ...Object.fromEntries(ids.map((id) => [id, ''])) } }));
  }
  const resetGroups = () => update((k) => ({ ...k, links: undefined }));
  /** What the selected controls play: their executor (null) or an extra. On a touch surface extras are always on screen. */
  function setPlays(ids: string[], v: ExtraPlay | null) {
    update((k) => {
      const old = k.sections.find((s) => s.kind === 'extras');
      const sec: Section = old ?? { id: 'extras', kind: 'extras', name: 'Extras', ctls: [], extras: {} };
      const ctls = v === null ? sec.ctls.filter((x) => !ids.includes(x)) : [...new Set([...sec.ctls, ...ids])];
      const extras = v === null ? sec.extras : { ...(sec.extras ?? {}), ...Object.fromEntries(ids.map((id) => [id, v])) };
      const screen = k.touch && v !== null ? [...new Set([...(sec.screen ?? []), ...ids])] : sec.screen;
      const others = k.sections.filter((s) => s.kind !== 'extras').map((s) => (v !== null && s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.includes(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length);
      return { ...k, sections: [...others, ...(ctls.length ? [{ ...sec, ctls, extras, ...(screen ? { screen } : {}) }] : [])] };
    });
  }
  const extraOf = (id: string) => c?.sections.find((s) => s.kind === 'extras')?.extras?.[id] ?? 'none';
  const onScreen = (id: string) => !!c?.sections.find((s) => s.kind === 'extras')?.screen?.includes(id);
  const setScreen = (ids: string[], on: boolean) => update((k) => ({
    ...k, sections: k.sections.map((s) => (s.kind !== 'extras' ? s : { ...s, screen: [...(s.screen ?? []).filter((x) => !ids.includes(x)), ...(on ? ids : [])] })),
  }));
  /** The selected controls with the keys / faders linked to them. */
  function withPartners() {
    const ids = new Set(sel.filter((id) => !extras.has(id)));
    for (const id of [...ids]) { const e = execOf.get(id); if (e?.main) ids.add(e.main.id); if (e?.key) ids.add(e.key.id); }
    return ids;
  }
  function joinGroup(id: string) {
    const ids = withPartners();
    update((k) => ({ ...k, sections: k.sections.map((s) => (s.kind !== 'group' ? s : { ...s, ctls: s.id === id ? [...new Set([...s.ctls, ...ids])] : s.ctls.filter((x) => !ids.has(x)) })).filter((s) => s.kind !== 'group' || s.ctls.length) }));
  }
  const isRing = $derived(!!c && firstSlot(c) === ringFirst(show?.input));
  const range = (k: Controller) => { const n = surfaceExecs(k).length; return n ? `${k.number}01–${k.number}${String(n).padStart(2, '0')}` : 'no executors'; };
  const devices = $derived([...new Set([...(inp?.devices ?? []).map((d) => d.name), ...(c?.device ? [c.device] : [])])]);
  let preview = $state<'controls' | 'labels'>('controls');
  let big = $state(false);
  const touchT = TEMPLATES.filter((t) => t.touch), hardT = TEMPLATES.filter((t) => !t.touch);
  const isIn = (name: string, t: (typeof TEMPLATES)[number]) => !!t.match && name.toLowerCase().includes(t.match);
  /** A plugged-in controller without a surface: its own template, else pick one. */
  function addFor(name: string) { const t = hardT.find((x) => isIn(name, x)); if (t) void add(t); else adding = true; }

  // ---- the selected controls' cells ----------------------------------------
  type Pair<T> = [value: T, label: string];
  const MIXED = 'Mixed', NONE = '–';
  const opts = <T,>(now: T | undefined, all: Pair<T>[], set: (v: T) => void) => all.map(([v, label]) => ({ label, on: v === now, run: () => set(v) }));
  const text = <T,>(now: T | undefined, all: Pair<T>[]) => (now === undefined ? MIXED : all.find(([v]) => v === now)?.[1] ?? NONE);
  const selIds = $derived(selCtls.map((k) => k.id));
  const slots = $derived(selCtls.flatMap((k) => execOf.get(k.id)?.slot ?? []));
  const selExtras = $derived(selIds.filter((id) => extras.has(id)));
  const plays = $derived(shared(selCtls.map((k): string => (extras.has(k.id) ? extraOf(k.id) : 'exec'))));
  const PLAYS = $derived.by((): Pair<string>[] => {
    const t = shared(selCtls.map((k) => isTurn(k.kind)));
    return [['exec', 'Its executor'], ...(t === undefined ? [['none', 'Nothing'] as Pair<string>] : extraPlays(t, KEY_LABELS).map((x): Pair<string> => [x.id, x.label]))];
  });
  const groupNow = $derived(shared(selIds.map((id) => groups.find((g) => g.ctls.includes(id))?.id ?? '')));
  const high = $derived(shared(selCtls.map(heightOf)));
  const HEIGHTS = Array.from({ length: MAX_HEIGHT }, (_, i): Pair<number> => [i + 1, i ? `${i + 1} cells` : '1 cell']);
  const page = $derived(shared(execCtls.map((k) => k.page ?? 0)));
  const PAGES = $derived([[0, 'Current page'], ...pagesUpTo.map((n) => [n, `Page ${n} only`])] as Pair<number>[]);
  const lights = $derived(shared(selCtls.map((k) => (k.feedback == null ? 'auto' : k.feedback ? 'on' : 'off'))));
  const LIGHTS: Pair<string>[] = [['auto', 'Auto'], ['on', 'On'], ['off', 'Off']];
  const mode = $derived(shared(modeCtls.map((k): string => k.mode ?? 'auto')));
  const MODE = MODES.filter((m) => m.for.includes('encoder')).map((m): Pair<string> => [m.id, m.id === 'auto' ? 'Absolute' : m.label]);
  const ledRing = $derived(shared(modeCtls.map((k): string => k.ring ?? 'auto')));
  const RINGS = $derived.by((): Pair<string>[] => {
    const prof = (inp?.devices ?? []).find((d) => d.name === c?.device)?.profile?.id, autos = [...new Set(modeCtls.map((k) => autoRing(prof, k.control)))];
    return [['auto', autos.length === 1 ? `Auto, ${RING_LABEL[autos[0]]}` : 'Auto'], ...(['none', 'value', 'mackie'] as const).map((v): Pair<string> => [v, RING_LABEL[v]])];
  });
  const byPlace = $derived([...modeCtls].sort((p, q) => p.y - q.y || p.x - q.x));
  const enc = $derived(byPlace.length > 1 && byPlace.every((k, i) => k.enc === (i < 5 ? i + 1 : -1)) ? 'order' : shared(modeCtls.map((k) => String(k.enc ?? 'off'))));
  const ENCS = $derived([['off', 'Stays executor'], ['-1', 'Nothing'], ['0', 'Select encoder'], ...(modeCtls.length > 1 ? [['order', modeCtls.length > 5 ? 'Encoders 1-5, left to right, the rest nothing' : `Encoders 1-${modeCtls.length}, left to right`]] : []), ...[1, 2, 3, 4, 5].map((n) => [String(n), `Encoder ${n}`])] as Pair<string>[]);
  const setEnc = (v: string) => update((k) => ({ ...k, ctls: k.ctls.map((x) => { const i = byPlace.findIndex((o) => o.id === x.id); return i < 0 ? x : { ...x, enc: v === 'order' ? (i < 5 ? i + 1 : -1) : v === 'off' ? undefined : Number(v) }; }) }));
  const linked = $derived(Object.keys(c?.links ?? {}).length > 0);
  const unlearned = $derived((c?.ctls ?? []).filter((k) => !k.control).map((k) => k.id));
  const ringOn = $derived(isRing && !show?.input?.rings_off);
  clearCloses(() => big, () => (big = false), true);
</script>

{#if !c}
  <div class="midpage">
    <div class="mid">
      {#if adding}
        <header><button type="button" class="k back" onclick={() => (adding = false)}><Icon n="left" /><span>Back</span></button><h3>New surface</h3></header>
        <div class="scroll" use:scrollbar>
          {#each [{ head: 'On screen, touch only', ts: touchT }, { head: 'For a controller', ts: hardT }] as { head, ts } (head)}
            <h4>{head}</h4>
            <div class="list">
              {#each ts as t (t.id)}
                <button type="button" class="r" onclick={() => add(t)}><span class="who"><b>{t.name}</b><small>{t.note.replace(/^Touch only: ./, (x) => x.slice(-1).toUpperCase())}</small></span><span class="con">{plugged.some((d) => isIn(d.name, t)) ? 'Connected' : ''}</span><Icon n="plus" /></button>
              {/each}
            </div>
          {/each}
        </div>
      {:else}
        <section class="now"><div class="nm">Surfaces</div><div class="state">Faders, knobs and keys, on screen or on a controller. They make the executors</div></section>
        <div class="list" use:scrollbar>
          {#each list as k (k.id)}
            <button type="button" class="r" onclick={() => open(k.id)}><span class="no">{k.number}</span><span class="who"><b>{k.name}</b><small>{k.touch ? 'On screen' : k.device || 'No controller picked'}, {range(k)}</small></span>
              <span class="con" class:offl={!online(k.device)}>{k.touch || !k.device ? '' : online(k.device) ? 'Connected' : 'Not connected'}</span><Icon n="right" /></button>
          {/each}
          {#each loose as d (d.name)}
            <button type="button" class="r" onclick={() => addFor(d.name)}><span class="no"></span><span class="who"><b>{d.name}</b><small class="yl">No surface yet, tap to make one</small></span><span class="con">Connected</span><Icon n="plus" /></button>
          {/each}
        </div>
        <div class="keys">
          <button type="button" class="k" onclick={() => (adding = true)}><Icon n="plus" /><span>New surface</span></button>
          <button type="button" class="k" disabled={!controller.wantsInput || webControllers.hid !== 'on'} title="MIDI controllers are found by themselves. The browser asks once which USB one this screen may use" onclick={() => webControllers.addHid()}><Icon n="plus" /><span>USB controller (F1)</span></button>
        </div>
        {#if notRead}<div class="state">{notRead}{#if webControllers.midi === 'insecure'} <a href={httpsUrl}>{httpsUrl}</a>{/if}</div>{/if}
      {/if}
      {#if err}<div class="state err">{err}</div>{/if}
    </div>
  </div>
{:else}
  <div class="midpage one">
    <header>
      <button type="button" class="k back" onclick={() => open(null)}><Icon n="left" /><span>Back</span></button>
      <h3>{c.number} {c.name}</h3>
      <span class="sub">{range(c)}{#if !c.touch && c.device}<i class:ok={online(c.device)}>{online(c.device) ? 'Connected' : 'Not connected'}</i>{/if}</span>
      <button type="button" class="k pv" disabled={!execs.length} title="As the Playbacks window and the playback bar draw it" onclick={() => (big = true)}><Icon n="eye" /><span>Preview</span></button>
    </header>
    <div class="ed">
      <div class="draw">
        <div class="tools">
          <button type="button" class="k" class:on={tool === 'select' && !several} onclick={() => { tool = 'select'; several = false; }}><Icon n="pointer" /><span>Select</span></button>
          <button type="button" class="k" class:on={tool === 'select' && several} title="Every tap adds to the selection" onclick={() => { tool = 'select'; several = true; }}><Icon n="pointer" /><span>Several</span></button>
          {#each KINDS.filter((t) => !c.touch || (t.id !== 'encoder' && t.id !== 'pad')) as t (t.id)}
            <button type="button" class="k" class:on={tool === t.id} title="Tap an empty cell, or drag across several" onclick={() => (tool = t.id)}><Icon n={KIND_ICON[t.id]} /><span>{t.label}</span></button>
          {/each}
        </div>
        <div class="bw">
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="board-wrap" bind:clientWidth={bw} bind:clientHeight={bh} onpointerdown={(e) => { if (e.target === e.currentTarget && tool === 'select') sel = []; }}>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="board" bind:this={board} style="width:{Math.max(cols, Math.floor(bw / CELL)) * CELL}px;height:{Math.max(rows, Math.floor(bh / CELL)) * CELL}px;--cell:{CELL}px" class:place={tool !== 'select'}
            onpointerdown={boardDown} onpointermove={boardMove} onpointerup={boardUp} onpointercancel={() => { laying = null; boardUp(); }} onpointerleave={() => (over = null)}>
            {#each execs as e (e.slot)}
              {#if e.main && e.key && !moving && !sizing}
                {@const x0 = Math.min(e.main.x, e.key.x)} {@const y0 = Math.min(e.main.y, e.key.y)}
                {@const y1 = Math.max(bottomOf(e.main), bottomOf(e.key))}
                <div class="grp" style="left:{x0 * CELL}px;top:{y0 * CELL}px;width:{(Math.abs(e.main.x - e.key.x) + 1) * CELL}px;height:{(y1 - y0 + 1) * CELL}px"></div>
              {/if}
            {/each}
            {#each c.ctls as k (k.id)}
              {@const p = shift(k)}
              {@const lv = live(k)}
              {@const ex = execOf.get(k.id)}
              <div class="cx {k.kind}" class:lit={lv.on} class:sel={sel.includes(k.id)} class:learn={queue[0] === k.id} class:unl={!k.control && !!c.device && !c.touch}
                class:xtra={extras.has(k.id)} class:tall={drawnH(k) > 1} style="left:{p.x * CELL + 2}px;top:{p.y * CELL + 2}px;height:{drawnH(k) * CELL - 4}px;--sc:{colorOf(k.id) || '#3a3a3a'}">
                {#if lv.level != null}<i class="lvl" style="height:{lv.level * 100}%"></i>{/if}
                <span class="m ex" class:nokey={!!ex?.main && !ex.key}>{exLabel(k)}</span>
                <span class="ic"></span>
                <span class="m cl">{label(k)}</span>
                {#if !c.touch}<span class="m cc">{k.control ? controlLabel(k.control) : c.device ? '?' : ''}</span>{/if}
                {#if sel.includes(k.id) && tool === 'select' && !moving}
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <span class="hgrip" title="Drag to make it taller or shorter" onpointerdown={(ev) => sizeDown(ev, k)} onpointermove={sizeMove} onpointerup={sizeUp} onpointercancel={sizeUp}></span>
                {/if}
              </div>
            {/each}
            {#if tool !== 'select'}
              {#if !block}<span class="say" style="top:{freeRow * CELL}px;height:{CELL}px"><Icon n={KIND_ICON[tool]} />Tap a cell for one, drag for a row or a block</span>{/if}
              {#each ghosts as q (q.x + '.' + q.y)}<span class="gh" style="left:{q.x * CELL + 2}px;top:{q.y * CELL + 2}px"><Icon n={KIND_ICON[tool]} /></span>{/each}
              {#if block && block.w * block.h > 1}<b class="size" style="left:{(block.x + block.w / 2) * CELL}px;top:{(block.y + block.h / 2) * CELL}px">{block.h > 1 ? `${block.w} × ${block.h}` : block.w}</b>{/if}
            {/if}
            {#if lasso}<div class="lasso" style="left:{Math.min(lasso.x0, lasso.x1)}px;top:{Math.min(lasso.y0, lasso.y1)}px;width:{Math.abs(lasso.x1 - lasso.x0)}px;height:{Math.abs(lasso.y1 - lasso.y0)}px"></div>{/if}
          </div>
          </div>
        </div>
        <div class="foot">
          {#if queue.length}
            <span class="wait">Move {label(c.ctls.find((k) => k.id === queue[0])!)}, {queue.length} left{unsure ? '. Turn it left and right' : ''}</span>
            <button type="button" class="k" onclick={() => { queue = queue.slice(1); if (!queue.length) learn(false); }}>Skip</button>
            <button type="button" class="k" onclick={learnStop}>Stop</button>
          {:else if tool !== 'select'}
            <span class:err={!!err}>{err}</span>
          {:else}
            <span class:err={!!err}>{err || (several ? 'Tap controls to add them, tap again to take them out' : 'Tap a control to set it, drag to move, drag a box for several')}</span>
          {/if}
        </div>
      </div>

      <div class="side" use:scrollbar>
        {#if selCtls.length}
          <h3>{one ? label(one) : `${selCtls.length} controls`}<small>{slots.length ? `Executor ${Math.min(...slots)}${Math.max(...slots) > Math.min(...slots) ? `–${Math.max(...slots)}` : ''}` : 'No executor'}</small></h3>
          <div class="cells">
            <label class="f"><span class="n">Name</span><input value={one?.name ?? ''} placeholder={one ? label(one) : NONE} disabled={!one} aria-label="Control name" autocomplete="off" onchange={(e) => one && setCtl(one.id, { name: e.currentTarget.value || undefined })} /></label>
            <SetCell name="Plays" value={text(plays, PLAYS)} opts={opts(plays, PLAYS, (v) => setPlays(selIds, v === 'exec' ? null : v as ExtraPlay))} />
            <SetCell step name="Height" value={text(high, HEIGHTS)} opts={opts(high, HEIGHTS, (v) => setHeight(selIds, v))} />
            <SetCell objects name="Group" off={selExtras.length > 0} dead={selExtras.length > 0} value={selExtras.length ? NONE : groupNow === undefined ? MIXED : groups.find((g) => g.id === groupNow)?.name ?? 'None'}
              opts={[{ label: 'None', on: groupNow === '', run: leaveGroup }, ...groups.map((g) => ({ label: g.name, on: groupNow === g.id, run: () => joinGroup(g.id) })), { label: 'New group', on: false, run: makeGroup }]} />
            <SetCell plain name="Fader or knob + key" off={!pair && !grouped.length} dead={!pair && !grouped.length} value={pair ? 'Link' : grouped.length ? 'Split' : NONE} hint="Select a fader or knob and a key: Link makes them one executor" run={() => (pair ? group() : ungroup())} />
            {#if c.touch}<SetCell name="Delete" value={one ? 'Control' : `${selCtls.length} controls`} run={deleteSel} />
            {:else}<SetCell name="Also on screen" off={!selExtras.length} dead={!selExtras.length} on={selExtras.length > 0 && selExtras.every(onScreen)} toggle={() => setScreen(selExtras, !selExtras.every(onScreen))} hint="A control that plays no executor, drawn in Playbacks too" />{/if}
          </div>
          {#if !c.touch}
            <h4>On the controller</h4>
            <div class="cells">
              <SetCell plain name="Message" off={!c.device} dead={!c.device} value={one ? (one.control ? controlLabel(one.control) : 'Learn') : `Learn ${selCtls.length}`} hint="Tap, then move it on the controller" run={() => learnStart(selIds)} />
              <SetCell plain name="Message" off={!one?.control} dead={!one?.control} value="Forget" run={() => one && setCtl(one.id, { control: undefined })} />
              <SetCell name="Page" off={!execCtls.length} dead={!execCtls.length} value={execCtls.length ? text(page, PAGES) : NONE} opts={opts(page, PAGES, (v) => setCtls(execCtls.map((k) => k.id), { page: v || undefined }))} />
              <SetCell name="Motor and lights" value={text(lights, LIGHTS)} opts={opts(lights, LIGHTS, (v) => setCtls(selIds, { feedback: v === 'auto' ? undefined : v === 'on' }))} />
              {#if rangeL}<SetCell plain name="Move to both ends" value={rangeMoved.length ? (rangeL.length > 1 ? `Done, ${rangeMoved.length} of ${rangeL.length}` : `Done ${rangeText([rangeL[0].lo, rangeL[0].hi])}`) : 'Cancel'} run={() => (rangeMoved.length ? rangeDone() : (rangeL = null))} />
              {:else}<SetCell plain name="Range" off={!rangeCtls.length} dead={!rangeCtls.length} value={rangeCtls.length ? shared(rangeCtls.map((k) => rangeText(k.range))) ?? MIXED : NONE} hint="Tap, then move it to both ends: Pult takes them as 0 and full" run={() => (rangeL = rangeCtls.map((k) => ({ id: k.id, lo: 1, hi: 0 })))} />{/if}
              <SetCell plain name="Range" off={!rangeCtls.some((k) => k.range)} dead={!rangeCtls.some((k) => k.range)} value="Reset" run={() => setCtls(rangeCtls.map((k) => k.id), { range: undefined })} />
              <SetCell name="Turns" off={!modeCtls.length} dead={!modeCtls.length} value={modeCtls.length ? text(mode, MODE) : NONE} opts={opts(mode, MODE, (v) => setCtls(modeCtls.map((k) => k.id), { mode: v === 'auto' ? undefined : v as InputMode }))} />
              <SetCell name="LED ring" off={!modeCtls.length} dead={!modeCtls.length} value={modeCtls.length ? text(ledRing, RINGS) : NONE} opts={opts(ledRing, RINGS, (v) => setCtls(modeCtls.map((k) => k.id), { ring: v === 'auto' ? undefined : v as Ctl['ring'] }))} />
              <SetCell name="In Encoders mode" off={!modeCtls.length} dead={!modeCtls.length} value={modeCtls.length ? text(enc, ENCS) : NONE} opts={opts(enc, ENCS, setEnc)} />
              <SetCell plain name="Touch" off={one?.kind !== 'fader' || !c.device} dead={one?.kind !== 'fader' || !c.device} value={one?.kind !== 'fader' ? NONE : touchFor === one.id ? 'Touch it now' : one.touch ? `Forget ${controlLabel(one.touch)}` : 'Learn'} hint="For motor faders Pult doesn't know: tells it when your hand is on the fader"
                run={() => { if (!one) return; if (touchFor) stopTouch(); else if (one.touch) setCtl(one.id, { touch: undefined }); else { touchFor = one.id; learn(true); } }} />
            </div>
            <button type="button" class="k del" onclick={deleteSel}><Icon n="trash" /><span>Delete {one ? 'control' : `${selCtls.length} controls`}</span></button>
          {/if}
        {:else}
          <h3>Surface</h3>
          <div class="cells">
            <label class="f"><span class="n">Name</span><input value={c.name} aria-label="Surface name" autocomplete="off" onchange={(e) => update((k) => ({ ...k, name: e.currentTarget.value || k.name }))} /></label>
            <label class="f"><span class="n">Number</span><input type="number" min="1" max="99" value={c.number} aria-label="Surface number" onchange={(e) => setNumber(e.currentTarget.value)} /></label>
            <SetCell objects name="Controller" value={c.touch ? 'Touch only' : c.device || 'None yet'} opts={opts<string>(c.touch ? '__touch' : c.device, [['__touch', 'Touch only'], ['', 'None yet, pick it when plugged in'], ...devices.map((d): Pair<string> => [d, d])], (v) => update((k) => (v === '__touch' ? { ...k, device: '', touch: true } : { ...k, device: v, touch: undefined })))} />
            <SetCell name="Numbers run" value={c.numbering === 'strips' ? 'Per strip' : 'In rows'} opts={opts<string>(c.numbering ?? 'reading', [['reading', 'In rows, left to right'], ['strips', 'Per strip: a column keeps its last digit']], (v) => update((k) => ({ ...k, numbering: v === 'strips' ? 'strips' : undefined })))} />
            <SetCell plain name="Links to keys" off={!linked} dead={!linked} value={linked ? 'Back to drawing' : 'As drawn'} hint="Undoes every Link and Split" run={resetGroups} />
            {#if !c.touch}<SetCell plain name="Learn in order" off={!c.device || !unlearned.length} dead={!c.device || !unlearned.length} value={unlearned.length ? `${unlearned.length} controls` : 'All learned'} run={() => learnStart(unlearned)} />{/if}
          </div>
          {#if execs.length >= 99}<div class="state err">A surface has at most 99 executors, the rest play nothing</div>{/if}
          <h4>Groups</h4>
          <div class="gl">
            {#each groups as g (g.id)}
              <button type="button" class="sw" style="background:{g.color}" title="Change colour" aria-label="Change the colour of {g.name}" onclick={() => cycleColor(g)}></button>
              <input value={g.name} aria-label="Group name" autocomplete="off" onchange={(e) => setGroup(g.id, { name: e.currentTarget.value || g.name })} />
              <button type="button" class="k" title="Select its controls" onclick={() => (sel = [...g.ctls])}>{g.ctls.length}</button>
              <button type="button" class="k" aria-label="Delete {g.name}" onclick={() => deleteGroup(g.id)}><Icon n="close" /></button>
            {:else}<span class="none">None. A group gives the controls you select a colour</span>{/each}
          </div>
          <h4>Ring of pad controllers</h4>
          <div class="cells">
            <SetCell name="Moves on this surface" on={ringOn} off={!execs.length} dead={!execs.length} toggle={() => (ringOn ? ringsOff() : ringsHere(c))} />
            <SetCell name="Keys per row" value={String(gridWidth(show?.input))} opts={opts(gridWidth(show?.input), [4, 5, 6, 8, 10, 12, 16].map((n): Pair<number> => [n, String(n)]), (width) => engine.send({ cmd: 'button_grid', width }).catch((e) => (err = e.message)))} />
            {#if !c.touch}
              <SetCell name="Ring size" off={!devRing} dead={!devRing} value={devRing ? `${devRing.cols} × ${devRing.rows}` : NONE} opts={devRing ? opts(`${devRing.cols}x${devRing.rows}`, [...new Set([...RING_SIZES, `${devRing.cols}x${devRing.rows}`])].map((v): Pair<string> => [v, v.replace('x', ' × ')]), (v) => { const [w, h] = v.split('x').map(Number); putRing({ cols: w, rows: h }); }) : []} />
              <div class="f"><span class="n">Ring colour</span><span class="rcs">{#each RING_COLORS as col (col)}<button type="button" class="rc" class:on={devRing?.color === col} disabled={!devRing} style="background:{col}" aria-label="Ring colour {col}" onclick={() => putRing({ color: col })}></button>{/each}</span></div>
            {/if}
          </div>
          <button type="button" class="k del" class:arm={delArmed} onclick={remove}><Icon n="trash" /><span>{delArmed ? 'Tap again to delete it' : 'Delete surface'}</span></button>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if big && c}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="ov" onclick={() => (big = false)}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="pop" onclick={(e) => e.stopPropagation()}>
      <div class="ph">
        <span class="nm">Preview · {c.number} {c.name}</span>
        <span class="dim l">as the Playbacks window and the playback bar draw it</span>
        <span class="sp"></span>
        {#each [['controls', 'Controls'], ['labels', 'Labels']] as [v, l]}<button type="button" class="tile c xs" class:sel={preview === v} onclick={() => (preview = v as 'controls' | 'labels')}>{l}</button>{/each}
        <button type="button" class="tile c xs" onclick={() => (big = false)}>Close</button>
      </div>
      <div class="pb2"><SurfaceView surface={c} display={preview} narrow={preview === 'labels'} shape /></div>
    </div>
  </div>
{/if}

<style>
  /* The list, and picking a new one: the shared centre page. */
  .r { width: 100%; min-height: 60px; display: flex; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; }
  .no { width: 28px; flex: none; font-size: 18px; font-weight: 700; color: var(--sel); }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 8px 0; } .who b { font-size: 16px; font-weight: 600; color: #eee; } .who small { font-size: 13px; line-height: 1.35; color: #8a8a8a; } .who small.yl { color: var(--sel); }
  .con { flex: none; color: #8fd69a; } .con.offl { color: #7a7a7a; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 8px; } .scroll .list { flex: none; overflow: visible; }
  /* One surface: the drawing and, beside it (upright: under it), what you can set. */
  .one { flex-direction: column; justify-content: flex-start; gap: 8px; padding: 8px; container-type: inline-size; }
  .one h3 { flex: 0 1 auto; } .pv { margin-left: auto; width: 140px; } .sub { font-size: 14px; color: #8f8f8f; } .sub i { margin-left: 12px; font-style: normal; }
  .ed { flex: 1; min-height: 0; display: flex; gap: 8px; }
  .draw { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .tools { flex: none; display: flex; gap: 4px; } .tools .k { flex: 1; height: 48px; font-size: 14px; } .tools .k.on { background: #4a3e14; color: var(--sel); }
  .bw { position: relative; flex: 1; min-height: 0; display: flex; }
  .board-wrap { flex: 1; min-width: 0; overflow: auto; background: #0e0e0e; }
  .foot { flex: none; min-height: 56px; display: flex; align-items: center; gap: 8px; padding-left: 8px; font-size: 14px; color: #a8a8a8; } .foot > span { flex: 1; min-width: 0; } .foot .k { padding: 0 18px; }
  .wait { color: var(--sel); animation: pulse 1.4s ease-in-out infinite; }
  .side { width: 340px; flex: none; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 8px; }
  .side h3 { flex: none; min-height: 48px; display: flex; flex-wrap: wrap; align-items: center; gap: 0 12px; padding-left: 4px; } .side h3 small { font-size: 14px; font-weight: 400; color: #8f8f8f; }
  .side h4 { margin-top: 4px; padding-left: 4px; } .side .cells { grid-template-columns: repeat(2, minmax(0, 1fr)); margin: 0; }
  .side .f input:disabled { color: #6f6f6f; } .side .f { overflow: hidden; }
  /* Name takes two cells, and so does the last one when it would leave a hole. */
  .side .cells > label.f:first-child { grid-column: span 2; } .side .cells > label.f:first-child ~ :global(:last-child:nth-child(even)) { grid-column: span 2; }
  .gl { flex: none; display: grid; grid-template-columns: 48px minmax(0, 1fr) 56px 48px; gap: 4px; background: none; } .gl .k { height: 48px; } .gl .none { grid-column: 1 / -1; padding: 4px; font-size: 14px; color: #8a8a8a; }
  .gl input { min-width: 0; height: 48px; padding: 0 12px; border: 0; border-radius: 0; background: #232323; color: #fff; font: inherit; font-size: 15px; font-weight: 600; outline: none; } .gl input:focus { box-shadow: inset 0 0 0 1px var(--sel); }
  .sw { height: 48px; padding: 0; border: 0; border-radius: 0; }
  .rcs { display: flex; gap: 3px; height: 21.6px; } .rc { flex: 1; min-width: 0; padding: 0; border: 2px solid transparent; border-radius: 0; } .rc.on { border-color: #fff; } .rc:disabled { opacity: .25; }
  .del { flex: none; color: #f0a49a; } .del.arm { background: #4a1f1c; color: #fff; }
  @container (max-width: 900px) {
    .ed { flex-direction: column; } .draw { flex: 1 1 60%; } .side { width: auto; flex: 0 1 38%; }
    .side .cells { grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .tools .k { font-size: 13px; padding: 0 4px; gap: 5px; }
  }

  .ov { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, .6); display: flex; align-items: center; justify-content: center; }
  .pop { width: min(1180px, 96vw); height: min(670px, 88vh); background: #141414; border: 1px solid #3a3a3a; border-radius: 3px; display: flex; flex-direction: column; }
  .ph { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border-bottom: 1px solid #262626; }
  .pb2 { flex: 1; min-height: 0; }
  .xs { height: 48px; font-size: 14px; padding: 0 18px; }
  .sp { flex: 1; }
  @keyframes pulse { 50% { opacity: .5; } }
  .board { position: relative; touch-action: none; user-select: none; }
  /* The grid fades out over its last cells (right and bottom). */
  .board::before { content: ''; position: absolute; inset: 0; pointer-events: none;
    background-image: linear-gradient(#1f1f1f 1px, transparent 1px), linear-gradient(90deg, #1f1f1f 1px, transparent 1px); background-size: var(--cell) var(--cell);
    mask-image: linear-gradient(to right, #000 calc(100% - 2.5 * var(--cell)), transparent), linear-gradient(to bottom, #000 calc(100% - 2.5 * var(--cell)), transparent);
    mask-composite: intersect; -webkit-mask-composite: source-in; }
  .board.place { cursor: copy; }
  /* Placing: the controls to be, where they will stand, and how many. */
  .gh { position: absolute; z-index: 2; width: calc(var(--cell) - 4px); height: calc(var(--cell) - 4px); box-sizing: border-box; display: flex; align-items: center; justify-content: center; pointer-events: none; border: 2px dashed var(--sel); background: rgba(212, 177, 6, .12); color: var(--sel); font-size: 20px; }
  .size { position: absolute; z-index: 3; transform: translate(-50%, -50%); padding: 6px 14px; pointer-events: none; background: #000; color: var(--sel); font-size: 22px; white-space: nowrap; }
  .say { position: absolute; left: 0; display: flex; align-items: center; gap: 10px; padding: 0 14px; pointer-events: none; background: #0e0e0e; color: var(--sel); font-size: 16px; font-weight: 600; white-space: nowrap; }
  .cx { position: absolute; width: calc(var(--cell) - 4px); height: calc(var(--cell) - 4px); border: 1px solid #333; border-left: 3px solid var(--sc); border-radius: 3px; background: #1c1c1c;
    display: flex; flex-direction: column; align-items: center; justify-content: space-between; padding: 2px 1px; box-sizing: border-box; overflow: hidden; cursor: grab; }
  .cx.lit { border-color: #f0c040; box-shadow: 0 0 10px rgba(240, 192, 64, .55); }
  .cx.lit .ic { background: #f0c040 !important; border-color: #f0c040 !important; box-shadow: none !important; }
  .lvl { position: absolute; left: 0; right: 0; bottom: 0; background: rgba(240, 192, 64, .16); border-top: 1px solid rgba(240, 192, 64, .6); pointer-events: none; }
  .cx.sel { border-color: var(--sel-line); background: var(--sel-bg); border-left-color: var(--sc); }
  .cx.learn { border-color: #e2b93b; box-shadow: 0 0 0 1px #e2b93b; animation: pulse 1.2s ease-in-out infinite; }
  .cx.unl .cc { color: #a86a3a; }
  .ic { width: 18px; height: 18px; flex: none; }
  /* Tall control: icon grows with it (a long fader); handle on the bottom edge sets the height. */
  .fader.tall .ic { height: calc(100% - 34px); min-height: 20px; }
  .cx.sel:has(.hgrip) { padding-bottom: 8px; }
  .hgrip { position: absolute; left: 6px; right: 6px; bottom: 1px; height: 6px; cursor: ns-resize; touch-action: none; border-radius: 3px 3px 0 0;
    background: repeating-linear-gradient(90deg, var(--sel-line) 0 2px, transparent 2px 5px); opacity: .85; }
  .hgrip::before { content: ''; position: absolute; left: -6px; right: -6px; top: -8px; bottom: -6px; }
  .knob .ic, .encoder .ic { border-radius: 50%; border: 2px solid #777; background: #2a2a2a; }
  .knob .ic, .encoder .ic { width: calc(var(--cell) * .3); height: calc(var(--cell) * .3); box-sizing: border-box; }
  .encoder .ic { border-style: dotted; }
  .fader .ic { width: 6px; height: calc(var(--cell) * .3); background: #333; border-radius: 2px; box-shadow: inset 0 -8px 0 #888; }
  .key .ic { width: 22px; height: 12px; border-radius: 2px; background: #3a3a3a; border: 1px solid #555; }
  .pad .ic { width: 20px; height: 20px; border-radius: 3px; background: #33302a; border: 1px solid #6b5a24; }
  .cl { line-height: 1.1; font-size: calc(var(--cell) * .17); color: #ddd; white-space: nowrap; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .ex { font-size: calc(var(--cell) * .17); max-width: 100%; color: #8fd1a4; white-space: nowrap; line-height: 1; }
  .xtra .ex { color: #c3a6ea; white-space: normal; text-align: center; font-family: inherit; }
  .grp { position: absolute; border: 1.5px solid rgba(255, 255, 255, .28); border-radius: 6px; background: rgba(255, 255, 255, .03); pointer-events: none; }
  .ex { color: color-mix(in srgb, var(--sc) 70%, #fff) !important; }
  .ex.nokey { color: #888 !important; }
  .cc { line-height: 1; font-size: calc(var(--cell) * .15); color: #8a8a8a; white-space: nowrap; }
  .lasso { position: absolute; border: 1px dashed var(--sel-line); background: color-mix(in srgb, var(--sel-line) 12%, transparent); pointer-events: none; }
</style>
