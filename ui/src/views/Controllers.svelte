<script lang="ts">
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
  import Window from '../components/Window.svelte';
  import Select from '../components/Select.svelte';
  import SurfaceView from '../components/SurfaceView.svelte';
  import { engine } from '../lib/engine.svelte';
  import { gridWidth, rings as ringList, RING_COLORS, ringFirst } from '../lib/ring.svelte';
  import { MODES } from '../lib/input';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  const KEY_LABELS = [...new Set([...COMMAND_KEYS, ...CONTROLLER_KEYS].map((k) => k.l))];
  import {
    bindingsFor, controlKey, controlLabel, ctlName, EXEC_COLOR, EXTRA_COLOR, execGroup, groupsOf, nextGroupColor, extraIds, extraPlays, firstSlot, fromTemplate, isTurn, newId, nextNumber,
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
  const c = $derived(list.find((x) => x.id === selId) ?? list[0] ?? null);
  let err = $state('');
  const learn = (on: boolean) => engine.fire({ cmd: 'input_learn', on });
  let picking = $state(false);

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
    selId = k.id; picking = false; sel = [];
  }
  let delArmed = $state(false);
  async function remove() {
    if (!c) return;
    if (!delArmed) { delArmed = true; setTimeout(() => (delArmed = false), 3000); return; }
    delArmed = false;
    const k = c;
    await apply(k, true);
    await saveList(list.filter((x) => x.id !== k.id));
    selId = null; sel = [];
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
  const CELL = 54;
  const KIND_ICON: Record<'select' | CtlKind, IconName> = { select: 'pointer', knob: 'knob', encoder: 'encoder', fader: 'faders', key: 'key', pad: 'pad' };
  const KINDS: { id: CtlKind; label: string }[] = [
    { id: 'knob', label: 'Knob' }, { id: 'encoder', label: 'Encoder' }, { id: 'fader', label: 'Fader' }, { id: 'key', label: 'Button' }, { id: 'pad', label: 'Pad button' },
  ];
  let tool = $state<'select' | CtlKind>('select');
  let sel = $state<string[]>([]);
  const cols = $derived(Math.max(12, ...(c?.ctls ?? []).map((k) => k.x + 4)));
  const rows = $derived(Math.max(6, ...(c?.ctls ?? []).map((k) => bottomOf(k) + 4)));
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
  const selGroups = $derived(c ? groups.filter((g) => sel.some((id) => g.ctls.includes(id))) : []);
  /** Selected controls (and the keys / faders linked to them) become a new group. */
  function makeGroup() {
    if (!c) return;
    const color = nextGroupColor(c);
    if (!color) { err = 'Every group colour is taken (8 groups): delete a group first.'; return; }
    const ids = new Set(sel.filter((id) => !extras.has(id)));
    for (const id of [...ids]) { const e = execOf.get(id); if (e?.main) ids.add(e.main.id); if (e?.key) ids.add(e.key.id); }
    const g: Section = { id: newId('g'), kind: 'group', name: `Group ${groups.length + 1}`, ctls: [...ids], color };
    update((k) => ({ ...k, sections: [...k.sections.map((s) => (s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.has(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length), g] }));
  }
  function leaveGroup() {
    const ids = new Set(sel);
    update((k) => ({ ...k, sections: k.sections.map((s) => (s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.has(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length) }));
  }
  const setGroup = (id: string, p: Partial<Section>) => update((k) => ({ ...k, sections: k.sections.map((s) => (s.id === id ? { ...s, ...p } : s)) }));
  const deleteGroup = (id: string) => update((k) => ({ ...k, sections: k.sections.filter((s) => s.id !== id) }));
  /** Next colour no other group has (colours stay exclusive). */
  const cycleColor = (g: Section) => { const x = c && nextGroupColor(c, g.color); if (x) setGroup(g.id, { color: x }); };
  const exLabel = (k: Ctl) => {
    const e = execOf.get(k.id);
    if (!e) return extras.has(k.id) ? 'extra' : '';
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
      if (hit) return;
      const id = newId('c');
      update((k) => ({ ...k, ctls: [...k.ctls, { id, kind: tool as CtlKind, x: at.x, y: at.y }] }));
      sel = [id];
      return;
    }
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    if (hit) {
      if (ev.shiftKey || ev.metaKey || ev.ctrlKey) { sel = sel.includes(hit.id) ? sel.filter((x) => x !== hit.id) : [...sel, hit.id]; return; }
      if (!sel.includes(hit.id)) sel = [hit.id];
      moving = { id: hit.id, dx: 0, dy: 0 };
      start = at;
    } else {
      if (!(ev.shiftKey || ev.metaKey || ev.ctrlKey)) sel = [];
      lasso = { x0: at.px, y0: at.py, x1: at.px, y1: at.py };
    }
  }
  let start = { x: 0, y: 0 };
  function boardMove(ev: PointerEvent) {
    if (!board) return;
    const at = cellAt(ev);
    if (moving) moving = { ...moving, dx: at.x - start.x, dy: at.y - start.y };
    else if (lasso) lasso = { ...lasso, x1: at.px, y1: at.py };
  }
  function boardUp() {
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

  let rowKind = $state<CtlKind>('knob');
  let rowCount = $state(8);
  function addRow() {
    const y = c && c.ctls.length ? Math.max(...c.ctls.map((k) => k.y)) + 1 : 0;
    const ids = Array.from({ length: rowCount }, () => newId('c'));
    update((k) => ({ ...k, ctls: [...k.ctls, ...ids.map((id, x) => ({ id, kind: rowKind, x, y }))] }));
    sel = ids;
  }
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

  // While this page is open, controller input does nothing in the console;
  // the controls show their section colour (RGB pads) or a dim light, and
  // the selected ones blink. Refreshed every 2 s (the engine drops it after 5).
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const editLights = $derived(!c?.device ? [] : c.ctls.filter((k) => k.control).map((k) => {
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
    return m.length === 1 && ks.length === 1 && !extras.has(m[0].id) && !extras.has(ks[0].id) ? { main: m[0], key: ks[0] } : null;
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
    const ids = grouped.map((k) => execOf.get(k.id)!).flatMap((e) => [e.key!.id]);
    update((k) => ({ ...k, links: { ...(k.links ?? {}), ...Object.fromEntries(ids.map((id) => [id, ''])) } }));
  }
  const resetGroups = () => update((k) => ({ ...k, links: undefined }));
  function makeExtras(on: boolean) {
    const ids = new Set(sel);
    update((k) => {
      const rest = k.sections.filter((s) => s.kind === 'extras');
      const sec: Section = rest[0] ?? { id: 'extras', kind: 'extras', name: 'Extras', ctls: [], extras: {} };
      const ctls = on ? [...new Set([...sec.ctls, ...ids])] : sec.ctls.filter((x) => !ids.has(x));
      const others = k.sections.filter((s) => s.kind !== 'extras').map((s) => (on && s.kind === 'group' ? { ...s, ctls: s.ctls.filter((x) => !ids.has(x)) } : s)).filter((s) => s.kind !== 'group' || s.ctls.length);
      return { ...k, sections: [...others, ...(ctls.length ? [{ ...sec, ctls }] : [])] };
    });
  }
  const setExtra = (id: string, v: ExtraPlay) => update((k) => ({
    ...k, sections: k.sections.map((s) => (s.kind === 'extras' ? { ...s, extras: { ...(s.extras ?? {}), [id]: v } } : s)),
  }));
  const extraOf = (id: string) => c?.sections.find((s) => s.kind === 'extras')?.extras?.[id] ?? 'none';
  const onScreen = (id: string) => !!c?.sections.find((s) => s.kind === 'extras')?.screen?.includes(id);
  const toggleScreen = (id: string) => update((k) => ({
    ...k, sections: k.sections.map((s) => {
      if (s.kind !== 'extras') return s;
      const on = new Set(s.screen ?? []);
      if (on.has(id)) on.delete(id); else on.add(id);
      return { ...s, screen: [...on] };
    }),
  }));
  const allExtras = $derived(c ? c.ctls.filter((k) => extras.has(k.id)) : []);
  const isRing = $derived(!!c && firstSlot(c) === ringFirst(show?.input));
  const range = (k: Controller) => { const n = surfaceExecs(k).length; return n ? `${k.number}01–${k.number}${String(n).padStart(2, '0')}` : 'no executors'; };
  const bound = $derived(c ? (show?.input?.bindings ?? []).filter((b) => b.surface === c.id).length : 0);
  const devices = $derived([...new Set([...(inp?.devices ?? []).map((d) => d.name), ...(c?.device ? [c.device] : [])])]);
  let preview = $state<'controls' | 'labels'>('controls');
  let big = $state(false);
  // The thumbnail is the whole large preview, scaled down.
  const PV = { w: 1160, h: 620 };
  let thumbW = $state(320);
  const touchT = TEMPLATES.filter((t) => t.touch), hardT = TEMPLATES.filter((t) => !t.touch);
</script>

<div class="ctl">
  <Window title="Surfaces" info="they define the executors" style="width:250px;flex:none">
    <div class="col">
      {#each list as k (k.id)}
        <button type="button" class="tile dev" class:sel={c?.id === k.id && !picking} onclick={() => { selId = k.id; picking = false; sel = []; }}>
          <span class="nm"><span class="m sn2">{k.number}</span> {k.name}</span>
          <span class="l dim">{k.touch ? 'touch only' : k.device || 'no device'} · {range(k)}</span>
          {#if !k.touch && k.device}<span class="l" class:pb={online(k.device)} class:dim={!online(k.device)}>{online(k.device) ? 'Connected' : 'Not connected'}</span>{/if}
        </button>
      {/each}
      {#each loose as d (d.name)}
        <button type="button" class="tile dev" onclick={() => (picking = true)}>
          <span class="nm">{d.name}</span><span class="l pb">Connected</span><span class="l yl">No surface yet: tap to make one</span>
        </button>
      {/each}
      <button type="button" class="tile c sm" class:sel={picking} onclick={() => (picking = !picking)}>+ New surface</button>
      <button type="button" class="tile c sm" disabled={!controller.wantsInput || webControllers.hid !== 'on'} title="MIDI controllers are found by themselves. The browser asks once which USB one this screen may use" onclick={() => webControllers.addHid()}>+ USB controller (F1)</button>
      {#if notRead}<div class="hint err">{notRead}{#if webControllers.midi === 'insecure'} <a href={httpsUrl}>{httpsUrl}</a>{/if}</div>{/if}
      <div class="hint dim">Executors exist only on surfaces: surface 2 has executors 201-299, in reading order. A fader or knob with the key under it is one executor; every other key is one too. Playbacks windows and each screen's playback bar show a surface.</div>
    </div>
  </Window>

  {#if picking || !c}
    <Window title="New surface" info="touch only, or a controller Pult knows, or your own" style="flex:1">
      <div class="tpl">
        <span class="gh dim">Touch only</span>
        {#each touchT as t (t.id)}
          <button type="button" class="tile tp" onclick={() => add(t)}><span class="nm">{t.name}</span><span class="l dim2">{t.note}</span></button>
        {/each}
        <span class="gh dim">Hardware</span>
        {#each hardT as t (t.id)}
          {@const dev = t.match ? (inp?.devices ?? []).find((d) => d.name.toLowerCase().includes(t.match)) : null}
          <button type="button" class="tile tp" onclick={() => add(t)}>
            <span class="row"><span class="nm">{t.name}</span>{#if dev}<span class="m pb">{dev.online ? 'plugged in' : 'seen'}</span>{/if}</span>
            <span class="l dim2">{t.note}</span>
          </button>
        {/each}
      </div>
    </Window>
  {:else}
    <div class="mid">
    <Window title="{c.number} {c.name}" info={c.touch ? 'touch only' : `${c.device || 'no device'} · ${bound} binding${bound === 1 ? '' : 's'} · controller input paused while this page is open`} style="flex:1">
      {#snippet right()}<button type="button" class="tile c xs" class:warn={delArmed} onclick={remove}>{#if delArmed}Tap again: delete{:else}<span class="iw"><Icon n="trash" /> Delete surface</span>{/if}</button>{/snippet}
      <div class="ed">
        <div class="bar">
          <span class="dim">Surface</span>
          <input class="n" type="number" min="1" max="99" value={c.number} aria-label="Surface number" onchange={(e) => setNumber(e.currentTarget.value)} />
          <input class="nmi" value={c.name} aria-label="Surface name" onchange={(e) => update((k) => ({ ...k, name: e.currentTarget.value || k.name }))} />
          <Select label="Numbering" value={c.numbering ?? 'reading'} onchange={(v) => update((k) => ({ ...k, numbering: v === 'strips' ? 'strips' : undefined }))}
            options={[{ value: 'reading', label: 'Numbers in reading order' }, { value: 'strips', label: 'Strips: a column keeps its last digit' }]} />
          <Select label="Device" value={c.touch ? '__touch' : c.device} placeholder="No device yet" onchange={(v) => update((k) => (v === '__touch' ? { ...k, device: '', touch: true } : { ...k, device: v, touch: undefined }))}
            options={[{ value: '__touch', label: 'Touch only (no hardware)' }, { value: '', label: 'No device yet (pick it when plugged in)' }, ...devices.map((d) => ({ value: d, label: d }))]} />
          <span class="sp"></span>
          {#each [{ id: 'select', label: 'Select' }, ...KINDS] as t}
            <button type="button" class="tile c xs" class:sel={tool === t.id} onclick={() => (tool = t.id as typeof tool)}><span class="iw"><Icon n={KIND_ICON[t.id as typeof tool]} /> {t.label}</span></button>
          {/each}
        </div>
        <div class="bar">
          <span class="dim">Add a row of</span>
          <input class="n" type="number" min="1" max="32" bind:value={rowCount} aria-label="How many" />
          <Select label="Kind" value={rowKind} onchange={(v) => (rowKind = v)} options={KINDS.map((k) => ({ value: k.id, label: `${k.label}s` }))} />
          <button type="button" class="tile c xs" onclick={addRow}><span class="iw"><Icon n="plus" /> Add row</span></button>
          <span class="sp"></span>
          {#if !c.touch && c.device}
            {#if queue.length}
              <span class="m wait">Move: {label(c.ctls.find((k) => k.id === queue[0])!)} ({queue.length} left){unsure ? ' · turn it left and right' : ''}</span>
              <button type="button" class="tile c xs" onclick={() => { queue = queue.slice(1); if (!queue.length) learn(false); }}>Skip</button>
              <button type="button" class="tile c xs" onclick={learnStop}>Stop learning</button>
            {:else}
              <button type="button" class="tile c xs" disabled={!c.ctls.length} onclick={() => learnStart(sel.length ? sel : c.ctls.filter((k) => !k.control).map((k) => k.id))}>
                {sel.length ? `Learn ${sel.length} selected` : 'Learn in order'}</button>
            {/if}
          {/if}
        </div>
        <div class="bw">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="board-wrap" onpointerdown={(e) => { if (e.target === e.currentTarget && tool === 'select') sel = []; }}>
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="board" bind:this={board} style="width:{cols * CELL}px;height:{rows * CELL}px;--cell:{CELL}px" class:place={tool !== 'select'}
            onpointerdown={boardDown} onpointermove={boardMove} onpointerup={boardUp} onpointercancel={boardUp}>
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
            {#if lasso}<div class="lasso" style="left:{Math.min(lasso.x0, lasso.x1)}px;top:{Math.min(lasso.y0, lasso.y1)}px;width:{Math.abs(lasso.x1 - lasso.x0)}px;height:{Math.abs(lasso.y1 - lasso.y0)}px"></div>{/if}
          </div>
        </div>
  <button type="button" class="thumb" aria-label="Enlarge the preview" onclick={() => (big = true)} bind:clientWidth={thumbW} style="height:{Math.round(PV.h * thumbW / PV.w) + 16}px">
          {#if execs.length}<div class="tv" style="width:{PV.w}px;height:{PV.h}px;transform:scale({thumbW / PV.w})"><SurfaceView surface={c} display="controls" shape /></div>{:else}<span class="dim">No executors yet</span>{/if}
          <span class="m tl">Preview · tap to enlarge</span>
        </button>
        </div>
        <div class="bar">
          {#if sel.length}
            <span class="dim">{sel.length} selected</span>
            {#if pair}<button type="button" class="tile c xs" onclick={group}>Link: one executor</button>{/if}
            {#if grouped.length}<button type="button" class="tile c xs" onclick={ungroup}>Key on its own</button>{/if}
            {#if selCtls.some((k) => !extras.has(k.id))}<button type="button" class="tile c xs" onclick={makeGroup}>Make group</button>{/if}
            {#if selGroups.length}<button type="button" class="tile c xs" onclick={leaveGroup}>Out of group</button>{/if}
            {#if selCtls.some((k) => !extras.has(k.id))}<button type="button" class="tile c xs" onclick={() => makeExtras(true)}>Make extras</button>{/if}
            {#if selCtls.some((k) => extras.has(k.id))}<button type="button" class="tile c xs" onclick={() => makeExtras(false)}>Executors again</button>{/if}
            <button type="button" class="tile c xs warnb" onclick={deleteSel}>Delete</button>
            {#if selCtls.length}
              {@const hs = selCtls}
              <Select label={hs.length > 1 ? `Height of ${hs.length}` : 'Height'} title="How many cells tall: make a fader as tall as the keys next to it" placeholder="Mixed"
                value={shared(hs.map((k) => String(heightOf(k))))} onchange={(v) => setHeight(hs.map((k) => k.id), Number(v))}
                options={Array.from({ length: MAX_HEIGHT }, (_, i) => ({ value: String(i + 1), label: i ? `${i + 1} cells high` : '1 cell high' }))} />
            {/if}
            {#if one}
              <span class="sp"></span>
              <input class="nmi" value={one.name ?? ''} placeholder={label(one)} aria-label="Control name" onchange={(e) => setCtl(one.id, { name: e.currentTarget.value || undefined })} />
            {/if}
            {#if modeCtls.length}
              {@const many = modeCtls.length > 1}
              <Select label={many ? `Mode of ${modeCtls.length} knobs` : 'Mode'} title={many ? `Mode of ${modeCtls.length} knobs` : 'Mode'} placeholder="Mixed modes"
                value={shared(modeCtls.map((k) => k.mode ?? 'auto'))} onchange={(v) => setCtls(modeCtls.map((k) => k.id), { mode: v === 'auto' ? undefined : v })}
                options={MODES.filter((m) => m.for.includes('encoder')).map((m) => ({ value: m.id, label: m.id === 'auto' ? 'Absolute' : m.label }))} />
            {/if}
            {#if modeCtls.length}
              {@const many = modeCtls.length > 1}
              {@const prof = (inp?.devices ?? []).find((d) => d.name === c?.device)?.profile?.id}
              {@const autos = [...new Set(modeCtls.map((k) => autoRing(prof, k.control)))]}
              <Select label={many ? `Ring of ${modeCtls.length} knobs` : 'Ring'} title="LED ring: how Pult reaches it. What it shows follows the executor function." placeholder="Mixed rings"
                value={shared(modeCtls.map((k) => k.ring ?? 'auto'))} onchange={(v) => setCtls(modeCtls.map((k) => k.id), { ring: v === 'auto' ? undefined : v })}
                options={[{ value: 'auto', label: `Auto · ${autos.length === 1 ? RING_LABEL[autos[0]] : 'from profile'}` }, ...(['none', 'value', 'mackie'] as const).map((r) => ({ value: r, label: RING_LABEL[r] }))]} />
            {/if}
            {#if modeCtls.length}
              {@const many = modeCtls.length > 1}
              {@const order = [...modeCtls].sort((p, q) => p.y - q.y || p.x - q.x)}
              {@const inOrder = order.every((k, i) => k.enc === (i < 5 ? i + 1 : -1))}
              <Select label={many ? `Encoders mode, ${modeCtls.length} knobs` : 'Encoders mode'} title="What the knob turns while the Encoders mode key is on (give a key Encoders mode under Extras)" placeholder="Mixed"
                value={many ? (inOrder ? 'order' : shared(modeCtls.map((k) => String(k.enc ?? 'off')))) : String(modeCtls[0].enc ?? 'off')}
                onchange={(v) => update((k) => ({ ...k, ctls: k.ctls.map((x) => { const i = order.findIndex((o) => o.id === x.id); if (i < 0) return x; const n = v === 'order' ? (i < 5 ? i + 1 : -1) : v === 'off' ? undefined : Number(v); return { ...x, enc: n != null && n >= -1 && n <= 5 ? n : undefined }; }) }))}
                options={[{ value: 'off', label: 'Stays executor' }, { value: '-1', label: 'Nothing (switched off)' }, { value: '0', label: 'Select encoder' }, ...(many ? [{ value: 'order', label: modeCtls.length > 5 ? 'Encoders 1-5, left to right, the rest nothing' : `Encoders 1-${modeCtls.length}, left to right` }] : []), ...[1, 2, 3, 4, 5].map((n) => ({ value: String(n), label: `Encoder ${n}` }))]} />
            {/if}
            {#if !c.touch && execCtls.length}
              <Select label="Page" title="Follow the current page, or always play one page" placeholder="Mixed pages"
                value={shared(execCtls.map((k) => k.page ?? 0))} onchange={(v) => setCtls(execCtls.map((k) => k.id), { page: v || undefined })}
                options={[{ value: 0, label: 'Follows the page' }, ...pagesUpTo.map((n) => ({ value: n, label: `Page ${n} only` }))]} />
            {/if}
            {#if !c.touch}
              <Select label="Motor and lights" title="What Pult sends back to the control" placeholder="Mixed lights"
                value={shared(selCtls.map((k) => (k.feedback == null ? 'auto' : k.feedback ? 'on' : 'off')))} onchange={(v) => setCtls(selCtls.map((k) => k.id), { feedback: v === 'auto' ? undefined : v === 'on' })}
                options={[{ value: 'auto', label: 'Motor and lights: Auto' }, { value: 'on', label: 'Motor and lights: On' }, { value: 'off', label: 'Motor and lights: Off' }]} />
            {/if}
            {#if one?.kind === 'fader' && !c.touch && c.device}
              <button type="button" class="tile c xs" class:sel={touchFor === one.id} title="For motor faders Pult doesn't know: tells it when your hand is on the fader" onclick={() => { if (touchFor) stopTouch(); else if (one.touch) setCtl(one.id, { touch: undefined }); else { touchFor = one.id; learn(true); } }}>{touchFor === one.id ? 'Touch the fader…' : one.touch ? `Forget touch ${controlLabel(one.touch)}` : 'Learn touch'}</button>
            {/if}
            {#if rangeCtls.length}
              {@const many = rangeCtls.length > 1}
              <span class="rg">
              {#if rangeL}
                <span class="rl">Move {rangeL.length > 1 ? 'each' : 'it'} to both ends<span class="m">{rangeL.length > 1 ? `${rangeMoved.length} of ${rangeL.length}` : rangeL[0].hi >= rangeL[0].lo ? rangeText([rangeL[0].lo, rangeL[0].hi]) : '…'}</span></span>
                <button type="button" class="tile c xs" disabled={!rangeMoved.length} onclick={rangeDone}>Done</button>
                <button type="button" class="tile c xs" onclick={() => (rangeL = null)}>Cancel</button>
              {:else}
                <span class="dim">Range</span><span class="m rv">{shared(rangeCtls.map((k) => rangeText(k.range))) ?? 'Mixed'}</span>
                <button type="button" class="tile c xs" title="Move the control to both ends; Pult takes them as 0 and full" onclick={() => (rangeL = rangeCtls.map((k) => ({ id: k.id, lo: 1, hi: 0 })))}>{many ? `Learn ${rangeCtls.length} ranges` : 'Learn range'}</button>
                {#if rangeCtls.some((k) => k.range)}<button type="button" class="tile c xs" onclick={() => setCtls(rangeCtls.map((k) => k.id), { range: undefined })}>Full range</button>{/if}
              {/if}
              </span>
            {/if}
            {#if one}
              {#if one.control}<button type="button" class="tile c xs" onclick={() => setCtl(one.id, { control: undefined })}>Forget {controlLabel(one.control)}</button>{/if}
            {/if}
          {:else}
            <span class="dim">Tap a control, or drag a box around several. Drag to move. Pick a + tool to place controls. Select a fader or knob and a key to link them; select several and Make group to colour them together.</span>
          {/if}
        </div>
        {#if err}<div class="hint err">{err}</div>{/if}
      </div>
    </Window>
    </div>

    <Window title="Executors" info="{range(c)} · {execs.length} executor{execs.length === 1 ? '' : 's'}" style="width:340px;flex:none">
      <div class="col">
        <div class="sec" style="--sc:{EXEC_COLOR}">
          <div class="kv">
            <span class="dim">Executors</span><span class="m">{range(c)}</span>
            <span class="dim">Faders</span><span class="m">{execs.filter((e) => e.kind === 'fader').length}{execs.some((e) => e.kind === 'fader' && !e.key) ? ` (${execs.filter((e) => e.kind === 'fader' && !e.key).length} without a key)` : ''}</span>
            <span class="dim">Knobs</span><span class="m">{execs.filter((e) => e.kind === 'knob').length}</span>
            <span class="dim">Buttons</span><span class="m">{execs.filter((e) => e.kind === 'key').length}</span>
          </div>
          {#if c.links && Object.keys(c.links).length}<button type="button" class="tile c xs" onclick={resetGroups}>Link like the drawing again</button>{/if}
          {#if surfaceExecs(c).length >= 99}<div class="hint err">A surface has at most 99 executors; the rest play nothing.</div>{/if}
        </div>
        <div class="sec" style="--sc:{groups[0]?.color ?? '#777'}">
          <div class="sh"><span class="m">Groups</span><span class="dim l">controls that belong together share a colour</span></div>
          <div class="gl">
            {#each groups as g (g.id)}
              <button type="button" class="sw" style="background:{g.color}" title="Change colour" aria-label="Change the colour of {g.name}" onclick={() => cycleColor(g)}></button>
              <input class="nmi" value={g.name} aria-label="Group name" onchange={(e) => setGroup(g.id, { name: e.currentTarget.value || g.name })} />
              <button type="button" class="tile c xs" title="Select its controls" onclick={() => (sel = [...g.ctls])}>{g.ctls.length}</button>
              <button type="button" class="tile c xs" aria-label="Delete {g.name}" onclick={() => deleteGroup(g.id)}><Icon n="close" /></button>
            {:else}
              <span class="dim l" style="grid-column: 1 / -1">None. Select controls and Make group.</span>
            {/each}
          </div>
        </div>
        <div class="sec" style="--sc:#c46bff">
          <div class="kv">
            <span class="dim">Rings</span>
            {#if show?.input?.rings_off}<span class="row2"><span class="dim">Off: pads play their own executors.</span><button type="button" class="tile c xs" disabled={!execs.length} onclick={() => ringsHere(c)}>Turn on, move here</button></span>
            {:else if isRing}<span class="row2"><span>Controller rings (F1 pads mode) move on this surface.</span><button type="button" class="tile c xs" onclick={ringsOff}>Turn off</button></span>
            {:else}<button type="button" class="tile c xs" disabled={!execs.length} onclick={() => ringsHere(c)}>Rings move here</button>{/if}
            <span class="dim">Grid width</span><Select label="Grid width" title="Keys per row, for every ring" value={gridWidth(show?.input)} onchange={(width) => engine.send({ cmd: 'button_grid', width }).catch((e) => (err = e.message))} options={[4, 5, 6, 8, 10, 12, 16].map((n) => ({ value: n, label: `${n} keys per row` }))} />
            {#if devRing}
              <span class="dim">Ring size</span><Select label="Ring size" value="{devRing.cols}x{devRing.rows}" onchange={(v) => { const [cols, rows] = v.split('x').map(Number); putRing({ cols, rows }); }}
                options={[...new Set([...RING_SIZES, `${devRing.cols}x${devRing.rows}`])].map((v) => ({ value: v, label: `${v.replace('x', ' × ')} pads` }))} />
              <span class="dim">Ring colour</span><span class="row2">{#each RING_COLORS as col (col)}<button type="button" class="rc" class:on={devRing.color === col} style="background:{col}" aria-label="Ring colour {col}" onclick={() => putRing({ color: col })}></button>{/each}</span>
            {/if}
          </div>
        </div>
        <div class="sec" style="--sc:{EXTRA_COLOR}">
          <div class="sh"><span class="m">Extras</span><span class="dim l">controls that play no executor</span></div>
          <div class="kv">
            {#each allExtras as k (k.id)}
              <span class="dim ell">{label(k)}</span>
              <span class="row2">
                <Select label="Plays" value={extraOf(k.id)} onchange={(v) => setExtra(k.id, v as ExtraPlay)}
                  options={extraPlays(k.kind !== 'key' && k.kind !== 'pad', KEY_LABELS).map((x) => ({ value: x.id, label: x.label }))} />
                <button type="button" class="tile c xs scr" class:sel={onScreen(k.id)} disabled={extraOf(k.id) === 'none'} title="Also a button on screen (Playbacks, playback bar)" onclick={() => toggleScreen(k.id)}>{onScreen(k.id) ? 'On screen' : 'Hardware'}</button>
              </span>
            {:else}
              <span class="dim l" style="grid-column: span 2">None. Select controls and Make extras (command keys, page keys, the grand master …).</span>
            {/each}
          </div>
        </div>
      </div>
    </Window>
  {/if}
</div>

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
  .ctl { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .bw { position: relative; flex: 1; min-height: 200px; display: flex; }
  .bw > .board-wrap { flex: 1; }
  .thumb { position: absolute; right: 10px; bottom: 10px; width: 300px; z-index: 2; box-shadow: 0 4px 16px rgba(0,0,0,.6); min-height: 60px; padding: 0; background: #0e0e0e; border: 1px solid #2a2a2a; border-radius: 2px; overflow: hidden; cursor: zoom-in; display: flex; align-items: center; justify-content: center; }
  .thumb:hover { border-color: var(--sel-line); }
  .tv { position: absolute; left: 0; top: 0; transform-origin: 0 0; pointer-events: none; }
  .tl { position: absolute; left: 0; right: 0; bottom: 0; height: 16px; font-size: 9px; color: var(--dim); background: #141414; line-height: 16px; }
  .ov { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, .6); display: flex; align-items: center; justify-content: center; }
  .pop { width: min(1180px, 96vw); height: min(670px, 88vh); background: #141414; border: 1px solid #3a3a3a; border-radius: 3px; display: flex; flex-direction: column; }
  .ph { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border-bottom: 1px solid #262626; }
  .pb2 { flex: 1; min-height: 0; }
  .mid { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .col { display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .dev { min-height: 54px; padding: 6px 10px; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; }
  .nm { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .l { font-size: 11px; }
  .dim2 { color: #a8a8a8; }
  .hint { padding: 8px; font-size: 11px; line-height: 1.5; }
  .err { color: var(--warn); }
  .sm { height: 34px; font-size: 12px; }
  .xs { height: 28px; font-size: 11px; padding: 0 8px; }
  .tile.warn { border-color: var(--red, #e5484d); color: var(--red, #e5484d); }
  .warnb { color: #e58b8b; }
  button:disabled { opacity: .4; cursor: default; }
  input { height: 28px; background: #101010; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font: inherit; font-size: 12px; min-width: 0; }
  input.n { width: 56px; }
  .nmi { width: 180px; }
  .rl { display: inline-flex; gap: 8px; align-items: baseline; color: var(--sel, #e6b84a); font-size: 12px; }
  .rv { font-size: 12px; color: #d8d8d8; }
  .rg { display: inline-flex; gap: 6px; align-items: center; white-space: nowrap; }
  .tpl { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 2px; padding: 3px; }
  .tp { min-height: 76px; padding: 8px 10px; display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; }
  .tp .row { display: flex; justify-content: space-between; width: 100%; gap: 8px; }
  .ed { display: flex; flex-direction: column; gap: 4px; padding: 4px; min-height: 100%; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: 12px; }
  .bar :global(.sel-field), .kv :global(button) { min-width: 0; }
  .sp { flex: 1; }
  .wait { color: #e2b93b; font-size: 12px; animation: pulse 1.4s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: .5; } }
  .board-wrap { flex: 1; min-height: 200px; overflow: auto; background: #0e0e0e; border: 1px solid #262626; border-radius: 2px; }
  .board { position: relative; touch-action: none; user-select: none; }
  /* The grid fades out over its last cells (right and bottom). */
  .board::before { content: ''; position: absolute; inset: 0; pointer-events: none;
    background-image: linear-gradient(#1f1f1f 1px, transparent 1px), linear-gradient(90deg, #1f1f1f 1px, transparent 1px); background-size: var(--cell) var(--cell);
    mask-image: linear-gradient(to right, #000 calc(100% - 2.5 * var(--cell)), transparent), linear-gradient(to bottom, #000 calc(100% - 2.5 * var(--cell)), transparent);
    mask-composite: intersect; -webkit-mask-composite: source-in; }
  .board.place { cursor: copy; }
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
  .encoder .ic { border-style: dotted; }
  .fader .ic { width: 6px; height: 20px; background: #333; border-radius: 2px; box-shadow: inset 0 -8px 0 #888; }
  .key .ic { width: 22px; height: 12px; border-radius: 2px; background: #3a3a3a; border: 1px solid #555; }
  .pad .ic { width: 20px; height: 20px; border-radius: 3px; background: #33302a; border: 1px solid #6b5a24; }
  .cl { font-size: 8px; color: #ddd; white-space: nowrap; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .ex { font-size: 8px; color: #8fd1a4; white-space: nowrap; line-height: 1; }
  .xtra .ex { color: #c3a6ea; }
  .gl { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto auto; gap: 4px; align-items: center; }
  .sw { width: 22px; height: 22px; border-radius: 3px; border: 1px solid rgba(255, 255, 255, .25); padding: 0; }
  .grp { position: absolute; border: 1.5px solid rgba(255, 255, 255, .28); border-radius: 6px; background: rgba(255, 255, 255, .03); pointer-events: none; }
  .ex { color: color-mix(in srgb, var(--sc) 70%, #fff) !important; }
  .ex.nokey { color: #888 !important; }
  .gh { grid-column: 1 / -1; font-size: 11px; padding: 6px 2px 0; }
  .sn2 { color: var(--sel); margin-right: 4px; }
  .cc { font-size: 7.5px; color: #8a8a8a; white-space: nowrap; }
  .lasso { position: absolute; border: 1px dashed var(--sel-line); background: color-mix(in srgb, var(--sel-line) 12%, transparent); pointer-events: none; }
  .sec { border: 1px solid #2a2a2a; border-left: 3px solid var(--sc); border-radius: 2px; background: #151515; padding: 6px; display: flex; flex-direction: column; gap: 6px; }
  .sh { display: flex; align-items: center; gap: 6px; }
  .sw { width: 16px; height: 16px; border-radius: 3px; background: var(--sc); border: 0; flex: none; }
  .sn { flex: 1; height: 26px; }
  .x { background: none; border: 0; color: #888; font-size: 12px; }
  .kv { display: grid; grid-template-columns: 92px 1fr; gap: 4px 8px; align-items: center; font-size: 12px; }
  .row2 { display: flex; align-items: center; gap: 4px; min-width: 0; }
  .kv .row2 > .rc { flex: 1; min-width: 0; height: 28px; padding: 0; border: 2px solid transparent; border-radius: 2px; } .kv .row2 > .rc.on { border-color: #fff; }
  .scr { flex: none; width: 82px; }
  .row2 :global(.sel-field), .row2 > :global(button:first-child) { flex: 1; min-width: 0; }
  .ell { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
