<script lang="ts">
  // MA3 Layout view (board "9 Layout view", gap proposal canvas of the thread
  // "Compare Layout view with MA3"): fixtures and pool objects on a stage
  // plan, live colour, level and values. Tap selects a fixture or runs an
  // element's action, dragging on empty space lassoes (selection order =
  // drag direction). Setup (MA3 Setup): tap / lasso picks elements, drag
  // moves them, the encoder bar moves / sizes / rotates them, Edit opens
  // the element editor (General, Arrangement, Text).
  import { isRange } from '../lib/presetRange';
  import { untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { startDrag } from '../lib/drag';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  import { fixtureAttributes, programmerAttributes } from '../lib/attributes';
  import type { WindowSettings } from '../lib/layout';
  import { PRESET_POOLS, presetNumber, type CueLine, type FixtureId, type Preset } from '../lib/types';
  import { presetColor } from '../lib/color';
  import { presetPicture } from '../lib/presetPicture';
  import { fixedLevels, presetAttributes, presetIsEmpty } from '../lib/presetSteps';
  import { presetPhaser, stripFixed } from '../lib/phaser';
  import { unitExists } from '../lib/fixtureId';
  import { sizeClass, cellsContext, layoutPx } from '../lib/winSize';
  import { places, ROW_COLOURS, transformCells, transforms } from '../lib/matricks';
  import { toMatricks } from '../lib/types';
  import LookSvg from '../components/LookSvg.svelte';
  import AppearanceField from '../components/AppearanceField.svelte';
  import { findLook, type Appearance } from '../lib/appearance';
  import { readMacros } from '../lib/macros';
  import Dropdown from '../components/Dropdown.svelte';
  import PickDropdown, { tapPick, type PickSpec } from '../components/PickDropdown.svelte';
  import { PRESET_TABS, presetStartTab, presetTabOf, presetTabs } from '../lib/lineCells';
  import { holdAction } from '../lib/swipey.svelte';
  import GridMaker, { type Place } from '../components/GridMaker.svelte';
  import { emptyRecipe, nextGrid, putGrid, type GridRecipe, type GridWhat, type PoolLists } from '../lib/grids';
  import { matricks, type StoredMatricks } from '../lib/matricksState.svelte';
  import { layoutHistory } from '../lib/layoutHistory.svelte';
  import { canLight, menuMarks, menuOrder, menuSortable, menuStays, menuSteps, nextEntry, MX_LAYERS, MX_TOP, mxFam, mxFams, mxPlain, mxTop } from '../lib/layoutMenu';
  import { layoutEnc } from '../lib/layoutEnc.svelte';
  import { cueNum } from '../lib/execDisplay';
  import Icon from '../components/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { arrange, arrangeItems, behindFirst, borderWidth, bounds, hollow, isDrawing, nearest, resize, cueRef, duplicate, firstFreeLayout, fitName, freeRow, fromStage, gridAfterLasso, isFixture, itemKey, lassoCells, look, nextElem, objWords, onGrid, place, readLayouts, sameLayouts, containsBox, sizeOf, snapMove, snap as snapHalf,
    copyElements, type Arrangement, type ElemAction, type ElemObjKind, type Layout, type LayoutItem, type Guide } from '../lib/layouts';

  let { id, settings = {} }: { id: string; settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const snapState = $derived(engine.snap);
  const engLayouts = $derived(readLayouts(show?.ui));
  // What this window last wrote, shown until the engine's copy matches it:
  // without it a released fixture flashed back to its old spot, and a second
  // move made before the first one came back was saved over the old layout
  // (the fixture snapped back for good).
  let local = $state<Layout[] | null>(null);
  const layouts = $derived(local ?? engLayouts);
  $effect(() => { if (local && sameLayouts(local, engLayouts)) local = null; });
  // The window's layout; the first one when it is unset or was deleted.
  // A fixed layout number, or "Selected" (also old 'first'): the station's selected layout, else the first.
  const want = $derived(typeof settings.layout === 'number' ? settings.layout : screens.selLayout);
  $effect(() => { if (settings.layout === 'first') untrack(() => screens.setWindowSettings(id, { layout: 'selected' })); });
  const chosen = $derived(want != null && layouts.some((l) => l.id === want) ? want : layouts[0]?.id ?? null);
  const stored = $derived(layouts.find((l) => l.id === chosen) ?? null);
  /** While dragging elements: their new spots, written on release. */
  let moving = $state<LayoutItem[] | null>(null);
  const items = $derived(stored ? behindFirst(moving ? place(stored, moving).items : stored.items) : []);
  let edit = $state(false);
  let renaming = $state<string | null>(null);
  let confirmDelete = $state(false);
  let msg = $state('');
  // Small window (board 15C rule): the edit row keeps the most used keys and
  // folds the rest into ⋯ instead of squeezing every label.
  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(W > 0 ? sizeClass(W, H) : 'large');
  const small = $derived(size === 'small');
  let menu = $state<null | 'pick' | 'more' | 'add' | 'arrange' | 'align' | 'layout' | ElemObjKind>(null);

  // ---- window settings (MA3 Layout View Settings)
  /** Layer: what value elements show (MA3 Layer DMX / Value / Output). */
  const layer = $derived((['off', 'output', 'programmer', 'dmx'] as const).find((x) => x === settings.layer) ?? 'output');
  const lassoFilter = $derived(settings.lassofilter === 'fixtures' || settings.lassofilter === 'others' ? settings.lassofilter : 'all');
  // Lock (window setting): no Setup, no element moves, no zoom / pan. Leaves Setup if it was open.
  const locked = $derived(settings.lock === true);
  $effect(() => { if (locked) untrack(() => { edit = false; }); });
  const showSel = $derived(settings.showsel !== false);
  // Snap Off (0) = free placement; Alt / Option held while dragging does the same once.
  const snapOff = $derived(settings.snap === 0 || settings.snap === 'off');
  // Align to elements (window setting 'guides', on by default): Off = grid snap only, no blue guides.
  const alignOn = $derived(settings.guides !== false);
  const snapStep = $derived([0.25, 0.5, 1].includes(Number(settings.snap)) ? Number(settings.snap) : 0.5);
  /** Grid drawn on every snap point; every 2nd / 4th when the dots would be closer than ~12 px. */
  const gridGap = $derived.by(() => { const ppu = Math.min((W || 800) / (box.w || 1), (H || 500) / (box.h || 1)); let g = snapStep; while (g * ppu < 12 && g < 8) g *= 2; return g; });
  const gridStyle = $derived(settings.grid === 'lines' || settings.grid === 'off' ? settings.grid : 'dots');
  const fitType = $derived(settings.fit === 'canvas' || settings.fit === 'both' ? settings.fit : 'elements');
  const snap = (v: number) => (snapStep === 0.5 ? snapHalf(v) : Math.round(v / snapStep) * snapStep);

  const pr = $derived(snapState?.state.programmer);
  const selected = $derived(new Set(pr?.selection ?? []));
  const active = $derived(new Set(snapState?.selection?.active ?? pr?.selection ?? []));
  // MAtricks on the plan (window setting 'matricks', on by default): while
  // Blocks, Groups, Wings or Shuffle are set, each selected fixture gets its
  // group / wing colour and, at large size, its fan position (X) number.
  const mx = $derived.by(() => {
    const m = toMatricks(pr?.matricks);
    if (settings.matricks === false || !transforms(m)) return null;
    const grid = snapState?.selection?.grid ?? (pr?.selection ?? []).map((f, k): [FixtureId, number, number, number] => [f, k, 0, 0]);
    const at = transformCells(m, places(m, grid.map(([, x, y, z]) => [x, y, z ?? 0])));
    const rowsUsed = at.some((c) => c.y > 0);
    return new Map(grid.map(([f], i) => [String(f), { x: at[i].x, colour: rowsUsed ? ROW_COLOURS[at[i].y % ROW_COLOURS.length] : null }]));
  });
  const prog = $derived(show && pr ? programmerAttributes(show, pr.lines, pr.values) : new Map());
  // Items can be fixtures or cells (301.3).
  const dimmer = { get: (id: FixtureId) => (show ? fixtureAttributes(show, id).includes('Dimmer') : false) };
  const known = { has: (id: FixtureId) => (show ? unitExists(show, id) : false) };
  const fitItems = $derived(fitType === 'elements' || !stored?.canvas ? items
    : fitType === 'canvas' ? [{ e: -1, x: stored.canvas.w / 2, y: stored.canvas.h / 2, w: stored.canvas.w - 1, h: stored.canvas.h - 1 }]
    : [...items, { e: -1, x: stored.canvas.w / 2, y: stored.canvas.h / 2, w: stored.canvas.w - 1, h: stored.canvas.h - 1 }]);
  // The plan keeps its zoom while a fixture is dragged: refitting under the
  // finger made the fixture run away from the pointer and the plan jump.
  // After a drop the plan keeps its view too, and only grows when a fixture
  // lands outside it; it refits on another layout or an explicit Fit / Add / Arrange.
  type Box = { x: number; y: number; w: number; h: number };
  let frozen = $state<Box | null>(null);
  let held = $state<{ layout: number | null; box: Box } | null>(null);
  $effect(() => {
    const b = bounds(fitItems), h = untrack(() => held);
    if (frozen) return;
    if (!h || h.layout !== chosen) { held = { layout: chosen, box: b }; return; }
    if (!containsBox(h.box, b)) {
      const x = Math.min(h.box.x, b.x), y = Math.min(h.box.y, b.y);
      held = { layout: chosen, box: { x, y, w: Math.max(h.box.x + h.box.w, b.x + b.w) - x, h: Math.max(h.box.y + h.box.h, b.y + b.h) - y } };
    }
  });
  const refit = () => (held = null);
  // Zoom / pan (MA3: pinch, two-finger drag; here also wheel and right-drag).
  // A zoomed or panned view is kept per window (setting 'view', for the
  // layout it was made on); Fit goes back to Auto Fit.
  const savedView = $derived.by((): Box | null => {
    const v = typeof settings.view === 'string' ? settings.view.split('|').map(Number) : [];
    return v.length === 5 && v[0] === chosen && v.slice(1).every(Number.isFinite) && v[3] > 0 && v[4] > 0 ? { x: v[1], y: v[2], w: v[3], h: v[4] } : null;
  });
  let live = $state<Box | null>(null); // while a zoom / pan gesture runs
  const manual = $derived(live ?? savedView);
  const box = $derived(frozen ?? manual ?? held?.box ?? bounds(fitItems));
  let saveT: ReturnType<typeof setTimeout> | undefined;
  function setView(v: Box) {
    if (locked) return; // Lock: the plan stays where it is
    live = v;
    clearTimeout(saveT);
    saveT = setTimeout(() => { screens.setWindowSettings(id, { view: [chosen, v.x, v.y, v.w, v.h].map((n) => Math.round((n ?? 0) * 1000) / 1000).join('|') }); }, 300);
  }
  $effect(() => { if (live && savedView && live.x === savedView.x && live.y === savedView.y && live.w === savedView.w) live = null; });
  function fitView() { clearTimeout(saveT); live = null; refit(); screens.setWindowSettings(id, { view: '' }); }
  /** Plan units per screen pixel (preserveAspectRatio meet). */
  const unitPx = () => (svg ? Math.max(box.w / (svg.clientWidth || 1), box.h / (svg.clientHeight || 1)) : 0.01);
  /** Zooms by f around the plan point p, keeping it under the pointer. */
  function zoomView(f: number, p: { x: number; y: number }) {
    const b = box, w = Math.min(400, Math.max(2, b.w * f)), k = w / b.w;
    setView({ x: p.x - (p.x - b.x) * k, y: p.y - (p.y - b.y) * k, w, h: b.h * k });
  }
  function wheel(e: WheelEvent) {
    if (!stored || locked) return;
    e.preventDefault();
    // Trackpad: two-finger scroll pans, pinch (ctrlKey) zooms. Mouse wheel zooms.
    const pan = !e.ctrlKey && e.deltaMode === 0 && (e.deltaX !== 0 || Math.abs(e.deltaY) < 40);
    if (pan) { const u = unitPx(); setView({ ...box, x: box.x + e.deltaX * u, y: box.y + e.deltaY * u }); return; }
    const p = pt(e as unknown as PointerEvent);
    zoomView(Math.exp(e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), p);
  }
  // Two touches: pinch zoom + pan; the lasso / move of the first one is dropped.
  const touches = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; mid: { x: number; y: number }; b: Box; u: number } | null = null;
  let one: { stop(): void } | null = null;
  // Two fingers tapping a menu element that steps on touch: opens its list. Fingers that move zoom / pan as ever.
  const TAP_SLOP = 16;
  /** A sideways swipe on a Next entry menu: this far (px), and clearly more sideways than up or down. */
  const SWIPE = 28;
  let held1: { key: string; at: Element } | null = null; // the element the first finger is on
  let twoTap: { key: string; at: Element; from: Map<number, { x: number; y: number }> } | null = null;
  function touchDown(e: PointerEvent) {
    if (e.pointerType !== 'touch') return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (touches.size > 2) twoTap = null;
    if (touches.size === 1) held1 = null;
    if (touches.size === 2) {
      one?.stop(); one = null; drag = null; moving = null; frozen = null;
      const [a, b] = [...touches.values()];
      pinch = pinchFrom(a, b);
      twoTap = held1 && { ...held1, from: new Map(touches) };
      for (const id of touches.keys()) try { svg?.setPointerCapture(id); } catch { /* gone */ }
    }
  }
  const pinchFrom = (a: { x: number; y: number }, b: { x: number; y: number }) => ({ d: Math.hypot(a.x - b.x, a.y - b.y) || 1, mid: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }, b: { ...box }, u: unitPx() });
  function touchMove(e: PointerEvent) {
    if (!touches.has(e.pointerId)) return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (!pinch || touches.size < 2 || !svg) return;
    const [a, b] = [...touches.values()];
    if (twoTap) {
      const f = twoTap.from.get(e.pointerId);
      if (f && Math.hypot(e.clientX - f.x, e.clientY - f.y) <= TAP_SLOP) return;
      twoTap = null; // it moves: a zoom / pan, from here on
      pinch = pinchFrom(a, b);
    }
    const k = pinch.d / (Math.hypot(a.x - b.x, a.y - b.y) || 1);
    const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    const r = svg.getBoundingClientRect();
    // Plan point under the start midpoint stays under the moving midpoint.
    const sx = pinch.mid.x - r.left - (r.width - pinch.b.w / pinch.u) / 2, sy = pinch.mid.y - r.top - (r.height - pinch.b.h / pinch.u) / 2;
    const px = pinch.b.x + sx * pinch.u, py = pinch.b.y + sy * pinch.u;
    const w = Math.min(400, Math.max(2, pinch.b.w * k)), kk = w / pinch.b.w, u = pinch.u * kk;
    const mx = mid.x - r.left - (r.width - w / u) / 2, my = mid.y - r.top - (r.height - pinch.b.h * kk / u) / 2;
    setView({ x: px - mx * u, y: py - my * u, w, h: pinch.b.h * kk });
  }
  function touchUp(e: PointerEvent) {
    touches.delete(e.pointerId);
    if (touches.size < 2) pinch = null;
    if (touches.size) return;
    if (twoTap && e.type === 'pointerup') openMenu(twoTap.key, twoTap.at);
    twoTap = null; held1 = null;
  }
  // Right (or middle) button drag pans.
  function panDown(e: PointerEvent, tap?: () => void) {
    if (!svg) return;
    const b0 = { ...box }, u = unitPx(), x0 = e.clientX, y0 = e.clientY;
    let moved = !tap;
    startDrag(svg, e, { move: (ev) => { if (!moved && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return; moved = true; setView({ ...b0, x: b0.x - (ev.clientX - x0) * u, y: b0.y - (ev.clientY - y0) * u }); },
      end: (ev, cancelled) => { if (tap && !cancelled && !moved) tap(); } });
  }
  // MA3 Selection Mode: '2d' keeps the lasso's rows and columns in the
  // selection grid, 'linear' makes the lasso one row.
  const selMode = $derived(settings.selection === 'linear' ? 'linear' : '2d');

  function save(ls: Layout[], track = true) {
    if (track) layoutHistory.track(layouts, ls);
    local = ls;
    engine.send({ cmd: 'set_ui', key: 'layouts', value: ls.length ? ls : null })
      // The engine has it; if its copy never matches (another screen wrote
      // meanwhile), show the engine's after a moment.
      .then(() => setTimeout(() => { if (local === ls) local = null; }, 3000))
      .catch((e) => { msg = e.message; if (local === ls) local = null; });
  }
  const saveOne = (l: Layout) => save(layouts.some((x) => x.id === l.id) ? layouts.map((x) => (x.id === l.id ? l : x)) : [...layouts, l]);
  function undoRedo(way: 'undo' | 'redo') {
    const l = stored && layoutHistory[way](stored);
    if (!l) return;
    msg = '';
    save(layouts.map((x) => (x.id === l.id ? l : x)), false);
    refit();
  }
  const choose = (n: number) => { if (typeof settings.layout === 'number') screens.setWindowSettings(id, { layout: n }); else screens.selectLayout(n); confirmDelete = false; renaming = null; picked = []; };

  function newLayout() {
    const n = firstFreeLayout(layouts);
    // A new layout starts with the selection, or every fixture, in a grid.
    const ids = pr?.selection.length ? pr.selection : [...(show?.fixtures ?? [])].sort((a, b) => a.id - b.id).map((f) => f.id);
    saveOne({ id: n, name: `Layout ${n}`, items: arrange('grid', ids) });
    choose(n);
    edit = true;
  }

  // ---- Setup: picked elements (MA3 Setup selection; not the programmer's)
  let picked = $state<string[]>([]);
  const pickedSet = $derived(new Set(picked));
  const pickedItems = $derived(picked.map((k) => items.find((i) => itemKey(i) === k)).filter((i): i is LayoutItem => !!i));
  $effect(() => { if (!edit) picked = []; });
  // The editor shows whatever is picked (no Edit key): ✕ unpicks.
  const editor = $derived(picked.length > 0);
  let edTab = $state<'function' | 'look' | 'text' | 'position'>('function');

  /** Changes the picked elements (or `only`) and saves. */
  function change(fn: (i: LayoutItem, k: number) => LayoutItem, only: LayoutItem[] = pickedItems) {
    if (!stored || !only.length) return;
    saveOne(place(stored, only.map(fn)));
  }
  const centre = (list: LayoutItem[]) => ({ x: list.reduce((a, i) => a + i.x, 0) / list.length, y: list.reduce((a, i) => a + i.y, 0) / list.length });
  const r2 = (v: number) => Math.round(v * 100) / 100;

  // Selection order, all of it: Add and Arrange ignore a Next/Prev step
  // (it used to arrange only the fixtures of the current step).
  const order = () => pr?.selection ?? [];
  function addSelection() {
    if (!stored) return;
    const ids = order().filter((f) => !stored.items.some((i) => i.fixture === f));
    if (!ids.length) { msg = 'Select fixtures that are not in this layout yet'; return; }
    const at = freeRow(stored);
    saveOne(place(stored, arrange('row', ids, at.x, at.y)));
    refit();
  }
  /** Adds an element (pool object, box or text) in the free row and picks it. */
  function addElement(el: Omit<LayoutItem, 'x' | 'y' | 'e'>) {
    if (!stored) return;
    const e = nextElem(stored), at = freeRow(stored), sz = sizeOf({ ...el, e, x: 0, y: 0 });
    const others = stored.items.filter((i) => Math.abs(i.y - at.y) < 1);
    const x = others.length ? Math.max(...others.map((i) => i.x + sizeOf(i).w / 2)) + 0.5 + sz.w / 2 : 1 + sz.w / 2 - 0.5;
    saveOne({ ...stored, items: [...stored.items, { ...el, e, x: snap(x), y: at.y }] });
    picked = [`e${e}`];
    menu = null;
    refit();
  }
  /** Duplicate: copies of the picked elements just right of them; the copies are picked (drag them on). */
  function duplicatePicked() {
    if (!stored) return;
    const d = duplicate(stored, pickedItems);
    if (!d.length) { msg = 'Fixtures have one spot per layout: pick other elements to duplicate'; return; }
    saveOne({ ...stored, items: [...stored.items, ...d] });
    picked = d.map(itemKey);
    refit();
  }
  /** Copy to ▾: the picked elements go into another layout (same as Copy Layout 1.3 Thru 1.8 At Layout 2). */
  function copyPickedTo(n: number) {
    const dst = layouts.find((l) => l.id === n);
    if (!stored || !dst || !pickedItems.length) return;
    const r = copyElements(dst, pickedItems);
    if (!r.keys.length) { ui.echo = { text: `Layout ${n} has those fixtures already`, error: true }; return; }
    save(layouts.map((x) => (x.id === n ? r.layout : x)));
    const els = pickedItems.filter((i) => i.e !== undefined).map((i) => `${stored.id}.${i.e}`);
    ui.echo = { text: els.length === pickedItems.length ? `Copy Layout ${els.join(' + ')} At Layout ${n}` : `Copied ${r.keys.length} elements to Layout ${n}`, error: false };
  }
  function removePicked() {
    if (!stored) return;
    if (picked.length) { saveOne({ ...stored, items: stored.items.filter((i) => !pickedSet.has(itemKey(i))) }); picked = []; }
    else saveOne({ ...stored, items: stored.items.filter((i) => !(isFixture(i) && selected.has(i.fixture))) });
    refit();
  }
  function arrangeSel(kind: Arrangement) {
    if (!stored) return;
    // Picked elements in pick order; else the selected fixtures in selection order.
    const list = pickedItems.length ? pickedItems : order().map((f) => stored.items.find((i) => i.fixture === f)).filter((i): i is LayoutItem => !!i);
    if (!list.length) { msg = 'Pick elements (or select fixtures) to arrange'; return; }
    saveOne(place(stored, arrangeItems(kind, list, list[0].x, list[0].y, snapOff ? 0 : snapStep)));
    menu = null;
    refit();
  }
  /** From stage (MA3 Camera arrangement): top view of the patch's 3D positions. */
  const has3d = $derived((show?.fixtures ?? []).some((f) => f.position));
  function arrangeStage() {
    if (!stored) return;
    // Picked or selected fixtures; every fixture of the layout when there are none.
    const some = pickedItems.length ? pickedItems : stored.items.filter((i) => isFixture(i) && selected.has(i.fixture));
    const list = fromStage((some.length ? some : stored.items).filter(isFixture), (id) => show?.fixtures.find((f) => f.id === parseInt(String(id)))?.position);
    if (!list.length) { msg = 'None of these fixtures has a place in the 3D window'; return; }
    saveOne(place(stored, list));
    menu = null;
    refit();
  }
  type Align = 'left' | 'hcentre' | 'right' | 'top' | 'vcentre' | 'bottom' | 'spreadx' | 'spready';
  /** The picked elements each go to their nearest grid spot (for ones placed off the grid earlier). */
  function gridSel() {
    if (!stored || !picked.length) return;
    const was = pickedItems, now = was.map((i) => onGrid(i, snapOff ? undefined : snapStep));
    if (now.every((i, k) => i.x === was[k].x && i.y === was[k].y)) { msg = 'Already on the grid'; return; }
    saveOne(place(stored, now));
    refit();
  }
  function align(a: Align) {
    const list = pickedItems;
    if (list.length < 2) { msg = 'Pick two or more elements to align'; return; }
    const L = (i: LayoutItem) => i.x - sizeOf(i).w / 2, R = (i: LayoutItem) => i.x + sizeOf(i).w / 2;
    const T = (i: LayoutItem) => i.y - sizeOf(i).h / 2, B = (i: LayoutItem) => i.y + sizeOf(i).h / 2;
    const c = centre(list), n = list.length;
    const f = list[0], l = list[n - 1];
    change((i, k) => {
      switch (a) {
        case 'left': return { ...i, x: r2(Math.min(...list.map(L)) + sizeOf(i).w / 2) };
        case 'right': return { ...i, x: r2(Math.max(...list.map(R)) - sizeOf(i).w / 2) };
        case 'hcentre': return { ...i, x: r2(c.x) };
        case 'top': return { ...i, y: r2(Math.min(...list.map(T)) + sizeOf(i).h / 2) };
        case 'bottom': return { ...i, y: r2(Math.max(...list.map(B)) - sizeOf(i).h / 2) };
        case 'vcentre': return { ...i, y: r2(c.y) };
        // Spread evenly between the first and the last picked (pick order, MA3).
        case 'spreadx': return { ...i, x: r2(f.x + ((l.x - f.x) * k) / (n - 1)) };
        case 'spready': return { ...i, y: r2(f.y + ((l.y - f.y) * k) / (n - 1)) };
      }
    });
    menu = null;
  }
  function rename() {
    if (!stored || renaming === null) return;
    saveOne({ ...stored, name: renaming.trim() || `Layout ${stored.id}` });
    renaming = null;
  }
  function del() {
    if (!stored) return;
    if (!confirmDelete) { confirmDelete = true; return; }
    confirmDelete = false;
    save(layouts.filter((l) => l.id !== stored.id));
    if (typeof settings.layout === 'number') screens.setWindowSettings(id, { layout: 'selected' });
  }
  /** MA3 DimensionW / H: canvas = the elements' area rounded up; tap again to clear. */
  function toggleCanvas() {
    if (!stored) return;
    if (stored.canvas) { const { canvas: _c, ...rest } = stored; saveOne(rest); return; }
    const b = bounds(stored.items);
    saveOne({ ...stored, canvas: { w: Math.ceil(b.x + b.w), h: Math.ceil(b.y + b.h) } });
  }

  // ---- pool objects on the plan
  const POOL_COL: Record<ElemObjKind, string> = { group: '#2b5278', preset: '#55407a', sequence: '#1f6464', cue: '#1f6464', macro: '#7a3560', view: '#4a5568', matricks: '#6a5a2c' };
  const SHORT: Record<ElemObjKind, string> = { group: 'G', preset: 'P', sequence: 'S', cue: 'Q', macro: 'M', view: 'V', matricks: 'MX' };
  const mxPool = $derived(matricks.pool);
  /** The open dropdown (see the `pick` snippet). */
  // Values (MA3 Layer) tile: tap = next, hold or right-click = the list.
  let layerAt = $state<DOMRect | null>(null);
  // Function tab: which pool object the element holds (MA3 element Object), Pult's Dropdown with a tab per pool.
  const OBJ_TABS: { id: ElemObjKind; label: string }[] = [{ id: 'group', label: 'Groups' }, { id: 'preset', label: 'Presets' }, { id: 'sequence', label: 'Sequences' },
    { id: 'cue', label: 'Cues' }, { id: 'macro', label: 'Macros' }, { id: 'view', label: 'Views' }, { id: 'matricks', label: 'MAtricks' }];
  /** Gives the picked element another object. A new kind starts over on Default (its old action,
   * Copy-into target and preset group don't fit it); the same kind keeps them where they still fit. */
  function setObject(kind: ElemObjKind | null, id?: number | string) {
    change((i) => {
      const { obj, action, into, intoMode, release: rel, ...rest } = i;
      if (kind === null) return { ...rest, ...(rest.text ? {} : { text: obj ? objName(obj) ?? 'Box' : 'Box' }) };
      const same = obj?.kind === kind;
      if (!obj && rest.text === 'Box') delete rest.text; // a box's placeholder text would hide the object's name
      const keepInto = same && action === 'into' && into !== undefined && String(into) !== String(id);
      return { ...rest, obj: { kind, id: id!, ...(same && kind === 'preset' && obj?.group !== undefined ? { group: obj.group } : {}) },
        ...(same && action && (action !== 'into' || keepInto) ? { action } : {}),
        ...(keepInto ? { into, ...(intoMode ? { intoMode } : {}) } : {}), ...(same && rel ? { release: rel } : {}) };
    });
  }
  // ---- Function tab: lit tiles, each opens Pult's Dropdown (Copy as: tap cycles, hold lists).
  type FnTile = { k: string; v: string; sub?: string; col?: string; wide?: boolean; tap?: () => void; dd: () => PickSpec };
  let fnList = $state<{ key: string; spec: () => PickSpec; at: DOMRect } | null>(null);
  let fnHold: DOMRect | null = null;
  const openFn = (key: string, el: Element, spec: () => PickSpec) => { const at = el.getBoundingClientRect(); tapPick(spec(), () => (fnList = { key, spec, at })); };
  const ACTION_NOTE: Partial<Record<ElemAction, string>> = { into: 'merge into a target', load: 'arm for the next Go', release: 'back to default', add: 'keep the rest', flash: 'while held', toggle: 'on / off' };
  const objSpec = (): PickSpec => {
    const cur = one1?.obj;
    return { title: 'Object', tabs: OBJ_TABS, tab: cur?.kind ?? 'group', tabOf: (c) => c.words.split(':')[0],
      none: true, noneLabel: 'None · a drawing (box or text)', noneOn: !cur,
      choices: OBJ_TABS.flatMap((t) => objList(t.id).map((o) => ({ words: `${t.id}:${o.id}`, no: String(o.id), name: o.name, on: cur?.kind === t.id && String(cur.id) === String(o.id), pic: picOf(t.id, o.id) }))),
      onpick: (w) => { if (w === null) { setObject(null); return; } const k = w.indexOf(':'); const kind = w.slice(0, k) as ElemObjKind; const raw = w.slice(k + 1); setObject(kind, kind === 'preset' || kind === 'cue' ? raw : Number(raw)); } };
  };
  /** A menu element's objects: toggles in its own pool; one left = a plain element again. */
  const menuObjSpec = (): PickSpec => {
    const it = one1, kind = it?.obj?.kind;
    if (!it || !kind) return { title: '', choices: [], onpick: () => {} };
    const ids = it.menu ?? [it.obj!.id];
    return { title: 'Menu objects', multi: true, ...(kind === 'preset' ? presetTabs : {}), choices: objList(kind).map((o) => ({ words: String(o.id), no: String(o.id), name: o.name, on: ids.some((x) => String(x) === String(o.id)), pic: picOf(kind, o.id) })),
      onpick: (w) => {
        if (w === null) return;
        const o = objList(kind).find((x) => String(x.id) === w);
        if (!o) return;
        const has = ids.some((x) => String(x) === w);
        if (has && ids.length === 1) return;
        const next = has ? ids.filter((x) => String(x) !== w) : [...ids, o.id];
        change((i) => ({ ...i, obj: { ...i.obj!, id: next[0] }, menu: next.length > 1 ? next : undefined }));
      } };
  };
  const defaultDoes = (k: ElemObjKind | 'fixture' | 'box') => (k === 'preset' && pickedItems.every((i) => i.obj?.group !== undefined) ? 'select group, call preset' : DEFAULT_DOES[k]);
  const actSpec = (): PickSpec => {
    const k = kinds[0], cur = allSame((i) => i.action ?? 'default');
    return { title: 'Tap', numbers: false, choices: ACTIONS[k].map((a) => ({ words: a, no: '', name: a === 'default' ? `Default · ${defaultDoes(k)}` : ACTION_LABEL[a].replace('…', ''), note: ACTION_NOTE[a], on: cur === a })),
      onpick: (w) => w && change((i) => ({ ...i, action: w === 'default' ? undefined : (w as ElemAction) })) };
  };
  /** Copy into targets: same pool, not the picked elements themselves (presets: same kind or the All pool). */
  function intoRows(k: ElemObjKind): { id: string | number; name: string }[] {
    const self = (id: string | number) => pickedItems.some((i) => String(i.obj?.id) === String(id));
    if (k === 'group') return (show?.groups ?? []).filter((g) => !self(g.id)).map((g) => ({ id: g.id, name: g.name }));
    if (k === 'matricks') return mxPool.filter((m) => !self(m.id)).map((m) => ({ id: m.id, name: m.name }));
    const pk0 = presetOf(String(one1?.obj?.id));
    return objList('preset').filter((o) => (presetOf(o.id)?.kind === pk0?.kind || presetOf(o.id)?.kind === 'all') && !self(o.id));
  }
  const intoSpec = (k: ElemObjKind): PickSpec => ({ title: 'Into', ...(k === 'preset' ? presetTabs : {}), choices: intoRows(k).map((r) => ({ words: String(r.id), no: String(r.id), name: r.name, on: allSame((i) => i.into) === String(r.id), pic: picOf(k, r.id) })),
    onpick: (w) => w && change((i) => ({ ...i, into: w })) });
  const modeSpec = (): PickSpec => ({ title: 'Copy as', numbers: false, choices: [{ words: 'merge', no: '', name: 'Merge', note: 'only what it sets', on: allSame((i) => i.intoMode ?? 'merge') === 'merge' }, { words: 'overwrite', no: '', name: 'Overwrite', note: 'exact copy', on: allSame((i) => i.intoMode) === 'overwrite' }],
    onpick: (w) => w && change((i) => ({ ...i, intoMode: w === 'overwrite' ? 'overwrite' : undefined })) });
  const groupSpec = (): PickSpec => ({ title: 'On group', none: true, noneLabel: 'The selection', noneOn: pickedItems.every((i) => i.obj?.group === undefined),
    choices: (show?.groups ?? []).map((g) => ({ words: String(g.id), no: String(g.id), name: g.name, on: allSame((i) => i.obj?.group) === g.id })),
    onpick: (w) => change((i) => ({ ...i, obj: { ...i.obj!, group: w == null ? undefined : Number(w) } })) });
  const menuSortSpec = (): PickSpec => ({ title: 'Menu order', numbers: false, fixed: true, choices: [{ words: 'none', no: '', name: 'Unsorted', note: 'as added', on: pickedItems.every((i) => !i.menuSort) }, { words: 'category', no: '', name: 'By category', note: 'Dimmer, Color ...', on: pickedItems.every((i) => i.menuSort === 'category') }],
    onpick: (w) => w && change((i) => ({ ...i, menuSort: w === 'category' ? 'category' : undefined })) });
  const menuTouchSpec = (): PickSpec => ({ title: 'Touch', numbers: false, fixed: true, choices: [{ words: 'menu', no: '', name: 'Opens menu', on: pickedItems.every((i) => !i.menuTouch) }, { words: 'next', no: '', name: 'Next entry', note: '2 fingers: menu', on: pickedItems.every((i) => i.menuTouch === 'next') }],
    onpick: (w) => w && change((i) => ({ ...i, menuTouch: w === 'next' ? 'next' : undefined })) });
  const menuShowSpec = (): PickSpec => ({ title: 'Menu shows', numbers: false, fixed: true, choices: [{ words: 'list', no: '', name: 'List', note: 'rows, small picture', on: pickedItems.every((i) => i.menuShow !== 'tiles') }, { words: 'tiles', no: '', name: 'Tiles', note: 'like pool tiles', on: pickedItems.every((i) => i.menuShow === 'tiles') }],
    onpick: (w) => w && change((i) => ({ ...i, menuShow: w === 'tiles' ? 'tiles' : undefined })) });
  const fnTiles = $derived.by((): FnTile[] => {
    const out: FnTile[] = [];
    const one = pickedItems.length === 1 && one1 && !isFixture(one1) ? one1 : undefined;
    if (one && (one.menu?.length ?? 0) > 1) out.push({ k: 'Object', wide: true, col: POOL_COL[one.obj!.kind], dd: menuObjSpec,
      sub: `Menu · ${one.menu!.length}`, v: one.menu!.map((x) => objName({ kind: one.obj!.kind, id: x }) ?? String(x)).join(', ') });
    else if (one) out.push({ k: 'Object', wide: true, col: one.obj ? POOL_COL[one.obj.kind] : undefined, dd: objSpec,
      sub: one.obj ? objWords(one.obj) : undefined, v: one.obj ? objName(one.obj) || objWords(one.obj) : 'None (drawing)' });
    // Every picked element a menu: one Menu tile sets them all (mixed shows –, a tap makes them all Tiles).
    if (pickedItems.length && pickedItems.every((i) => !isFixture(i) && isMenu(i))) {
      const m = allSame((i) => i.menuShow ?? 'list');
      out.push({ k: 'Menu', dd: menuShowSpec, v: m === undefined ? '–' : m === 'tiles' ? 'Tiles' : 'List',
        tap: () => change((i) => ({ ...i, menuShow: m === 'tiles' ? undefined : 'tiles' })) });
      if (show && pickedItems.some((i) => menuSteps(i, show, mxPool))) {
        const t = allSame((i) => i.menuTouch ?? 'menu');
        out.push({ k: 'Touch', dd: menuTouchSpec, v: t === undefined ? '–' : t === 'next' ? 'Next entry' : 'Opens menu',
          tap: () => change((i) => ({ ...i, menuTouch: t === 'next' ? undefined : 'next' })) });
      }
      if (show && pickedItems.some((i) => menuSortable(i, show, mxPool))) {
        const s = allSame((i) => i.menuSort ?? 'none');
        out.push({ k: 'Order', dd: menuSortSpec, v: s === undefined ? '–' : s === 'category' ? 'By category' : 'Unsorted',
          tap: () => change((i) => ({ ...i, menuSort: s === 'category' ? undefined : 'category' })) });
      }
    }
    if (kinds.length !== 1) return out;
    const k = kinds[0], a = allSame((i) => i.action ?? 'default');
    out.push({ k: 'Tap', wide: !((k === 'group' || k === 'preset' || k === 'matricks') && a === 'into'), dd: actSpec, sub: a === 'default' ? 'Default' : undefined, v: a === undefined ? '–' : a === 'default' ? defaultDoes(k)[0].toUpperCase() + defaultDoes(k).slice(1) : ACTION_LABEL[a].replace('…', '') });
    if ((k === 'group' || k === 'preset' || k === 'matricks') && a === 'into') {
      const t = allSame((i) => i.into), r = t !== undefined ? intoRows(k).find((x) => String(x.id) === t) : undefined;
      const m = allSame((i) => i.intoMode ?? 'merge');
      out.push({ k: 'Copy as', dd: modeSpec, v: m === undefined ? '–' : m === 'overwrite' ? 'Overwrite' : 'Merge',
        tap: () => change((i) => ({ ...i, intoMode: m === 'merge' ? 'overwrite' : undefined })) });
      out.push({ k: 'Into', wide: true, col: POOL_COL[k], dd: () => intoSpec(k), sub: r ? String(r.id) : undefined, v: t === undefined ? (pickedItems.some((i) => i.into) ? '–' : 'Pick…') : r ? r.name || String(r.id) : t });
    }
    if (k === 'preset' && a !== 'into') {
      const g = allSame((i) => i.obj?.group), gg = show?.groups.find((x) => x.id === g);
      out.push({ k: 'On group', wide: true, col: POOL_COL.group, dd: groupSpec, sub: gg ? `Group ${gg.id}` : undefined, v: pickedItems.every((i) => i.obj?.group === undefined) ? 'The selection' : gg ? gg.name || `Group ${gg.id}` : '–' });
    }
    return out;
  });
  let layerHold: DOMRect | null = null;
  const LAYER_NAMES: [string, string][] = [['off', 'Off'], ['output', 'Output'], ['programmer', 'Programmer'], ['dmx', 'DMX']];
  let dd = $state<{ title: string; at: DOMRect; rows: () => { id: string | number; name: string }[]; isOn: (id: string | number) => boolean;
    fn: (id: string | number) => void; multi: boolean; empty: string; presets?: boolean } | null>(null);
  let ddFilter = $state('');
  /** Preset lists get a tab per preset pool. */
  let ddTab = $state('');
  $effect(() => { if (!dd) ddFilter = ''; });
  // A preset list opens on the pool of the current pick, else the first pool with presets.
  $effect(() => {
    const d = dd;
    if (d?.presets) untrack(() => (ddTab = presetStartTab(d.rows().map((r) => ({ no: String(r.id), on: d.isOn(r.id) })))));
  });
  const cueOf = (id: number | string) => { const r = cueRef(id); const sq = show?.sequences.find((q) => q.id === r.seq); const i = sq?.cues.findIndex((c) => c.number === r.cue) ?? -1; return { ...r, sq, i, c: i >= 0 ? sq!.cues[i] : undefined }; };
  /** A cue's colour: the first colour preset its lines call (MA3 cue appearance comes later). */
  function cueColor(lines: CueLine[] | undefined): string | undefined {
    for (const l of lines ?? []) if ('preset' in l.content) { const id = l.content.preset; const p = show?.presets.find((x) => x.id === id); const c = p && show ? presetColor(show, p) : undefined; if (c) return c; }
    return undefined;
  }
  const macros = $derived(readMacros(show?.ui));
  function presetOf(ref: string | number) {
    const [pool, n] = String(ref).split('.').map(Number);
    const kind = PRESET_POOLS.find((p) => p.pool === pool)?.kind;
    return show?.presets.find((p) => p.kind === kind && (p.number ?? p.id) === n);
  }
  /** Pult addition: the element's look while it is lit (selected, running, current cue, held). */
  const litLook = (it: LayoutItem, lit: boolean | null | undefined, base: Appearance | undefined) => (lit && it.litAppearance != null ? findLook(show, it.litAppearance) ?? base : base);
  /** MA3: an element shows its own Appearance, else its pool object's. */
  function elemLook(it: LayoutItem): Appearance | undefined {
    if (isFixture(it)) return undefined;
    if (it.appearance != null) return findLook(show, it.appearance);
    const o = it.obj;
    if (!o) return undefined;
    const n = Number(o.id);
    switch (o.kind) {
      case 'group': return findLook(show, show?.groups.find((g) => g.id === n)?.appearance);
      case 'preset': return findLook(show, presetOf(String(o.id))?.appearance);
      case 'sequence': return findLook(show, show?.sequences.find((q) => q.id === n)?.appearance);
      case 'cue': return findLook(show, cueOf(o.id).c?.appearance);
      case 'macro': return findLook(show, macros.find((m) => m.id === n)?.appearance);
      case 'view': return findLook(show, screens.views.find((v) => v.id === n)?.appearance);
      case 'matricks': return findLook(show, show?.matricks?.find((m) => m.id === n)?.appearance);
    }
  }
  function objName(o: { kind: ElemObjKind; id: number | string }): string | undefined {
    switch (o.kind) {
      case 'group': return show?.groups.find((g) => g.id === o.id)?.name;
      case 'preset': return presetOf(o.id)?.name;
      case 'sequence': return show?.sequences.find((s) => s.id === o.id)?.name;
      case 'cue': return cueOf(o.id).c?.name;
      case 'macro': return macros.find((m) => m.id === o.id)?.name;
      case 'view': return screens.views.find((v) => v.id === o.id)?.name;
      case 'matricks': return mxPool.find((m) => m.id === Number(o.id))?.name;
    }
  }
  /** Objects of a kind, for the + Element list. */
  function objList(kind: ElemObjKind): { id: number | string; name: string }[] {
    switch (kind) {
      case 'group': return (show?.groups ?? []).map((g) => ({ id: g.id, name: g.name }));
      case 'preset': return (show?.presets ?? []).map((p) => ({ id: `${PRESET_POOLS.find((x) => x.kind === p.kind)?.pool ?? 0}.${p.number ?? p.id}`, name: p.name }))
        .sort((a, b) => { const [ap, an] = a.id.split('.').map(Number), [bp, bn] = b.id.split('.').map(Number); return ap - bp || an - bn; });
      case 'sequence': return (show?.sequences ?? []).map((s) => ({ id: s.id, name: s.name }));
      case 'cue': return (show?.sequences ?? []).flatMap((s) => s.cues.map((c) => ({ id: `${s.id}.${c.number}`, name: c.name || `${s.name} ${cueNum(c.number)}` })));
      case 'macro': return macros.map((m) => ({ id: m.id, name: m.name }));
      case 'view': return screens.views.map((v) => ({ id: v.id, name: v.name || `View ${v.id}` }));
      case 'matricks': return mxPool.map((m) => ({ id: m.id, name: m.name }));
    }
  }
  /** MA3 Selection Relevance: a group's fixtures all / some selected. */
  function relevance(o: { kind: ElemObjKind; id: number | string }): 'all' | 'some' | null {
    if (o.kind !== 'group') return null;
    const g = show?.groups.find((x) => x.id === o.id);
    if (!g?.fixtures.length) return null;
    const n = g.fixtures.filter((f) => selected.has(f)).length;
    return n === g.fixtures.length ? 'all' : n ? 'some' : null;
  }
  const playOf = (seq: number) => snapState?.playbacks.find((p) => p.sequence === seq && !p.releasing);

  // ---- busking elements (MA3 colour / effect grid)
  /** Attributes a preset writes, fixed or moving. */
  const presetAttrs = presetAttributes;
  /** Group g At Preset p: the group becomes the selection and gets the preset (as a link). */
  function busk(g: number, ref: string) {
    engine.fire({ cmd: 'select_group', group: g, mode: 'replace' });
    engine.fire({ cmd: 'apply_preset', preset: ref });
    ui.echo = { text: `Group ${g} At Preset ${ref}`, error: false };
  }
  /** Goto Sequence s Cue c (MA3 Goto: the cue's own fade). */
  function gotoCue(id: number | string) {
    const q = cueOf(id);
    if (q.i < 0) { msg = `Sequence ${q.seq} has no cue ${q.cue}`; return; }
    engine.fire({ cmd: 'goto', sequence: q.seq, cue: q.i });
    ui.echo = { text: `Goto Sequence ${q.seq} Cue ${q.cue}`, error: false };
  }
  /** MA3 Load Sequence s Cue c: the next Go / Flash / Temp starts there; while a Flash or Temp
   * holds the sequence it plays at once (Pult addition). */
  function loadCue(id: number | string) {
    const q = cueOf(id);
    if (q.i < 0) { msg = `Sequence ${q.seq} has no cue ${q.cue}`; return; }
    ui.echo = { text: `Load Sequence ${q.seq} Cue ${q.cue}`, error: false };
    // An engine without Load (not restarted since the update) says so instead of doing nothing.
    engine.send({ cmd: 'load', sequence: q.seq, number: q.cue } as never)
      .catch((e: Error) => { msg = `Load failed: ${e.message}`; ui.echo = { text: `Load failed: ${e.message}`, error: true }; });
  }
  const loadedOf = (seq: number) => snapState?.state.loaded?.[String(seq)];
  /** ✕: the row's pool (its `release` kind, e.g. colour) goes back to default: the attributes of
   * that pool's busking presets of the group on this layout (the dimmer stays up). */
  function releaseRow(g: number, kind?: string) {
    const refs = items.filter((i) => i.obj?.kind === 'preset' && i.obj.group === g).map((i) => presetOf(i.obj!.id))
      .filter((p): p is Preset => !!p && (!kind || p.kind === kind));
    const ps = refs.length ? refs : (show?.presets ?? []).filter((p) => p.kind === kind);
    const attributes = [...new Set(ps.flatMap(presetAttrs))];
    if (!attributes.length) { msg = 'Nothing to release: the row has no presets'; return; }
    engine.fire({ cmd: 'select_group', group: g, mode: 'replace' });
    engine.fire({ cmd: 'release', attributes });
    ui.echo = { text: `Group ${g} At Release`, error: false };
  }
  /** What group g wears in a preset pool: the preset (Preset.id) last applied on it, 'release', or
   * nothing. The programmer wins; else the running cues (their current cue's lines). */
  function buskState(g: number, kind: string): { id: number | 'release'; from: 'prog' | 'cue' } | null {
    const scan = (lines: CueLine[] | undefined) => {
      for (const l of [...(lines ?? [])].reverse()) {
        if (!('group' in l.target) || l.target.group !== g) continue;
        const c = l.content;
        if ('preset' in c) { const p = show?.presets.find((x) => x.id === c.preset); if (p?.kind === kind) return p.id; }
        else if ('release' in c) {
          const ks = (show?.presets ?? []).filter((p) => p.kind === kind).flatMap(presetAttrs);
          if (!c.release.length || c.release.some((a) => ks.includes(a))) return 'release' as const;
        }
      }
      return null;
    };
    const p = scan(pr?.lines);
    if (p !== null) return { id: p, from: 'prog' };
    for (const pb of snapState?.playbacks ?? []) {
      if (pb.releasing) continue;
      const c = scan(show?.sequences.find((q) => q.id === pb.sequence)?.cues[pb.cue_index]?.lines);
      if (c !== null) return { id: c, from: 'cue' };
    }
    return null;
  }
  /** Phaser icon from what the phaser moves (MA3 busking grids use icons for effects). */
  const fxIcon = (p: Preset): 'wave' | 'circle' | 'rainbow' | 'star' => {
    const a = presetAttrs(p);
    return a.some((x) => x === 'Pan' || x === 'Tilt') ? 'circle' : a.some((x) => /^Color/.test(x)) ? 'rainbow' : a.includes('Dimmer') ? 'wave' : 'star';
  };

  // ---- Grid of elements (Layout ▾ › Grid of elements…, board I): rows of What + Tap; the layout keeps the recipe.
  let maker = $state<{ start: GridRecipe; editing: boolean } | null>(null);
  /** Place "Where I tap": the recipe waiting for a tap on the plan. */
  let placing = $state<GridRecipe | null>(null);
  /** + Add › Box: the next drag on the plan draws it (MA3 Setup: + then drag an empty area). */
  let drawing = $state(false);
  const gridLists: PoolLists = (w) =>
    w.kind === 'preset' ? objList('preset').filter((o) => String(o.id).split('.')[0] === String(w.pool))
    : w.kind === 'cue' ? ((show?.sequences.find((q) => q.id === w.seq)?.cues ?? []).map((c) => ({ id: `${w.seq}.${c.number}`, name: c.name || '' })))
    : objList(w.kind);
  const gridSwatch = (kind: ElemObjKind, id: number | string) => {
    if (kind === 'preset') { const p = presetOf(String(id)); return p && show ? presetColor(show, p) : undefined; }
    if (kind === 'cue') return cueColor(cueOf(id).c?.lines);
    return undefined;
  };
  const gridActions = (k: ElemObjKind) => ACTIONS[k].filter((a) => a !== 'release').map((a) => ({ a, label: a === 'default' ? `Default · ${DEFAULT_DOES[k]}` : ACTION_LABEL[a] }));
  function gridInto(w: GridWhat): { id: number | string; name: string }[] {
    if (w.kind === 'group') return objList('group');
    if (w.kind === 'matricks') return objList('matricks');
    if (w.kind === 'preset') return objList('preset').filter((o) => { const pool = Number(String(o.id).split('.')[0]); return pool === w.pool || pool === 21; });
    return [];
  }
  /** The grid of the picked elements (one grid), else the layout's only grid. */
  const pickedGrid = $derived.by(() => {
    if (!stored?.grids?.length) return undefined;
    const ids = [...new Set(pickedItems.map((i) => i.grid?.id).filter((x) => x !== undefined))];
    if (ids.length === 1) return stored.grids.find((g) => g.id === ids[0]);
    return !pickedItems.length && stored.grids.length === 1 ? stored.grids[0] : undefined;
  });
  function openMaker(edit?: GridRecipe) {
    if (!stored) return;
    const at = freeRow(stored);
    maker = edit ? { start: edit, editing: true } : { start: emptyRecipe(nextGrid(stored), 0, at.y - 0.5), editing: false };
    menu = null;
  }
  function putRecipe(r: GridRecipe, restyle = true) {
    if (!stored) return;
    const { layout, made } = putGrid(stored, r, gridLists, restyle, snapOff ? 0 : snapStep);
    saveOne(layout);
    picked = made.map(itemKey);
    refit();
  }
  function makeGrid(r: GridRecipe, where: Place) {
    if (!stored) return;
    maker = null;
    if (where === 'tap') { placing = r; msg = 'Tap where the grid goes'; return; }
    const at = freeRow({ ...stored, items: stored.items.filter((i) => i.grid?.id !== r.id) });
    putRecipe(where === 'replace' ? r : { ...r, x: 0, y: at.y - 0.5 });
  }
  function updateGrid(g: GridRecipe) { putRecipe(g, false); msg = `Grid ${g.id} updated`; }

  // ---- tap actions (MA3 element Action)
  const ACTIONS: Record<ElemObjKind | 'fixture' | 'box', ElemAction[]> = {
    fixture: ['default', 'none'], group: ['default', 'add', 'into', 'release', 'none'], preset: ['default', 'into', 'none'],
    sequence: ['default', 'go', 'toggle', 'flash', 'off', 'goto', 'none'], cue: ['default', 'load', 'toggle', 'none'], macro: ['default', 'none'], view: ['default', 'none'], matricks: ['default', 'into', 'none'], box: ['none'] };
  const DEFAULT_DOES: Record<ElemObjKind | 'fixture' | 'box', string> = { fixture: 'select fixture', group: 'select group', preset: 'call preset', sequence: 'select sequence', cue: 'goto cue', macro: 'run macro', view: 'call view', matricks: 'call MAtricks', box: 'nothing' };
  const ALIGN_KEYS: [Align, string, IconName][] = [['left', 'Left', 'alignLeft'], ['hcentre', 'Centre', 'alignCentre'], ['right', 'Right', 'alignRight'], ['top', 'Top', 'alignTop'],
    ['vcentre', 'Middle', 'alignMiddle'], ['bottom', 'Bottom', 'alignBottom'], ['spreadx', 'Spread X', 'spreadX'], ['spready', 'Spread Y', 'spreadY']];
  const ACTION_LABEL: Record<ElemAction, string> = { default: 'Default', select: 'Select', add: 'Add to selection', go: 'Go+', toggle: 'Toggle', flash: 'Flash', off: 'Off', release: 'Release (✕)', none: 'Nothing', into: 'Copy into…', load: 'Load', goto: 'Goto ▾' };
  const kindOf = (i: LayoutItem): ElemObjKind | 'fixture' | 'box' => (isFixture(i) ? 'fixture' : i.obj?.kind ?? 'box');
  function press(i: LayoutItem) {
    const o = i.obj;
    if (!o) return;
    const a = i.action ?? 'default';
    if (a === 'none') return;
    if (ui.line.trim()) { ui.object(objWords({ kind: o.kind, id: o.id })); return; } // Store / Delete / Edit … completes with it
    const seq = Number(o.id);
    switch (a) {
      case 'default':
        if (o.kind === 'preset' && o.group !== undefined) { busk(o.group, String(o.id)); break; }
        if (o.kind === 'cue') { gotoCue(o.id); break; }
        ui.object(objWords(o)); break;
      case 'release': releaseRow(seq, i.release); break;
      case 'add': engine.fire({ cmd: 'select_group', group: seq, mode: 'add' }); break;
      case 'go': engine.fire({ cmd: 'go', sequence: seq }); break;
      case 'toggle':
        if (o.kind === 'cue') { const r = cueRef(o.id); if (playOf(r.seq)?.cue_number === r.cue) engine.fire({ cmd: 'off', sequence: r.seq }); else gotoCue(o.id); break; }
        engine.fire({ cmd: playOf(seq) ? 'off' : 'go', sequence: seq }); break;
      case 'flash': engine.fire({ cmd: 'go', sequence: seq }); break;
      case 'off': engine.fire({ cmd: 'off', sequence: seq }); break;
      case 'load': if (o.kind === 'cue') loadCue(o.id); break;
      case 'into': if (i.into && (o.kind === 'preset' || o.kind === 'group' || o.kind === 'matricks')) copyInto(o.kind, String(o.id), i.into, i.intoMode); break;
    }
  }
  // ---- "set what a cue does" (thread "Drive cues from Layout variables"): elements fill a group or
  // preset that cue lines use, so a Flash key on that sequence plays the new selection / colour.
  // ---- Copy into (one rule for every kind): merge what the element holds into the target;
  // a tap while the target already holds it takes it out again.
  type Vals = Record<string, number>;
  /** One edit plus Update for the cues it touches, in one batch: no "Update cues?" for these on purpose. */
  const holdsVals = (a: Vals | undefined, b: Vals | undefined) => Object.entries(a ?? {}).every(([k, v]) => b?.[k] === v);
  const holdsMap = (a: Record<string, Vals> | undefined, b: Record<string, Vals> | undefined) => Object.entries(a ?? {}).every(([k, v]) => holdsVals(v, b?.[k]));
  /** What moves in a preset (its steps without the fixed values), to tell phasers apart (into.rs moving_part). */
  const movingPart = (p: Preset) => { const ph = presetPhaser(p); return ph ? JSON.stringify({ ...stripFixed(ph), name: '', id: 0 }) : null; };
  /** Preset b holds everything preset a has (into.rs preset_holds). */
  const presetHolds = (a?: Preset, b?: Preset) => {
    if (!a || !b || presetIsEmpty(a)) return false;
    if (isRange(a) || isRange(b)) return isRange(a) && isRange(b) && JSON.stringify(a.range) === JSON.stringify(b.range);
    const fa = fixedLevels(a), fb = fixedLevels(b);
    return holdsVals(fa.shared, fb.shared) && holdsMap(fa.types, fb.types) && holdsMap(fa.fixtures, fb.fixtures)
      && (!presetPhaser(a) || movingPart(a) === movingPart(b));
  };
  const mxVal = (m: StoredMatricks['matricks'], ax: 'x' | 'y' | 'z', k: string) => JSON.stringify((m[ax] as unknown as Record<string, unknown>)[k] ?? mxPlain(k));
  /** The target holds the source: Merge, every feature the source sets is in the target as the source has it; Overwrite, the same settings. */
  const mxHolds = (a: number, b: number, mode?: 'overwrite') => {
    const s = mxPool.find((m) => m.id === a), d = mxPool.find((m) => m.id === b);
    if (!s || !d) return false;
    const fams = mxFams(s.matricks);
    if (!fams.size) return false;
    const keys = (['x', 'y', 'z'] as const).flatMap((ax) => [...new Set([...Object.keys(s.matricks[ax]), ...Object.keys(d.matricks[ax]), ...MX_LAYERS])].map((k) => ({ ax, k })));
    if (mode === 'overwrite') return MX_TOP.every((k) => mxTop(s.matricks, k) === mxTop(d.matricks, k)) && keys.every(({ ax, k }) => mxVal(s.matricks, ax, k) === mxVal(d.matricks, ax, k));
    return keys.filter(({ k }) => fams.has(mxFam(k))).every(({ ax, k }) => mxVal(s.matricks, ax, k) === mxVal(d.matricks, ax, k))
      && MX_TOP.filter((k) => fams.has(mxFam(k))).every((k) => mxTop(s.matricks, k) === mxTop(d.matricks, k));
  };
  /** Copy into (pult-core into.rs): the engine merges the element's object into the
   * target, or takes it out when the target holds it already, and updates the cues that use it. */
  async function copyInto(kind: 'group' | 'preset' | 'matricks', src: string, dst: string, mode?: 'overwrite' | 'out') {
    const ids = kind === 'preset' ? [presetOf(src)?.id, presetOf(dst)?.id] : [Number(src), Number(dst)];
    if (ids.some((x) => x === undefined)) { msg = `No ${kind} ${ids[0] === undefined ? src : dst}`; return; }
    const name = kind === 'matricks' ? 'MAtricks' : kind[0].toUpperCase() + kind.slice(1);
    try {
      const r = await engine.send({ cmd: 'edit', op: 'copy_into', pool: kind, from: ids[0], to: ids[1], ...(mode ? { mode } : {}) } as never) as { in?: boolean } | null;
      ui.echo = { text: r?.in === false ? `Remove ${name} ${src} from ${dst}` : `Copy ${name} ${src} At ${dst} ${mode ? '/Overwrite' : '/Into'}`, error: false };
    } catch (e) { msg = (e as Error).message; }
  }
  /** Same values (the target holds what this element would copy). */
  /** Group g is exactly the selection. */
  // ---- menu elements (Pult addition): one element offers several objects; a tap opens the list.
  const isMenu = (i: LayoutItem) => !!i.obj && ((i.menu?.length ?? 0) > 1 || (i.obj.kind === 'sequence' && i.action === 'goto'));
  const withId = (i: LayoutItem, id: number | string): LayoutItem => ({ ...i, obj: { ...i.obj!, id }, menu: undefined });
  /** The element is lit for this object (same rules as the tile's outline). */
  function litOf(i: LayoutItem): boolean {
    const o = i.obj;
    if (!o) return false;
    if (i.action === 'into' && i.into) {
      if (o.kind === 'matricks') return mxHolds(Number(o.id), Number(i.into), i.intoMode);
      if (o.kind === 'preset') return presetHolds(presetOf(String(o.id)), presetOf(i.into));
      if (o.kind === 'group') { const d = show?.groups.find((g) => g.id === Number(i.into)), s = show?.groups.find((g) => g.id === Number(o.id)); return !!s && !!d && s.fixtures.length > 0 && s.fixtures.every((f) => d.fixtures.includes(f)); }
    }
    if (o.kind === 'sequence') return !!playOf(Number(o.id));
    if (o.kind === 'cue') { const r = cueRef(o.id); return playOf(r.seq)?.cue_number === r.cue; }
    return relevance(o) === 'all';
  }
  /** What a menu element shows: the lit object, else its own text (the first object's name without one). */
  function face(i: LayoutItem): LayoutItem {
    if (!i.obj || (i.menu?.length ?? 0) < 2) return i;
    const lit = i.menu!.filter((x) => litOf(withId(i, x)));
    // Lit: the active objects' names (the element's own text gives way); none lit: the element's text.
    if (!lit.length) return { ...i, obj: { ...i.obj, id: i.menu![0] } };
    return { ...i, obj: { ...i.obj, id: lit[0] }, text: lit.length > 1 ? lit.map((x) => objName({ kind: i.obj!.kind, id: x }) || String(x)).join(' + ') : undefined };
  }
  /** A preset's picture (as on its pool tile), for lists of presets. */
  const picOf = (kind: ElemObjKind, id: number | string) => { if (kind !== 'preset' || !show) return undefined; const p = presetOf(String(id)); return p ? presetPicture(show, p) : undefined; };
  let menuAt = $state<{ key: string; at: DOMRect } | null>(null);
  const menuSpec = (): PickSpec => menuSpecOf(menuAt ? itemOf(menuAt.key) : undefined);
  function menuSpecOf(it: LayoutItem | undefined): PickSpec {
    const o = it?.obj;
    if (!it || !o) return { title: '', choices: [], onpick: () => {} };
    if (o.kind === 'sequence' && it.action === 'goto') {
      const sq = show?.sequences.find((q) => q.id === Number(o.id));
      const cur = playOf(Number(o.id))?.cue_number;
      return { title: `Goto · ${sq?.name ?? `Sequence ${o.id}`}`, tiles: it.menuShow === 'tiles', choices: (sq?.cues ?? []).map((c) => ({ words: String(c.number), no: cueNum(c.number), name: c.name || '', on: cur === c.number, look: findLook(show, c.appearance) })),
        onpick: (w) => w && gotoCue(`${o.id}.${w}`) };
    }
    const KIND: Record<ElemObjKind, string> = { group: 'Group', preset: 'Preset', sequence: 'Sequence', cue: 'Cue', macro: 'Macro', view: 'View', matricks: 'MAtricks' };
    // Copy into menus start with Off: it takes every lit entry back out of the target
    // (a MAtricks setting back to plain, a preset or group removed).
    const lit = it.menu!.filter((x) => litOf(withId(it, x)));
    const off = it.action === 'into' && !!it.into && it.intoMode !== 'overwrite';
    // A mixed menu shows what replaces what: entries with the same mark are one at a time.
    // Several marks show no words: they would squeeze the name out of the row.
    const marks = show ? menuMarks(it, show, mxPool) : null;
    const choices = (show ? menuOrder(it, show, mxPool) : it.menu!).map((x) => ({ words: String(x), no: String(x), name: objName({ kind: o.kind, id: x }) ?? '(missing)', on: litOf(withId(it, x)), look: elemLook(withId({ ...it, appearance: undefined }, x)), pic: picOf(o.kind, x), edge: marks?.get(x)?.colors, note: marks?.get(x)?.names.length === 1 ? marks.get(x)!.names[0] : undefined }));
    return { title: inText(it) || (it.action === 'into' && it.into ? `Copy into ${KIND[o.kind]} ${it.into}` : `${KIND[o.kind]}s`), tiles: it.menuShow === 'tiles', choices,
      none: off, noneLabel: 'Off', noneOn: off && !lit.length,
      // Entries that can be on together: the list stays open. A waiting Store / Delete … takes one entry and closes it.
      multi: !ui.line.trim() && !!show && menuStays(it, show, mxPool),
      onpick: (w) => { if (w === null) { if (off) void takeOut(it, lit); return; } const x = it.menu!.find((m) => String(m) === w); if (x !== undefined) press(withId(it, x)); } };
  }
  /** Touch = Next entry on this element (a waiting Store / Delete ... needs the list to say which one). */
  const stepsOnTouch = (it: LayoutItem | undefined): it is LayoutItem => !!it && !edit && isStep(it) && !ui.line.trim();
  const isStep = (it: LayoutItem) => it.menuTouch === 'next' && !!show && menuSteps(it, show, mxPool);
  /** The entries a touch goes through: the menu's objects that exist and can be lit, or the cues. */
  function stepList(it: LayoutItem) {
    const all = menuSpecOf(it).choices;
    return it.menu && it.action !== 'goto' ? all.filter((c) => canLight(it, c.words, show!, mxPool) && objName({ kind: it.obj!.kind, id: it.obj!.kind === 'preset' || it.obj!.kind === 'cue' ? c.words : Number(c.words) })) : all;
  }
  let sent: { key: string; words: string; at: number } | null = null;
  function stepMenu(key: string, back = false) {
    const it = itemOf(key);
    if (!it || !show) return;
    const spec = menuSpecOf(it), last = sent?.key === key && performance.now() - sent.at < 400 ? sent.words : undefined;
    // Off (words '') comes after the last entry.
    const list = [...stepList(it), ...(spec.none ? [{ words: '', on: !!spec.noneOn }] : [])];
    const w = nextEntry(back ? list.reverse() : list, last);
    if (w === undefined) return;
    sent = { key, words: w, at: performance.now() };
    if (w) spec.onpick(w);
    // A quick touch: what the last one put in isn't shown as lit yet.
    else if (last) void takeOut(it, [last]);
    else spec.onpick(null);
  }
  const openMenu = (key: string, at: Element) => { if (itemOf(key)) menuAt = { key, at: at.getBoundingClientRect() }; };
  /** What a menu element shows at its bottom edge: a stack (a touch opens the list), or one segment per entry (a touch steps). */
  type Mark = { n: number; at: number; step: boolean };
  function markOf(i: LayoutItem): Mark | null {
    if (!show || !isMenu(i)) return null;
    if (!isStep(i)) return { n: 0, at: -1, step: false };
    const c = stepList(i);
    return { n: c.length, at: c.findIndex((x) => x.on), step: c.length > 1 };
  }
  /** Menu Off: one after the other, because each edit builds on the last. */
  async function takeOut(it: LayoutItem, ids: (number | string)[]) {
    const k = it.obj!.kind;
    if (k === 'preset' || k === 'group' || k === 'matricks') for (const x of ids) await copyInto(k, String(x), it.into!, 'out');
  }
  /** Setup: the picked elements of one kind become one menu element (the first keeps its place, look and action). */
  function combinePicked() {
    const els = pickedItems.filter((i) => !isFixture(i) && i.obj);
    if (els.length < 2 || new Set(els.map((i) => i.obj!.kind)).size > 1) return;
    const first = els[0];
    // Pool order (presets "4.11" by pool, then number).
    const key = (x: number | string) => String(x).split('.').map(Number);
    const ids = [...new Set(els.flatMap((i) => i.menu ?? [i.obj!.id]))].sort((a, b) => { const [p, q] = [key(a), key(b)]; return p[0] - q[0] || (p[1] ?? 0) - (q[1] ?? 0); });
    const gone = new Set(els.slice(1).map(itemKey));
    saveOne({ ...stored!, items: stored!.items.filter((i) => !gone.has(itemKey(i))).map((i) => (itemKey(i) === itemKey(first) ? { ...i, menu: [...new Set(ids)], obj: { ...i.obj!, id: ids[0] } } : i)) });
    picked = [itemKey(first)];
  }
  /** Setup: a menu element back into one element per object, in a row under it. */
  function splitPicked() {
    const m = pickedItems.find((i) => (i.menu?.length ?? 0) > 1);
    if (!m) return;
    const sz = sizeOf(m);
    let e = nextElem(stored!);
    const extra = m.menu!.slice(1).map((x, k) => ({ ...withId(m, x), e: e++, x: m.x + (k + 1) * (sz.w + 0.5) }));
    saveOne({ ...stored!, items: [...stored!.items.map((i) => (itemKey(i) === itemKey(m) ? withId(m, m.menu![0]) : i)), ...extra] });
  }
  const release = (i: LayoutItem) => { if (i.obj?.kind === 'sequence' && i.action === 'flash') engine.fire({ cmd: 'off', sequence: Number(i.obj.id) }); };

  // ---- values on elements (MA3 Layer + Value / Bar)
  /** A multi-instance fixture's cells as the snapshot has them ("1.1" … "1.10"). */
  const cellsOf = (f: FixtureId): string[] => (String(f).includes('.') || snapState?.fixtures?.[f] ? [] :
    Object.keys(snapState?.fixtures ?? {}).filter((k) => k.startsWith(`${f}.`)).sort((a, b) => Number(a.split('.')[1]) - Number(b.split('.')[1])));
  function fxValue(f: FixtureId): number | null {
    if (layer === 'off') return null;
    const cells = cellsOf(f);
    if (!dimmer.get(f) && !cells.length) return null;
    const progV = pr?.values as Record<string, Record<string, number>> | undefined;
    // A fixture with cells shows its brightest cell.
    if (layer === 'programmer') { const vs = [String(f), ...cells].map((k) => progV?.[k]?.Dimmer).filter((v): v is number => v !== undefined); return vs.length ? Math.max(...vs) : null; }
    return Math.max(snapState?.fixtures?.[f]?.Dimmer ?? 0, ...cells.map((k) => snapState?.fixtures?.[k]?.Dimmer ?? 0));
  }
  const valText = (v: number) => (layer === 'dmx' ? String(Math.round(v * 255)) : String(Math.round(v * 100)));
  let pw = $state(0), ph = $state(0);
  /** Screen pixels per plan unit: text hides when an element gets too small to read. */
  const ppu = $derived(box.w > 0 && box.h > 0 ? Math.min(pw / box.w, ph / box.h) : 50);
  /** Smallest tap target in screen pixels (about a fingertip on a touchscreen). */
  const TOUCH_PX = 44;

  // ---- Layout encoder bar (MA3): Pos X / Y, Width, Height, Scale, Rotate
  const turn: Record<string, number> = {};
  const stepper = (k: string, fn: (dir: number) => void) => (d: number) => {
    turn[k] = (turn[k] ?? 0) + d;
    if (Math.abs(turn[k]) < 0.04) return;
    const dir = Math.sign(turn[k]); turn[k] = 0; fn(dir);
  };
  const fmt = (v: number | undefined) => (v === undefined ? '–' : String(r2(v)));
  const same = (vals: number[]) => (vals.length && vals.every((v) => v === vals[0]) ? vals[0] : undefined);
  let ownsEnc = false;
  $effect(() => {
    const list = pickedItems;
    if (!(edit && list.length && stored && !locked)) { if (ownsEnc) { untrack(() => layoutEnc.clear()); ownsEnc = false; } return; }
    ownsEnc = true;
    const c = centre(list), n = list.length;
    layoutEnc.title = `Layout ${stored.id} · ${n} element${n === 1 ? '' : 's'}`;
    const X = { id: 'x', name: 'Pos X', fn: 'Layout · Position', text: n === 1 ? fmt(list[0].x) : `${fmt(c.x)} ⌀`, nudge: stepper('x', (d) => change((i) => ({ ...i, x: r2(i.x + d * snapStep) }))) };
    const Y = { id: 'y', name: 'Pos Y', fn: 'Layout · Position', text: n === 1 ? fmt(list[0].y) : `${fmt(c.y)} ⌀`, nudge: stepper('y', (d) => change((i) => ({ ...i, y: r2(i.y + d * snapStep) }))) };
    // One element: its size and turn. Several: the arrangement (MA3 Scale, Ratio, Rotate).
    layoutEnc.encs = n === 1 ? [X, Y,
      { id: 'w', name: 'Width', fn: 'Layout · Size', text: fmt(sizeOf(list[0]).w), nudge: stepper('w', (d) => change((i) => ({ ...i, w: Math.max(0.25, r2(sizeOf(i).w + d * 0.25)) }))) },
      { id: 'h', name: 'Height', fn: 'Layout · Size', text: fmt(sizeOf(list[0]).h), nudge: stepper('h', (d) => change((i) => ({ ...i, h: Math.max(0.25, r2(sizeOf(i).h + d * 0.25)) }))) },
      { id: 'r', name: 'Rotate', fn: 'Layout · Element', text: `${list[0].rot ?? 0}°`, nudge: stepper('r', (d) => change((i) => ({ ...i, rot: ((i.rot ?? 0) + d * 15 + 360) % 360 }))) },
    ] : [X, Y,
      { id: 's', name: 'Scale', fn: 'Layout · Arrangement', text: 'spacing X Y', nudge: stepper('s', (d) => { const k = 1 + d * 0.1; change((i) => ({ ...i, x: r2(c.x + (i.x - c.x) * k), y: r2(c.y + (i.y - c.y) * k) })); }) },
      { id: 'q', name: 'Ratio', fn: 'Layout · Arrangement', text: 'spacing X', nudge: stepper('q', (d) => { const k = 1 + d * 0.1; change((i) => ({ ...i, x: r2(c.x + (i.x - c.x) * k) })); }) },
      { id: 'r', name: 'Rotate', fn: 'Layout · Arrangement', text: '15° steps', nudge: stepper('r', (d) => {
          const a = (d * 15 * Math.PI) / 180, cs = Math.cos(a), sn = Math.sin(a);
          change((i) => ({ ...i, x: r2(c.x + (i.x - c.x) * cs - (i.y - c.y) * sn), y: r2(c.y + (i.x - c.x) * sn + (i.y - c.y) * cs) }));
        }) },
    ];
  });
  $effect(() => () => { if (ownsEnc) layoutEnc.clear(); });

  // ---- pointer: tap, lasso, move
  let svg = $state<SVGSVGElement | null>(null);
  type Drag =
    | { kind: 'lasso'; pointer: number; x0: number; y0: number; x1: number; y1: number }
    | { kind: 'box'; pointer: number; x0: number; y0: number; x1: number; y1: number }
    | { kind: 'size'; pointer: number; hx: number; hy: number; x0: number; y0: number; start: LayoutItem }
    | { kind: 'item'; pointer: number; key: string; x0: number; y0: number; moved: boolean; start: LayoutItem[] };
  let drag = $state<Drag | null>(null);
  /** Alignment guides while elements are dragged. */
  let guides = $state<Guide[]>([]);

  function pt(e: PointerEvent) {
    const m = svg?.getScreenCTM();
    if (!m) return { x: 0, y: 0 };
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return { x: p.x, y: p.y };
  }
  const itemOf = (k: string) => items.find((i) => itemKey(i) === k);
  /** The element nearest to plan point p whose box is within half a fingertip of it, or null. */
  function nearItem(p: { x: number; y: number }): { i: number } | null {
    // Live, drawings do nothing: a tap or lasso goes through to what is on them.
    const i = nearest(items, p, TOUCH_PX / 2 / (ppu || 50), !edit);
    return i < 0 ? null : { i };
  }
  function down(e: PointerEvent, key?: string) {
    if ((e.button === 1 || e.button === 2) && stored) { e.stopPropagation(); e.preventDefault();
      // Right-click on a menu element that steps on touch opens its list; a right-drag pans.
      const el = e.currentTarget as Element, k = key;
      panDown(e, e.button === 2 && k !== undefined && stepsOnTouch(itemOf(k)) ? () => openMenu(k, el) : undefined);
      return;
    }
    if (e.button !== 0 || drag || !svg || pinch) return;
    e.stopPropagation();
    const p = pt(e);
    let step: string | undefined; // steps on release: a second finger may still follow
    let far = 0; // how far the finger ever got: out and back again is neither a tap nor a swipe
    const release = (ev: PointerEvent) => {
      const x = ev.clientX - e.clientX, y = ev.clientY - e.clientY;
      if (Math.max(far, Math.hypot(x, y)) <= TAP_SLOP) stepMenu(step!);
      else if (Math.abs(x) >= SWIPE && Math.abs(x) > 1.5 * Math.abs(y)) stepMenu(step!, x < 0);
    };
    one = startDrag(svg, e, { move: (ev) => { far = Math.max(far, Math.hypot(ev.clientX - e.clientX, ev.clientY - e.clientY)); move(ev); }, end: (ev, cancelled) => { one = null; if (cancelled) cancel(); else { up(); if (step !== undefined && ev) release(ev); } } });
    msg = '';
    if (placing && edit) { const r = placing; placing = null; msg = ''; putRecipe({ ...r, x: p.x, y: p.y }); return; }
    if (drawing && edit) { const x = snapTo(p.x, e), y = snapTo(p.y, e); drawing = false; frozen = { ...box }; drag = { kind: 'box', pointer: e.pointerId, x0: x, y0: y, x1: x, y1: y }; return; }
    // A press near an element (within a fingertip, TOUCH_PX) counts as a press
    // on the nearest one: small or round elements were hard to hit on a touchscreen.
    let at: Element | null = e.currentTarget as Element | null;
    if (key === undefined) { const n = nearItem(p); if (n) { key = itemKey(items[n.i]); at = svg.querySelectorAll('g.el')[n.i] ?? at; } }
    if (key === undefined) { drag = { kind: 'lasso', pointer: e.pointerId, x0: p.x, y0: p.y, x1: p.x, y1: p.y }; return; }
    const it = itemOf(key)!;
    // Outside Setup a pool element acts on press (Flash needs the release).
    if (!edit && !isFixture(it)) {
      if (stepsOnTouch(it)) { step = key; if (e.pointerType === 'touch') held1 = { key, at: at ?? svg }; }
      else if (isMenu(it)) openMenu(key, at ?? svg);
      else press(it);
    }
    // In Setup, dragging a picked element moves every picked one with it;
    // outside Setup, dragging a selected fixture moves nothing (it lassoes).
    const group = edit ? (pickedSet.has(key) ? items.filter((i) => pickedSet.has(itemKey(i))) : [it]) : [it];
    drag = { kind: 'item', pointer: e.pointerId, key, x0: p.x, y0: p.y, moved: false, start: group };
    frozen = { ...box };
  }
  const snapTo = (v: number, e: PointerEvent) => (snapOff || e.altKey ? v : snap(v));
  /** The eight resize handles of the one picked element: which edges each moves, and where it sits.
   * Small elements keep the corner bottom right; squares and round ones the corners only. */
  const handles = $derived.by(() => {
    if (!edit || locked || !rights.canProgram || picked.length !== 1) return null;
    const it = items.find((i) => itemKey(i) === picked[0]);
    if (!it) return null;
    const { w, h } = sizeOf(it), wide = w * ppu, high = h * ppu, corner = it.shape === 'round' || it.shape === 'square';
    const all = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];
    return { it, w, h, at: all.filter(([x, y]) => (x && y ? Math.min(wide, high) >= 40 || (x > 0 && y > 0) : !corner && (x ? high : wide) >= 90)) };
  });
  function sizeDown(e: PointerEvent, it: LayoutItem, hx: number, hy: number) {
    if (e.button !== 0 || drag || !svg || pinch) return;
    e.stopPropagation();
    const p = pt(e);
    one = startDrag(svg, e, { move, end: (_ev, cancelled) => { one = null; if (cancelled) cancel(); else up(); } });
    drag = { kind: 'size', pointer: e.pointerId, hx, hy, x0: p.x, y0: p.y, start: it };
    frozen = { ...box };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const p = pt(e);
    if (drag.kind === 'box') { drag.x1 = snapTo(p.x, e); drag.y1 = snapTo(p.y, e); return; }
    if (drag.kind === 'size') {
      const k = itemKey(drag.start), free = snapOff || e.altKey;
      if (!moving && Math.hypot(p.x - drag.x0, p.y - drag.y0) < 5 * unitPx()) return;
      const s = resize(drag.start, drag.hx, drag.hy, p.x - drag.x0, p.y - drag.y0, free || !alignOn ? [] : items.filter((i) => itemKey(i) !== k), free ? 0 : snapStep, 8 * unitPx());
      guides = s.guides; moving = [s.item];
      return;
    }
    if (drag.kind === 'lasso') { drag.x1 = p.x; drag.y1 = p.y; return; }
    const dx = p.x - drag.x0, dy = p.y - drag.y0;
    // Dead zone in screen pixels (in plan units it grew huge when zoomed in, and the element leapt when it let go).
    if (!drag.moved && Math.hypot(dx, dy) < 5 * unitPx()) return;
    drag.moved = true;
    // Outside Setup (or locked) a drag that starts on a fixture lassoes, as on
    // empty space (on a packed plan there may be no empty space to start from).
    if (!(edit && rights.canProgram) || locked) {
      const it = itemOf(drag.key);
      if (it && !isFixture(it)) return;
      const at = it ?? { x: drag.x0, y: drag.y0 };
      drag = { kind: 'lasso', pointer: drag.pointer, x0: at.x, y0: at.y, x1: p.x, y1: p.y };
      return;
    }
    if (!pickedSet.has(drag.key)) picked = [drag.key];
    // Snaps while dragging, so the element lands where it is shown (it used to
    // follow freely and jump on release). The moved block's edges or centre line
    // up with other elements (guides), else with the grid. Alt = no snapping.
    const keys = new Set(drag.start.map(itemKey));
    const free = snapOff || e.altKey;
    const s = free ? { dx, dy, guides: [] } : snapMove(drag.start, alignOn ? items.filter((i) => !keys.has(itemKey(i))) : [], dx, dy, snapStep, 8 * unitPx());
    guides = s.guides;
    const r4 = (v: number) => Math.round(v * 10000) / 10000;
    moving = drag.start.map((i) => ({ ...i, x: r4(i.x + s.dx), y: r4(i.y + s.dy) }));
  }
  /** MA3 Assign Group 3 + a tap on the layout: the element goes there. */
  function assignAt(p: { x: number; y: number }): boolean {
    const c = /^\s*(?:assign|ass|as)\s+(?:sequence|seq|s)\s+(\d+)\s+(?:cue|cu|q)\s+([\d.]+)\s*$/i.exec(ui.line);
    if (c && stored && rights.canProgram) {
      const e = nextElem(stored), id = `${c[1]}.${c[2]}`;
      saveOne({ ...stored, items: [...stored.items, { e, obj: { kind: 'cue', id }, x: snap(p.x), y: snap(p.y) }] });
      ui.line = '';
      ui.echo = { text: `Assign Sequence ${c[1]} Cue ${c[2]} At Layout ${stored.id}`, error: false };
      return true;
    }
    const m = /^\s*(?:assign|ass|as)\s+(group|preset|sequence|macro|view|g|p|seq|m|v)\s+([\d.]+)\s*$/i.exec(ui.line);
    if (!m || !stored || !rights.canProgram) return false;
    const w = m[1].toLowerCase();
    const kind: ElemObjKind = w.startsWith('g') ? 'group' : w.startsWith('p') ? 'preset' : w.startsWith('s') ? 'sequence' : w.startsWith('m') ? 'macro' : 'view';
    const e = nextElem(stored);
    saveOne({ ...stored, items: [...stored.items, { e, obj: { kind, id: kind === 'preset' ? m[2] : Number(m[2]) }, x: snap(p.x), y: snap(p.y) }] });
    ui.line = '';
    ui.echo = { text: `Assign ${objWords({ kind, id: m[2] })} At Layout ${stored.id}`, error: false };
    return true;
  }
  function up() {
    const d = drag;
    drag = null;
    frozen = null;
    if (!d) return;
    if (d.kind === 'size') {
      if (moving && stored) saveOne(place(stored, moving));
      moving = null; guides = [];
      return;
    }
    if (d.kind === 'box') {
      if (!stored) return;
      // A tap instead of a drag puts a box of the usual size there.
      const tap = Math.abs(d.x1 - d.x0) < 0.25 || Math.abs(d.y1 - d.y0) < 0.25;
      const w = tap ? 3 : r2(Math.abs(d.x1 - d.x0)), h = tap ? 2 : r2(Math.abs(d.y1 - d.y0));
      const e = nextElem(stored);
      saveOne({ ...stored, items: [...stored.items, { e, x: tap ? d.x0 : (d.x0 + d.x1) / 2, y: tap ? d.y0 : (d.y0 + d.y1) / 2, w, h, border: '#8f8f8f', borderW: 0.08, textIn: false, textPos: 'above' }] });
      picked = [`e${e}`]; edTab = 'look'; msg = '';
      return;
    }
    if (d.kind === 'lasso') {
      if (Math.hypot(d.x1 - d.x0, d.y1 - d.y0) < 0.3) {
        if (assignAt({ x: d.x0, y: d.y0 })) return;
        if (edit) picked = []; // tap on empty plan: nothing picked
        return;
      }
      if (edit) {
        // Setup lasso picks elements (MA3 Lasso Filter: All / Fixtures / Others), rows top to bottom.
        const [lx, hx] = [Math.min(d.x0, d.x1), Math.max(d.x0, d.x1)], [ly, hy] = [Math.min(d.y0, d.y1), Math.max(d.y0, d.y1)];
        // A see-through box only when all of it is lassoed, so its contents can be picked without it.
        const inside = items.filter((i) => { const { w, h } = hollow(i) ? sizeOf(i) : { w: 0, h: 0 }; return i.x - w / 2 >= lx && i.x + w / 2 <= hx && i.y - h / 2 >= ly && i.y + h / 2 <= hy; })
          .filter((i) => lassoFilter === 'all' || (lassoFilter === 'fixtures') === isFixture(i))
          .sort((a, b) => a.y - b.y || a.x - b.x).map(itemKey);
        picked = [...picked, ...inside.filter((k) => !pickedSet.has(k))];
        return;
      }
      const cells = lassoCells(items, d.x0, d.y0, d.x1, d.y1);
      const ids = cells.map((c) => c.fixture);
      if (!ids.length) return;
      // Cells the selection has now (none when the next selection starts fresh).
      const old = pr?.fresh || !pr?.selection.length ? [] : (snapState?.selection?.grid?.map(([f, x, y]): [FixtureId, number, number] => [f, x, y]) ?? pr.selection.map((f, k): [FixtureId, number, number] => [f, k, 0]));
      const mode = ui.lassoMode;
      engine.fire({ cmd: 'select', fixtures: ids, mode });
      if (selMode === '2d' && mode === 'add') {
        const g = gridAfterLasso(old, cells);
        if (g) engine.fire({ cmd: 'set_grid', cells: g.map(([fixture, x, y]) => ({ fixture, x, y })) });
      }
      ui.lassoDone(ids, mode);
      return;
    }
    const it = itemOf(d.key);
    if (!d.moved) {
      if (edit) { picked = pickedSet.has(d.key) ? picked.filter((k) => k !== d.key) : [...picked, d.key]; return; }
      if (it && isFixture(it) && (it.action ?? 'default') !== 'none') {
        // A tap with something typed completes the command, as on MA3.
        const f = it.fixture;
        ui.object(`Fixture ${f}`, () => engine.fire({ cmd: 'select', fixtures: [f], mode: 'toggle' }));
      }
      if (it && !isFixture(it)) release(it);
      return;
    }
    if (it && !isFixture(it) && !edit) release(it);
    if (moving && stored) {
      // Already snapped while dragging (the block keeps its shape: a dragged circle stays a circle).
      saveOne(place(stored, moving));
    }
    moving = null;
    guides = [];
  }
  // Cancelled, capture lost or window blurred without a pointerup: drop the gesture.
  function cancel() { drag = null; moving = null; frozen = null; guides = []; }
  const lassoRect = $derived(drag?.kind === 'lasso' || drag?.kind === 'box' ? { x: Math.min(drag.x0, drag.x1), y: Math.min(drag.y0, drag.y1), w: Math.abs(drag.x1 - drag.x0), h: Math.abs(drag.y1 - drag.y0) } : null);
  /** Custom text placed outside the element (Above / Below / Left / Right); a drawing keeps Left / Right inside, aligned.
   * A fixture's text sits below by default. Center = the text replaces the name inside. */
  /** What Text › Position / Size act on: the custom text, else (pool elements) the name while Show name is on. */
  const label = (i: LayoutItem): string | undefined => i.text || (i.obj && !isFixture(i) && flag('name', i) ? objName(i.obj) : undefined);
  /** Text › Inside / Outside applies to tile elements (rect / square pool objects, cues) and drawings;
   * fixtures and round elements keep the old rule (Center inside, the rest beside). */
  const tileEl = (i: LayoutItem) => !isFixture(i) && i.shape !== 'round';
  const inMode = (i: LayoutItem) => i.textIn ?? (i.obj ? !i.textPos || i.textPos === 'center' : i.textPos !== 'above' && i.textPos !== 'below');
  /** Where the text sits inside a tile element; undefined = its usual corner (drawings: the middle). */
  const inPos = (i: LayoutItem) => (tileEl(i) && inMode(i) ? i.textPos : undefined);
  /** Text placed outside the element (Above / Below / Left / Right). A fixture's text sits below by default. */
  const outPos = (i: LayoutItem): 'above' | 'below' | 'left' | 'right' | null => {
    if (!label(i)) return null;
    if (tileEl(i)) return inMode(i) ? null : !i.textPos || i.textPos === 'center' ? 'below' : i.textPos;
    const p = i.textPos ?? (isFixture(i) ? 'below' : 'center');
    return p === 'center' ? null : p;
  };
  /** A name / text drawn inside at Text › Position: x, anchor and nm's y (baseline of the last line). */
  const placeIn = (pos: string, s: string, w: number, h: number, size: number) => {
    const f = fitName(s, w - 0.3, size), lh = f.size * 1.1, n = f.lines.length;
    const first = pos === 'above' ? -h / 2 + 0.1 + f.size * 0.8 : pos === 'below' ? h / 2 - 0.2 - (n - 1) * lh : -((n - 1) * lh) / 2 + f.size * 0.35;
    return { x: pos === 'left' ? -w / 2 + 0.22 : pos === 'right' ? w / 2 - 0.15 : 0, y: first + (n - 1) * lh, anchor: (pos === 'left' ? 'start' : pos === 'right' ? 'end' : 'middle') as 'start' | 'middle' | 'end' };
  };
  /** The custom text shown inside instead of the name (at Center). */
  const inText = (i: LayoutItem) => (outPos(i) ? undefined : i.text);
  /** The name moved outside: not drawn inside too. */
  const nameOut = (i: LayoutItem) => !!outPos(i) && !i.text;
  /** Name font size inside: follows Text › Size. */
  /** Room a menu's mark takes at the bottom edge: progress bars sit above it. */
  const markH = (m: Mark | null) => (m ? (m.step ? 0.16 : 0.14) : 0);
  /** Font size (0.2 at most) that fits `s` into `w`; `em` = the width of a character. */
  const shrink = (s: string, em: number, w: number) => Math.min(0.2, w / (Math.max(1, s.length) * em));
  const nameSize = (i: LayoutItem, base: number) => (outPos(i) ? base : base * (i.textSize ?? 1));
  const fit = (s: string | undefined, w: number, size: number) => { const max = Math.max(3, Math.floor(w / (size * 0.6))); return !s ? '' : s.length > max ? s.slice(0, max - 1) + '…' : s; };
  // Element editor helpers (multi-edit: a field that differs shows "–").
  const one1 = $derived(pickedItems[0]);
  const allSame = <T,>(f: (i: LayoutItem) => T) => { const v = pickedItems.map(f); return v.every((x) => x === v[0]) ? v[0] : undefined; };
  const flag = (k: 'name' | 'id' | 'value' | 'bar' | 'border' | 'edge' | 'action', i: LayoutItem) => i.show?.[k] ?? (i.shape === 'round' && !isFixture(i) ? false :k === 'value' || k === 'bar' ? isFixture(i) || i.obj?.kind === 'sequence' : k === 'border' ? !!i.obj || isFixture(i) : true);
  // Border: thickness and colour (MA3 Border Size / Border Color).
  const LINES: [string, number][] = [['Thin', 0.03], ['Medium', 0.08], ['Thick', 0.16]];
  const LINE_COLS = ['', '#8f8f8f', '#f2f2f2', '#4d8fd1', '#9a6fd0', '#e08a3c', '#d0504a'];
  const lineCol = (i: LayoutItem) => i.border ?? '#3a3a3a';
  /** Has a border of its own (else the element keeps its usual thin one). */
  const ownLine = (i: LayoutItem) => flag('border', i) && (i.border !== undefined || i.borderW !== undefined);
  const SWATCHES = ['', '#1d2a33', '#2a2433', '#332a1d', '#1d3324', '#3a1f1f', '#2b2b2b'];
  const kinds = $derived([...new Set(pickedItems.map(kindOf))]);
</script>

{#snippet chip(label: string, on: boolean, fn: () => void, title = '')}
  <button type="button" class="tile c tool" class:sel={on} aria-pressed={on} {title} onclick={fn}>{label}</button>
{/snippet}
{#snippet pick(rows: { id: string | number; name: string }[], isOn: (id: string | number) => boolean, fn: (id: string | number) => void, empty = 'Nothing stored yet.', col = '', title = 'Choose', multi = false)}
  <!-- A dropdown (Moriz 13 Dec): the button shows what is chosen; tap it for the list (typing filters). -->
  {@const on = rows.filter((r) => isOn(r.id))}
  <button type="button" class="ddb" class:pc={!!col} style={col ? `--pc:${col}` : ''}
    onclick={(e) => (dd = { title, at: e.currentTarget.getBoundingClientRect(), rows: () => rows, isOn, fn, multi, empty })}>
    <span class="v">{#if on.length}{on.map((r) => (String(r.id) === '–' ? r.name : `${r.id} ${r.name}`)).join(', ')}{:else}<span class="dim">{rows.length ? `${title}…` : empty}</span>{/if}</span><span class="car"><Icon n="down" /></span>
  </button>
{/snippet}
{#snippet nm(text: string, w: number, size: number, x: number, y: number, cls: string, fill: string | undefined, anchor: 'start' | 'middle' | 'end' = 'start', down = false)}
  <!-- A name that shrinks, then wraps to two lines, before it is cut (Moriz 13 Dec). y = the last line's baseline (down: the first's). -->
  {@const f = fitName(text, w, size)}
  <text {x} y={down ? y : y - (f.lines.length - 1) * f.size * 1.1} class={cls} {fill} text-anchor={anchor} style="font-size:{f.size}px">{#each f.lines as l, i (i)}<tspan {x} dy={i ? f.size * 1.1 : 0}>{l}</tspan>{/each}</text>
{/snippet}
<!-- The element's border, inside its edge. A lit element keeps its thickness and takes the state's colour. -->
{#snippet line(i: LayoutItem, sz: { w: number; h: number }, col?: string, dash = false)}
  {@const lw = Math.min(borderWidth(i), sz.w, sz.h)}
  <rect class="ln" x={-sz.w / 2 + lw / 2} y={-sz.h / 2 + lw / 2} width={sz.w - lw} height={sz.h - lw} rx="0.04" fill="none" stroke={col ?? lineCol(i)} stroke-width={lw} stroke-dasharray={dash ? '0.12 0.08' : 'none'} />
{/snippet}
<!-- A menu's mark lies over the bottom edge of the full-size tile, so nothing inside moves (Moriz 29 Dec).
     `lit` = the state's colour, `on` = on an appearance (needs a dark ground). -->
{#snippet menuMark(m: Mark, sz: { w: number; h: number }, lit: string | undefined, on: boolean)}
  {#if !m.step}
    {@const c = lit ?? '#7a7a7a'}
    <rect x={-sz.w / 2} y={sz.h / 2 - 0.13} width={sz.w} height="0.145" fill="#0b0b0b" />
    {#each [[0.14, 0.045], [0.08, 0.03], [0.03, 0.03]] as [y, h], q (q)}<rect x={-sz.w / 2} y={sz.h / 2 - y} width={sz.w} height={h} fill={c} opacity={q ? 0.75 : 1} />{/each}
  {:else}
    {@const w = sz.w - 0.3}{@const gap = 0.05}{@const sw = (w - gap * (m.n - 1)) / m.n}{@const y = sz.h / 2 - 0.14}
    {#if on}<rect x={-sz.w / 2 + 0.07} y={sz.h / 2 - 0.21} width={sz.w - 0.14} height="0.14" fill="#000b" />{/if}
    {#if sw >= 0.08}{#each Array(m.n) as _, q (q)}<rect x={-w / 2 + q * (sw + gap)} {y} width={sw} height="0.05" fill={q === m.at ? lit ?? '#e6e6e6' : '#5c5c5c'} />{/each}
    {:else}<rect x={-w / 2} {y} width={w} height="0.05" fill="#5c5c5c" />{#if m.at >= 0}<rect x={-w / 2 + (w - 0.16) * m.at / (m.n - 1)} {y} width="0.16" height="0.05" fill={lit ?? '#e6e6e6'} />{/if}{/if}
  {/if}
{/snippet}
{#snippet stepper2(label: string, val: number | undefined, fn: (d: number) => void, step = 0.25)}
  <div class="fld"><span class="fl">{label}</span>
    <button type="button" class="tile c pm" onclick={() => fn(-step)}>−</button><span class="fv m">{val === undefined ? '–' : r2(val)}</span><button type="button" class="tile c pm" onclick={() => fn(step)}>+</button></div>
{/snippet}

<div class="lv s{size[0]}" class:small bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if edit && stored}
    <!-- Setup: one row. Tapping an element picks it and opens its editor on the right. -->
    <div class="bar">
      <button type="button" class="tile c tool" class:sel={menu === 'add' || (menu !== null && ['group', 'preset', 'sequence', 'cue', 'macro', 'view', 'matricks'].includes(menu))} title="Add an element" aria-label="Add" onclick={() => (menu = menu === 'add' ? null : 'add')}><span class="iw"><Icon n="plus" size={18} /> <Icon n="down" /></span></button>
      <button type="button" class="tile c tool" class:sel={menu === 'arrange'} onclick={() => (menu = menu === 'arrange' ? null : 'arrange')}><span class="iw">Arrange <Icon n="down" /></span></button>
      <button type="button" class="tile c tool" disabled={!pickedItems.some((i) => !isFixture(i))} title="Duplicate: copies of the picked elements, placed right of them" aria-label="Duplicate" onclick={duplicatePicked}><Icon n="duplicate" size={18} /></button>
      <button type="button" class="tile c tool" disabled={!picked.length || layouts.length < 2} title="Copy to: copies of the picked elements into another layout" aria-label="Copy to" onclick={(e) => (dd = { title: `Copy ${picked.length} to layout`, at: e.currentTarget.getBoundingClientRect(), rows: () => layouts.filter((l) => l.id !== stored.id).map((l) => ({ id: l.id, name: l.name })), isOn: () => false, fn: (n) => copyPickedTo(Number(n)), multi: false, empty: 'No other layout yet.' })}><span class="iw"><Icon n="copy" size={18} /> <Icon n="down" /></span></button>
      {#if pickedItems.length === 1 && (pickedItems[0].menu?.length ?? 0) > 1}
        <button type="button" class="tile c tool" title="One element per object again" onclick={splitPicked}>Split menu</button>
      {:else if pickedItems.length > 1 && pickedItems.every((i) => i.obj && i.obj.kind === pickedItems[0].obj?.kind)}
        <button type="button" class="tile c tool" title="The picked elements become one element; a tap opens the list" onclick={combinePicked}>Make menu</button>
      {/if}
      <button type="button" class="tile c tool" disabled={!picked.length && !selected.size} title="Remove the picked elements" aria-label="Remove" onclick={removePicked}><Icon n="trash" size={18} /></button>
      <button type="button" class="tile c tool" disabled={!layoutHistory.canUndo(stored.id)} title="Undo the last change to this layout" aria-label="Undo" onclick={() => undoRedo('undo')}><Icon n="undo" size={18} /></button>
      <button type="button" class="tile c tool" disabled={!layoutHistory.canRedo(stored.id)} title="Redo" aria-label="Redo" onclick={() => undoRedo('redo')}><Icon n="redo" size={18} /></button>
      <span style="flex:1"></span>
      <button type="button" class="tile c tool" class:sel={menu === 'layout'} onclick={() => (menu = menu === 'layout' ? null : 'layout')}><span class="iw">Layout <Icon n="down" /></span></button>
      <button type="button" class="tile c tool done" onclick={() => { edit = false; menu = null; drawing = false; msg = ''; }}>Done</button>
    </div>
    {#if menu === 'add'}
      <div class="bar sub">
        <button type="button" class="tile c tool" onclick={() => { addSelection(); menu = null; }}>Selection</button>
        {#each ['group', 'preset', 'sequence', 'cue', 'macro', 'view', 'matricks'] as const as k (k)}
          <button type="button" class="tile c tool pk" style="--pc:{POOL_COL[k]}" onclick={(e) => (dd = { title: `Add ${k}`, at: e.currentTarget.getBoundingClientRect(), rows: () => objList(k), isOn: () => false, fn: (id) => addElement({ obj: { kind: k, id } }), multi: true, empty: `No ${k}s stored yet.`, presets: k === 'preset' })}><span class="iw">{k[0].toUpperCase() + k.slice(1)} <Icon n="down" /></span></button>
        {/each}
        <button type="button" class="tile c tool" title="Box or frame: drag it out on the plan" onclick={() => { menu = null; picked = []; drawing = true; msg = 'Drag out the box on the plan'; }}>Box</button>
        <button type="button" class="tile c tool" onclick={() => addElement({ text: 'Text', show: { border: false }, h: 0.8 })}><span class="iw"><Icon n="text" /> Text</span></button>
        <span class="hint dim">or type Assign Group 3 and tap the plan</span>
      </div>
    {:else if menu === 'arrange'}
      <div class="bar sub">
        <button type="button" class="tile c tool" title="Line" aria-label="Line" onclick={() => arrangeSel('row')}><Icon n="line" size={18} /></button>
        <button type="button" class="tile c tool" title="Grid" aria-label="Grid" onclick={() => arrangeSel('grid')}><Icon n="grid" size={18} /></button>
        <button type="button" class="tile c tool" title="Circle" aria-label="Circle" onclick={() => arrangeSel('circle')}><Icon n="circle" size={18} /></button>
        <button type="button" class="tile c tool" disabled={!has3d} title={has3d ? 'From stage: top view of the patch\'s 3D positions' : 'From stage: no 3D positions in the patch yet'} aria-label="From stage (3D)" onclick={arrangeStage}><Icon n="fromStage" size={18} /></button>
        <span class="hint dim">{picked.length ? `${picked.length} picked, in pick order` : 'the selected fixtures, in selection order'}</span>
      </div>
      <div class="bar sub">
        <span class="hint">Align</span>
        {#each ALIGN_KEYS as [a, l, icon] (a)}
          <button type="button" class="tile c tool" disabled={picked.length < 2} title={l} aria-label={l} onclick={() => align(a)}><Icon n={icon} size={18} /></button>
        {/each}
        <button type="button" class="tile c tool" disabled={!picked.length} title="Each picked element goes to its nearest spot on the snap grid" onclick={gridSel}>Snap to grid</button>
      </div>
    {:else if menu === 'layout'}
      <div class="bar sub">
        {#if renaming !== null}
          <form class="ren" onsubmit={(e) => { e.preventDefault(); rename(); }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input type="text" bind:value={renaming} autofocus aria-label="Layout name" />
            <button type="submit" class="tile c tool sel">OK</button>
          </form>
        {:else}
          <button type="button" class="tile c tool" onclick={() => (renaming = stored.name)}><span class="iw"><Icon n="rename" /> Rename</span></button>
        {/if}
        <button type="button" class="tile c tool" onclick={() => openMaker()}>Grid of elements…</button>
        {#if stored.grids?.length}
          <button type="button" class="tile c tool" disabled={!pickedGrid} title="Pick an element of the grid first" onclick={() => pickedGrid && openMaker(pickedGrid)}>Edit grid{pickedGrid ? ` ${pickedGrid.id}` : ''}</button>
          <button type="button" class="tile c tool" disabled={!pickedGrid} title="Adds objects stored since to rows set to All; element looks stay" onclick={() => pickedGrid && updateGrid(pickedGrid)}>Update grid</button>
        {/if}
        <button type="button" class="tile c tool" title="MA3 Layer: what the elements' values show (hold: list)" onclick={() => screens.setWindowSettings(id, { layer: { off: 'output', output: 'programmer', programmer: 'dmx', dmx: 'off' }[layer] })}
          onpointerdown={(e) => (layerHold = e.currentTarget.getBoundingClientRect())} use:holdAction={() => (layerAt = layerHold)}><span class="sm">VALUES</span>{{ off: 'Off', output: 'Output', programmer: 'Prog', dmx: 'DMX' }[layer]}</button>
        {@render chip('MAtricks', settings.matricks !== false, () => screens.setWindowSettings(id, { matricks: settings.matricks === false }))}
        <button type="button" class="tile c tool" class:sel={!!stored.canvas} title="MA3 Dimension W / H: the stage area Fit can fit to" onclick={toggleCanvas}>{stored.canvas ? `Canvas ${stored.canvas.w} × ${stored.canvas.h}` : 'Set canvas'}</button>
        <span style="flex:1"></span>
        <button type="button" class="tile c tool red" class:sel={confirmDelete} onclick={del}>{confirmDelete ? 'Tap again' : 'Delete layout'}</button>
      </div>
    {/if}
  {/if}
  {#if msg}<div class="msg err">{msg}</div>{/if}
  {#if !stored}
    <div class="empty dim">
      {#if rights.canProgram}<b>No layout yet.</b> <span>Pick one in the Layouts pool, or make one: it starts with the selection (or every fixture).</span>
        <button type="button" class="tile c tool" style="align-self:center" onclick={newLayout}>New layout</button>
      {:else}<b>No layout yet.</b>{/if}
    </div>
  {:else}
    <div class="planwrap" bind:clientWidth={pw} bind:clientHeight={ph}>
    {#if !edit}
      <!-- Live: no bars, the plan gets the whole window. Which layout = the Layouts pool / Layout n. -->
      <div class="float">
        {#if manual && !locked}<button type="button" class="tile c fk" title="Fit the layout to the window" onclick={fitView}>Fit</button>{/if}
        {#if rights.canProgram && !locked}<button type="button" class="tile c fk" title={locked ? 'Lock Position is on: elements can be picked and edited, not moved' : 'MA3 Setup: add, move and edit elements'} onclick={() => { edit = true; confirmDelete = false; menu = null; }}>Setup{#if locked} <Icon n="lock" />{/if}</button>{/if}
      </div>
    {/if}
    <svg bind:this={svg} class="plan" class:editing={edit} viewBox="{box.x} {box.y} {box.w} {box.h}" preserveAspectRatio="xMidYMid meet"
      onpointerdown={(e) => down(e)}
      onpointerdowncapture={touchDown} onpointermove={touchMove} onpointerup={touchUp} onpointercancel={touchUp}
      onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}
      role="application" aria-label="Layout {stored.id} {stored.name}">
      <defs>
        <pattern id="dots-{id}" width={gridGap} height={gridGap} patternUnits="userSpaceOnUse"><circle cx="0" cy="0" r={Math.min(0.04, gridGap * 0.08)} fill="#2e2e2e" /></pattern>
        <pattern id="lines-{id}" width={gridGap} height={gridGap} patternUnits="userSpaceOnUse"><path d="M {gridGap} 0 L 0 0 0 {gridGap}" fill="none" stroke="#1c1c1c" stroke-width="0.03" /></pattern>
      </defs>
      <!-- The grid covers the whole window, not only the fitted box (meet leaves bands left/right or top/bottom). -->
      {#if gridStyle !== 'off'}{@const pad = Math.max(box.w, box.h) * 4}<rect x={box.x - pad} y={box.y - pad} width={box.w + 2 * pad} height={box.h + 2 * pad} fill="url(#{gridStyle}-{id})" />{/if}
      {#if stored.canvas}<rect class="canvas" x="0" y="0" width={stored.canvas.w} height={stored.canvas.h} />{/if}
      {#each items as raw (itemKey(raw))}
        {@const it = face(raw)}
        {@const k = itemKey(it)}
        {@const full = sizeOf(it)}
        <!-- A border of its own takes its room from the tile, so it never covers the ID, name or colour edge. -->
        {@const inset = it.obj && it.shape !== 'round' && ownLine(it) ? Math.min(borderWidth(it), full.w / 4, full.h / 4) : 0}
        {@const sz = { w: full.w - 2 * inset, h: full.h - 2 * inset }}
        {@const pk = edit && pickedSet.has(k)}
        {@const elk = elemLook(it)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g class="el" class:thru={isDrawing(it) && (!edit || hollow(it))} class:lkd={!!elk || it.litAppearance != null} transform="translate({it.x} {it.y}) rotate({it.rot ?? 0})" onpointerdown={(e) => down(e, k)}>
        <!-- The whole box takes taps, not only the drawn shape (circles left the corners dead). -->
        <rect class="hit" x={-full.w / 2} y={-full.h / 2} width={full.w} height={full.h} />
        {#if isFixture(it)}
          {@const v = snapState?.fixtures?.[it.fixture]}
          {@const lk = look(v, dimmer.get(it.fixture) ?? false)}
          {@const sel = showSel && selected.has(it.fixture)}
          {@const off = sel && !active.has(it.fixture)}
          {@const val = flag('value', it) || flag('bar', it) ? fxValue(it.fixture) : null}
          {@const round = it.w === undefined && it.h === undefined}
          {@const s = Math.min(sz.w, sz.h)}
          <g opacity={known.has(it.fixture) ? 1 : 0.35}>
            {#if round}
              <circle r="0.48" fill="#141414" stroke={sel ? (off ? '#8a7530' : '#e3c04d') : lineCol(it)} stroke-width={Math.max(sel ? 0.07 : 0, borderWidth(it, 0.04))} />
              <circle r="0.4" fill={lk.rgb} opacity={0.08 + 0.92 * lk.level} />
            {:else}
              <rect x={-sz.w / 2 + 0.02} y={-sz.h / 2 + 0.02} width={sz.w - 0.04} height={sz.h - 0.04} rx="0.12" fill="#141414" stroke={sel ? (off ? '#8a7530' : '#e3c04d') : lineCol(it)} stroke-width={Math.max(sel ? 0.07 : 0, borderWidth(it, 0.04))} />
              {@const cells = cellsOf(it.fixture)}
              {#if cells.length}
                <!-- Cells (multi-instance) as segments along the element. -->
                {@const cw = (sz.w - 0.2) / cells.length}
                {#each cells as c, n (c)}
                  {@const cl = look(snapState?.fixtures?.[c], true)}
                  <rect x={-sz.w / 2 + 0.1 + n * cw + 0.015} y={-sz.h / 2 + 0.1} width={cw - 0.03} height={sz.h - 0.2} rx="0.03" fill={cl.rgb} opacity={0.08 + 0.92 * cl.level} />
                {/each}
              {:else}
                <rect x={-sz.w / 2 + 0.1} y={-sz.h / 2 + 0.1} width={sz.w - 0.2} height={sz.h - 0.2} rx="0.08" fill={lk.rgb} opacity={0.08 + 0.92 * lk.level} />
              {/if}
            {/if}
            {#if prog.get(it.fixture)?.size}<circle cx={round ? 0.36 : sz.w / 2 - 0.14} cy={round ? -0.36 : -sz.h / 2 + 0.14} r="0.09" fill="#e58b7f" />{/if}
            {#if showSel && sel && mx?.get(String(it.fixture))}
              {@const t = mx.get(String(it.fixture))!}
              {#if t.colour && round}<path d="M -0.4 0.3 A 0.5 0.5 0 0 0 0.4 0.3" fill="none" stroke={t.colour} stroke-width="0.09" />{/if}
              {#if size === 'large' && ppu > 30}<g transform="translate({sz.w / 2 + 0.05} {-sz.h / 2 + 0.05})"><rect x="-0.16" y="-0.14" width="0.32" height="0.28" rx="0.04" fill={t.colour ?? '#8f8f8f'} /><text y="0.08" text-anchor="middle" class="xn">{t.x + 1}</text></g>{/if}
            {/if}
            {#if round}
              {#if flag('id', it) && ppu * s > 14}<text y={val !== null && flag('value', it) && ppu > 34 ? -0.02 : 0.12} text-anchor="middle" class="lbl" fill={sel ? '#e3c04d' : '#e6e6e6'} transform="rotate({-(it.rot ?? 0)})">{it.fixture}</text>{/if}
              {#if val !== null && flag('value', it) && ppu > 34}<text y="0.3" text-anchor="middle" class="val" transform="rotate({-(it.rot ?? 0)})">{valText(val)}</text>{/if}
            {:else}
              <!-- Bars: ID above the left end, value above the right end, so the cells stay visible. -->
              {#if flag('id', it) && ppu > 14}<text x={-sz.w / 2 + 0.02} y={-sz.h / 2 - 0.1} class="lbl" fill={sel ? '#e3c04d' : '#e6e6e6'}>{it.fixture}</text>{/if}
              {#if val !== null && flag('value', it) && ppu > 28}<text x={sz.w / 2 - 0.02} y={-sz.h / 2 - 0.1} text-anchor="end" class="val">{valText(val)}</text>{/if}
            {/if}
            {#if val !== null && flag('bar', it)}
              <rect x={-sz.w / 2 + 0.06} y={sz.h / 2 + 0.03} width={sz.w - 0.12} height="0.09" fill="#202020" />
              <rect x={-sz.w / 2 + 0.06} y={sz.h / 2 + 0.03} width={(sz.w - 0.12) * val} height="0.09" fill={layer === 'programmer' ? '#e58b7f' : '#cfcfcf'} />
            {/if}
            {#if inText(it)}<text y="0.1" text-anchor="middle" class="ctext" style="font-size:{0.28 * (it.textSize ?? 1)}px">{it.text}</text>{/if}
          </g>
        {:else if it.obj && it.shape === 'round'}
          <!-- Busking element: round, filled with the preset's colour (MA3 grid). Bulb = what the group wears now. -->
          {@const o = it.obj}
          {@const r = Math.min(sz.w, sz.h) / 2 - 0.04}
          {#if it.action === 'release'}
            {@const st = buskState(Number(o.id), it.release ?? 'color')}
            {@const on = st?.id === 'release'}
            <circle {r} fill="#161616" stroke={on ? '#e3c04d' : '#3a3a3a'} stroke-width={on ? 0.07 : 0.04} />
            <path d="M {-r * 0.4} {-r * 0.4} L {r * 0.4} {r * 0.4} M {r * 0.4} {-r * 0.4} L {-r * 0.4} {r * 0.4}" stroke={on ? '#e3c04d' : '#9a9a9a'} stroke-width="0.07" stroke-linecap="round" />
          {:else}
            {@const p = o.kind === 'preset' ? presetOf(o.id) : undefined}
            {@const q = o.kind === 'cue' ? cueOf(o.id) : undefined}
            {@const sw = p && show ? presetColor(show, p) : q ? cueColor(q.c?.lines) : undefined}
            <!-- A Load element is lit while its cue is loaded (else while it plays), like the square one. -->
            {@const ld = q && it.action === 'load' ? loadedOf(q.seq) : undefined}
            {@const st = p && o.group !== undefined ? buskState(o.group, p.kind) : q && (ld != null ? ld === q.cue : playOf(q.seq)?.cue_number === q.cue) ? { id: 0, from: 'prog' as const } : null}
            {@const tgt = it.action === 'into' && it.into ? presetOf(it.into) : undefined}
            {@const on = it.action === 'into' ? presetHolds(p, tgt) : (!!p && st?.id === p.id) || (!!q && !!st)}
            <circle {r} fill={sw ?? '#1c1c1c'} stroke={on ? '#f2f2f2' : sw ? '#000' : '#3a3a3a'} stroke-width={on ? 0.08 : 0.04} opacity={p || q?.c ? 1 : 0.35} />
            {@const lk = litLook(it, on, elk)}
            {#if lk}<LookSvg look={lk} x={-r} y={-r} w={2 * r} h={2 * r} round uid="{id}-{k}" />{/if}
            {#if ownLine(it)}<circle {r} fill="none" stroke={on ? '#f2f2f2' : lineCol(it)} stroke-width={Math.max(on ? 0.08 : 0, borderWidth(it))} />{/if}
            {#if q && ppu * r > 10}<text y="0.1" text-anchor="middle" class="lbl" fill={sw ? '#000' : '#e6e6e6'} style="font-size:{0.3 * r / 0.46}px">{q.cue}</text>{/if}
            {#if p && presetPhaser(p)}
              {@const ic = fxIcon(p)}
              <g transform="scale({r / 0.46})" fill="none" stroke="#e6e6e6" stroke-width="0.06" stroke-linecap="round">
                {#if ic === 'wave'}<path d="M -0.26 0.05 Q -0.13 -0.25 0 0.05 T 0.26 0.05" />
                {:else if ic === 'circle'}<circle r="0.17" /><circle cx="0.17" r="0.05" fill="#e6e6e6" />
                {:else if ic === 'rainbow'}<circle cx="-0.12" cy="0.07" r="0.08" fill="#e0453a" stroke="none" /><circle cx="0.12" cy="0.07" r="0.08" fill="#3a6fe0" stroke="none" /><circle cy="-0.13" r="0.08" fill="#3ac25a" stroke="none" />
                {:else}<path d="M 0 -0.22 L 0.06 -0.07 L 0.22 -0.07 L 0.09 0.03 L 0.14 0.19 L 0 0.09 L -0.14 0.19 L -0.09 0.03 L -0.22 -0.07 L -0.06 -0.07 Z" />{/if}
              </g>
            {/if}
            {#if on}
              {@const lit = it.action === 'into' || st?.from === 'prog'}
              <!-- Bulb: lit = in the programmer (or held by the target preset), outlined = from a running cue. -->
              <g transform="translate({r * 0.72} {-r * 0.72})">
                {#if lit}<circle r="0.2" fill="#ffd94a" opacity="0.3" />{/if}
                <circle r="0.13" fill={lit ? '#ffd94a' : '#161616'} stroke={lit ? '#000' : '#ffd94a'} stroke-width="0.035" />
                <rect x="-0.05" y="0.11" width="0.1" height="0.07" rx="0.02" fill="#9a9a9a" />
              </g>
            {/if}
            {#if flag('name', it) && !nameOut(it) && ppu * r > 12}{@render nm(inText(it) || p?.name || '', sz.w + 0.3, nameSize(it, 0.2), 0, r + 0.26, 'oid', undefined, 'middle', true)}{/if}
          {/if}
        {:else if it.obj?.kind === 'cue'}
          <!-- Cue element (MA3 cue on a layout): number, name, its colour; lit = current (or loaded) cue, dashed = next. -->
          {@const q = cueOf(it.obj.id)}
          {@const pb = playOf(q.seq)}
          <!-- A Load element is lit while its cue is loaded (else while it plays): a row of them acts as radio buttons. -->
          {@const ld = it.action === 'load' ? loadedOf(q.seq) : undefined}
          {@const cur = ld != null ? ld === q.cue : pb?.cue_number === q.cue}
          {@const nxt = !cur && pb?.next_cue_number === q.cue}
          {@const col = cueColor(q.c?.lines)}
          {@const cmk = markOf(raw)}
          {@const lk = litLook(it, cur, elk)}
          <g opacity={q.c ? 1 : 0.35}>
            <rect x={-sz.w / 2} y={-sz.h / 2} width={sz.w} height={sz.h} rx="0.08" fill={cur ? '#1d3324' : '#1c1c1c'}
              stroke={cur ? '#7fb383' : nxt ? '#7fb383' : '#3a3a3a'} stroke-width={cur ? 0.08 : 0.04} stroke-dasharray={nxt ? '0.14 0.09' : 'none'} />
            {#if lk}<LookSvg look={lk} x={-sz.w / 2} y={-sz.h / 2} w={sz.w} h={sz.h} rx={0.08} below={0.4} uid="{id}-{k}" />
              <rect x={-sz.w / 2} y={-sz.h / 2} width={sz.w} height={sz.h} rx="0.08" fill="none" stroke={cur ? '#7fb383' : nxt ? '#7fb383' : 'none'} stroke-width={cur ? 0.08 : 0.04} stroke-dasharray={nxt ? '0.14 0.09' : 'none'} />{/if}
            {#if ownLine(it) && !nxt}{@render line(it, full, cur ? '#7fb383' : undefined)}{/if}
            {#if col && flag('edge', it)}<rect x={-sz.w / 2} y={-sz.h / 2} width={sz.w} height="0.16" rx="0.04" fill={col} />{/if}
            {#if ppu * sz.h > 22}
              <text x={-sz.w / 2 + 0.16} y={-sz.h / 2 + 0.5} class="cnum" fill={cur ? '#b9e0bb' : '#e6e6e6'}>{q.cue}</text>
              <text x={sz.w / 2 - 0.12} y={-sz.h / 2 + 0.44} text-anchor="end" class="oid">S{q.seq}{(it.action ?? 'default') !== 'default' && flag('action', it) ? ` · ${ACTION_LABEL[it.action ?? 'default']}` : ''}</text>
              {#if !nameOut(it)}{@const cn = inText(it) || q.c?.name || '(no cue)'}{@const ip = inPos(it)}{@const pl = ip ? placeIn(ip, cn, sz.w, sz.h, nameSize(it, 0.3)) : null}
                {@render nm(cn, sz.w - 0.3, nameSize(it, 0.3), pl ? pl.x : it.shape === 'square' ? 0 : -sz.w / 2 + 0.16, pl ? pl.y : sz.h / 2 - 0.2, 'oname', cur ? '#b9e0bb' : '#cfcfcf', pl ? pl.anchor : it.shape === 'square' ? 'middle' : 'start')}{/if}
            {/if}
            {#if cmk}{@render menuMark(cmk, sz, cur ? '#7fb383' : undefined, false)}{/if}
            {#if cur && pb?.crossfade != null}<rect x={-sz.w / 2 + 0.08} y={sz.h / 2 - 0.1 - markH(cmk)} width={(sz.w - 0.16) * pb.crossfade} height="0.06" fill="#7fb383" />{/if}
          </g>
        {:else if it.obj}
          {@const o = it.obj}
          {@const name = inText(it) || objName(o) || '(missing)'}
          {@const intoG = o.kind === 'group' && it.action === 'into' && it.into ? show?.groups.find((g) => g.id === Number(it.into)) : undefined}
          {@const srcG = intoG ? show?.groups.find((g) => g.id === Number(o.id)) : undefined}
          {@const mxOn = o.kind === 'matricks' && it.action === 'into' && it.into ? mxHolds(Number(o.id), Number(it.into), it.intoMode) : false}
          {@const prInto = o.kind === 'preset' && it.action === 'into' && !!it.into}
          {@const prOn = prInto ? presetHolds(presetOf(String(o.id)), presetOf(it.into!)) : false}
          {@const rel = mxOn || prOn ? 'all' : prInto ? null : intoG ? (srcG && srcG.fixtures.length && srcG.fixtures.every((f) => intoG.fixtures.includes(f)) ? 'all' : null) : showSel ? relevance(o) : null}
          {@const pb = o.kind === 'sequence' ? playOf(Number(o.id)) : undefined}
          {@const showText = ppu * sz.h > 22}
          <!-- Function label: top right beside the ID when both fit, else under the ID. -->
          {@const actText = intoG ? `→ G ${intoG.id}` : prInto ? `→ P ${it.into}` : o.kind === 'matricks' && it.action === 'into' && it.into ? `→ MX ${it.into}` : ACTION_LABEL[it.action ?? 'default'] ?? ''}
          {@const aw = 0.22 + (flag('id', it) ? (SHORT[o.kind].length + String(o.id).length + 1) * 0.12 + 0.12 : 0) + actText.length * 0.11 + 0.1 <= sz.w}
          {@const mk = markOf(raw)}
          <!-- Small tiles: the ID and function label shrink to fit, and step aside where the name needs their line. -->
          {@const nf = o.kind !== 'sequence' && flag('name', it) && !nameOut(it) && !inPos(it) ? fitName(name, sz.w - 0.3, nameSize(it, 0.3)) : null}
          {@const nTop = nf ? sz.h - 0.2 - (nf.lines.length - 1) * nf.size * 1.1 - nf.size * 0.75 : Infinity}
          <rect x={-sz.w / 2} y={-sz.h / 2} width={sz.w} height={sz.h} rx="0.06" class="pool"
            fill={rel === 'all' ? '#3b3317' : '#1c1c1c'} stroke={!rel && !pb && flag('border', it) ? '#3a3a3a' : 'none'} stroke-width="0.03" />
          {@const lk = litLook(it, rel === 'all' || !!pb, elk)}
          {#if lk}<LookSvg look={lk} x={-sz.w / 2} y={-sz.h / 2} w={sz.w} h={sz.h} rx={0.06} below={showText && flag('name', it) ? 0.42 : 0} uid="{id}-{k}" />{/if}
          {#if flag('edge', it)}{@const ei = !ownLine(it) && (rel || pb) ? 0.07 : 0}<rect x={-sz.w / 2 + ei} y={-sz.h / 2 + ei} width="0.12" height={sz.h - 2 * ei} fill={POOL_COL[o.kind]} />{/if}
          <!-- Active outline last, inside the tile, so the colour edge and a look never cover it. -->
          {#if ownLine(it)}{@render line(it, full, rel === 'all' ? '#e3c04d' : rel === 'some' ? '#8a7530' : pb ? '#7fb383' : undefined, rel === 'some')}
          {:else if rel || pb}<rect x={-sz.w / 2 + 0.035} y={-sz.h / 2 + 0.035} width={sz.w - 0.07} height={sz.h - 0.07} rx="0.05" fill="none"
            stroke={rel === 'all' ? '#e3c04d' : rel === 'some' ? '#8a7530' : '#7fb383'} stroke-dasharray={rel === 'some' ? '0.12 0.08' : 'none'} stroke-width="0.07" />{/if}
          {#if mk}{@render menuMark(mk, sz, rel === 'all' ? '#e3c04d' : rel === 'some' ? '#8a7530' : pb ? '#7fb383' : undefined, !!lk)}{/if}
          {#if showText}
            {@const idText = `${SHORT[o.kind]} ${o.id}`}
            {#if flag('id', it) && nTop >= 0.26}<text x={-sz.w / 2 + 0.22} y={-sz.h / 2 + 0.26} class="oid" style="font-size:{shrink(idText, 0.6, sz.w - 0.32)}px">{idText}</text>{/if}
            {#if o.kind === 'sequence'}
              {@const ip = inPos(it)}{@const pl = ip && !nameOut(it) ? placeIn(ip, name, sz.w, sz.h, nameSize(it, 0.3)) : null}
              {#if !nameOut(it)}<text x={pl ? pl.x : -sz.w / 2 + 0.22} y={pl ? pl.y : -sz.h / 2 + 0.56} text-anchor={pl ? pl.anchor : 'start'} class="oname" fill={pb ? '#7fb383' : '#e6e6e6'} style="font-size:{nameSize(it, 0.3)}px">{fit(name, sz.w - 0.3, nameSize(it, 0.3))}</text>{/if}
              {#if sz.h >= 1.2}<text x={pl && ip !== 'below' ? pl.x : -sz.w / 2 + 0.22} y={pl && ip !== 'below' ? pl.y + 0.3 : -sz.h / 2 + 0.56 + (pl ? 0 : 0.34)} text-anchor={pl && ip !== 'below' ? pl.anchor : 'start'} class="ocue" fill={pb ? '#7fb383' : '#8f8f8f'}>{pb ? fit(`${cueNum(pb.cue_number)} ${pb.cue_name}`, sz.w - 0.3, 0.24) : 'Off'}</text>
                {#if pb?.next_cue_number != null && sz.h >= 1.4 && !pl}<text x={-sz.w / 2 + 0.22} y={-sz.h / 2 + 1.16} class="onext">{fit(`next ${cueNum(pb.next_cue_number)} ${pb.next_cue_name ?? ''}`, sz.w - 0.3, 0.2)}</text>{/if}{/if}
              {#if flag('bar', it)}<rect x={-sz.w / 2 + 0.12} y={sz.h / 2 - 0.1 - markH(mk)} width={sz.w - 0.12} height="0.1" fill="#202020" /><rect x={-sz.w / 2 + 0.12} y={sz.h / 2 - 0.1 - markH(mk)} width={(sz.w - 0.12) * (pb ? pb.crossfade ?? 1 : 0)} height="0.1" fill="#7fb383" />{/if}
              {#if (it.action ?? 'default') !== 'default' && flag('action', it) && (aw || nTop >= 0.54)}<text x={aw ? sz.w / 2 - 0.1 : -sz.w / 2 + 0.22} y={aw ? -sz.h / 2 + 0.26 : -sz.h / 2 + 0.52} text-anchor={aw ? "end" : "start"} class="oact" style="font-size:{aw ? 0.2 : shrink(actText, 0.55, sz.w - 0.32)}px">{ACTION_LABEL[it.action ?? 'default']}</text>{/if}
            {:else}
              {#if flag('name', it) && !nameOut(it)}{@const ip = inPos(it)}{@const pl = ip ? placeIn(ip, name, sz.w, sz.h, nameSize(it, 0.3)) : null}{@render nm(name, sz.w - 0.3, nameSize(it, 0.3), pl ? pl.x : it.shape === 'square' ? 0 : -sz.w / 2 + 0.22, pl ? pl.y : sz.h / 2 - 0.2, 'oname', rel === 'all' ? '#e3c04d' : '#e6e6e6', pl ? pl.anchor : it.shape === 'square' ? 'middle' : 'start')}{/if}
              {#if o.kind === 'macro'}<text x={sz.w / 2 - 0.12} y={-sz.h / 2 + 0.28} text-anchor="end" class="oid">▶</text>{/if}
              {#if o.kind === 'matricks' && it.action === 'into' && it.into && flag('action', it) && (aw || nTop >= 0.54)}<text x={aw ? sz.w / 2 - 0.1 : -sz.w / 2 + 0.22} y={aw ? -sz.h / 2 + 0.26 : -sz.h / 2 + 0.52} text-anchor={aw ? "end" : "start"} class="oact" style="font-size:{aw ? 0.2 : shrink(actText, 0.55, sz.w - 0.32)}px">{actText}</text>{/if}
              {#if prInto && flag('action', it) && (aw || nTop >= 0.54)}<text x={aw ? sz.w / 2 - 0.1 : -sz.w / 2 + 0.22} y={aw ? -sz.h / 2 + 0.26 : -sz.h / 2 + 0.52} text-anchor={aw ? "end" : "start"} class="oact" style="font-size:{aw ? 0.2 : shrink(actText, 0.55, sz.w - 0.32)}px">{actText}</text>{/if}
              {#if intoG && flag('action', it) && (aw || nTop >= 0.54)}<text x={aw ? sz.w / 2 - 0.1 : -sz.w / 2 + 0.22} y={aw ? -sz.h / 2 + 0.26 : -sz.h / 2 + 0.52} text-anchor={aw ? "end" : "start"} class="oact" style="font-size:{aw ? 0.2 : shrink(actText, 0.55, sz.w - 0.32)}px">→ G {intoG.id}</text>{/if}
            {/if}
          {/if}
        {:else}
          <!-- Drawing (MA3 empty element): box with colour and text. -->
          <rect x={-sz.w / 2} y={-sz.h / 2} width={sz.w} height={sz.h} rx="0.04" fill={it.color || 'none'} />
          {#if elk}<LookSvg look={elk} x={-sz.w / 2} y={-sz.h / 2} w={sz.w} h={sz.h} rx={0.04} below={it.text ? 0.4 : 0} uid="{id}-{k}" />{/if}
          {#if flag('border', it)}{@render line(it, sz)}{/if}
          {#if inText(it) && ppu * Math.min(sz.h, 1) > 12}{@const pl = placeIn(it.textPos ?? 'center', it.text ?? '', sz.w, sz.h, 0.32 * (it.textSize ?? 1))}{@render nm(it.text ?? '', sz.w - 0.3, 0.32 * (it.textSize ?? 1), pl.x, pl.y, 'ctext', undefined, pl.anchor)}{/if}
        {/if}
        {#if outPos(it)}
          {@const op = outPos(it)}
          {@const fs = 0.28 * (it.textSize ?? 1)}
          {@const below0 = it.shape === 'round' && it.obj && flag('name', it) ? 0.32 : 0}
          <text class="ctext" style="font-size:{fs}px"
            x={op === 'left' ? -full.w / 2 - 0.12 : op === 'right' ? full.w / 2 + 0.12 : 0}
            y={op === 'above' ? -full.h / 2 - (pk ? 0.28 : 0.12) : op === 'below' ? full.h / 2 + below0 + 0.08 + fs * 0.8 : fs * 0.35}
            text-anchor={op === 'left' ? 'end' : op === 'right' ? 'start' : 'middle'}>{label(it)}</text>
        {/if}
        {#if pk}<rect class="pick" x={-full.w / 2 - 0.08} y={-full.h / 2 - 0.08} width={full.w + 0.16} height={full.h + 0.16} />
          <text x={-full.w / 2 - 0.16} y="0.07" text-anchor="end" class="pnum">{picked.indexOf(k) + 1}</text>{/if}
        </g>
      {/each}
      {#each guides as g, gi (gi)}{#if g.axis === 'x'}<line class="guide" x1={g.at} x2={g.at} y1={g.a} y2={g.b} />{:else}<line class="guide" y1={g.at} y2={g.at} x1={g.a} x2={g.b} />{/if}{/each}
      {#if handles && !lassoRect}
        {@const u = 1 / (ppu || 50)}
        <!-- Resize handles: drag an edge or corner, the opposite side stays put. -->
        <g transform="translate({handles.it.x} {handles.it.y}) rotate({handles.it.rot ?? 0})">
          {#each handles.at as [hx, hy] (`${hx} ${hy}`)}
            {@const cx = hx * (handles.w / 2 + 0.08)}{@const cy = hy * (handles.h / 2 + 0.08)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <g class="szh" style="cursor:{hx && hy ? (hx === hy ? 'nwse' : 'nesw') : hx ? 'ew' : 'ns'}-resize" onpointerdown={(e) => sizeDown(e, handles!.it, hx, hy)}>
              <rect class="hit" x={cx + (hx * 8 - 15) * u} y={cy + (hy * 8 - 15) * u} width={30 * u} height={30 * u} />
              <rect x={cx - 5 * u} y={cy - 5 * u} width={10 * u} height={10 * u} fill="#f2f2f2" stroke="#000" stroke-width={u} />
            </g>
          {/each}
        </g>
      {/if}
      {#if lassoRect}<rect class="lasso" class:setup={edit} x={lassoRect.x} y={lassoRect.y} width={lassoRect.w} height={lassoRect.h} />{/if}
    </svg>
    {#if edit && !(editor && one1)}
      <!-- Setup keeps the editor sidebar open (Moriz 13 Dec): with nothing picked it says how to pick. -->
      <div class="ed" class:narrow={W < 560}>
        <div class="edh"><b>No element picked</b></div>
        <div class="edb"><div class="sec dim">Tap an element to edit it, or lasso several to edit them together. + Add puts new ones on the plan; Layout <Icon n="down" /> › Grid of elements… builds rows of them.</div></div>
      </div>
    {/if}
    {#if edit && editor && one1}
      <!-- Element editor (MA3 Edit Layout Element, regrouped): Function = what a tap does; Look = shape, size, appearance, frame;
           Text = label; Position = place, size, rotation. Multi-edit: differing values show "–". -->
      <div class="ed" class:narrow={W < 560}>
        <div class="edh">
          <b>{pickedItems.length === 1 ? (isFixture(one1) ? `Fixture ${one1.fixture}` : one1.obj ? `${objWords(one1.obj)} ${objName(one1.obj) ?? ''}` : `Element ${one1.e}`) : `${pickedItems.length} elements`}</b>
          <span style="flex:1"></span>
          {#if pickedItems.length === 1 && one1.e != null && stored}<span class="eaddr" title="Its address for commands, e.g. Assign Appearance 2 At Layout {stored.id}.{one1.e}">Layout {stored.id}.{one1.e}</span>{/if}
          <button type="button" class="tile c pm" aria-label="Close" onclick={() => (picked = [])}><Icon n="close" /></button>
        </div>
        <div class="tabs">
          {#each [['function', 'Function'], ['look', 'Look'], ['text', 'Text'], ['position', 'Position']] as [t, l] (t)}
            <button type="button" class="tile c tool" class:sel={edTab === t} onclick={() => (edTab = t as typeof edTab)}>{l}</button>
          {/each}
        </div>
        <div class="edb">
          {#if edTab === 'function'}
            <!-- Lit tiles like Sequence settings (Moriz 15 Dec): name big, value small below; a tap opens the Dropdown. -->
            {#if fnTiles.length}
              <div class="ftiles">
                {#each fnTiles as t (t.k)}
                  <button type="button" class="st" class:wide={t.wide} class:w3={!t.wide && t.k === 'Tap'} class:w2={!t.wide && t.k !== 'Tap'} class:sel={fnList?.key === t.k} style={t.col ? `--pc:${t.col}` : ''} class:pc={!!t.col}
                    aria-haspopup="listbox" onclick={(e) => (t.tap ? t.tap() : openFn(t.k, e.currentTarget, t.dd))}
                    use:holdAction={() => fnHold && (fnList = { key: t.k, spec: t.dd, at: fnHold })} onpointerdown={(e) => (fnHold = e.currentTarget.getBoundingClientRect())}>
                    <span class="lbl">{t.k}{#if t.sub}<span class="sub">{t.sub}</span>{/if}</span><span class="vv">{t.v}</span><span class="ch"><Icon n={t.dd().fixed ? 'swap' : 'right'} /></span></button>
                {/each}
              </div>
            {:else}<div class="sec dim">Pick elements of one kind to set what a tap does.</div>{/if}
          {:else if edTab === 'look'}
            {#if pickedItems.every((i) => !isFixture(i) && i.obj)}
              <div class="sec">Shape</div>
              <div class="chips">
                {@render chip('Rectangle', pickedItems.every((i) => !i.shape), () => change((i) => ({ ...i, shape: undefined, w: undefined, h: undefined })))}
                {@render chip('Square', pickedItems.every((i) => i.shape === 'square'), () => change((i) => ({ ...i, shape: 'square', w: undefined, h: undefined })))}
                {@render chip('Round', pickedItems.every((i) => i.shape === 'round'), () => change((i) => ({ ...i, shape: 'round', w: undefined, h: undefined })))}
              </div>
            {/if}
            {#if pickedItems.every((i) => !isFixture(i))}
              <!-- Tile size: S / M / L of the element's default size; picking one drops an own width / height. -->
              <div class="sec">Size</div>
              <div class="chips">
                {#each [['s', 'S'], ['m', 'M'], ['l', 'L']] as [t, l] (t)}
                  {@render chip(l, pickedItems.every((i) => (i.tile ?? 'm') === t && i.w === undefined && i.h === undefined), () => change((i) => ({ ...i, tile: t === 'm' ? undefined : t as 's', w: undefined, h: undefined })))}
                {/each}
                <!-- A dragged size is the 4th choice; S / M / L drops it again (Moriz 29 Dec). -->
                {#if pickedItems.some((i) => i.w !== undefined || i.h !== undefined)}
                  {@const cs = allSame((i) => `${r2(sizeOf(i).w)} × ${r2(sizeOf(i).h)}`)}
                  {@render chip(cs ? `Custom ${cs}` : 'Custom', pickedItems.every((i) => i.w !== undefined || i.h !== undefined), () => {}, 'Its own size: drag the handles')}
                {/if}
              </div>
            {/if}
            {#if pickedItems.every((i) => !isFixture(i))}
              <!-- MA3 element Appearance: None = the pool object's own appearance. -->
              <div class="sec">Appearance</div>
              <div class="lkp"><AppearanceField value={allSame((i) => i.appearance ?? null) ?? undefined} noneLabel={pickedItems.some((i) => i.obj) ? 'Object’s' : 'None'} onPick={(n) => change((i) => { const { appearance: _, ...r } = i; return n == null ? r : { ...r, appearance: n }; })} /></div>
              {#if pickedItems.every((i) => i.obj && i.action !== 'release' && i.obj.kind !== 'macro' && i.obj.kind !== 'view')}
                <div class="sec">Appearance when lit</div>
                <div class="lkp"><AppearanceField title="Appearance when lit" value={allSame((i) => i.litAppearance ?? null) ?? undefined} noneLabel="Same" onPick={(n) => change((i) => { const { litAppearance: _, ...r } = i; return n == null ? r : { ...r, litAppearance: n }; })} /></div>
              {/if}
            {/if}
            {#if pickedItems.every((i) => !isFixture(i) && !i.obj)}
              <!-- Drawings only: their fill (pool objects take their look from the appearance). -->
            <div class="sec">Fill</div>
            <div class="chips">
              {#each SWATCHES as c (c)}
                <button type="button" class="sw" class:on={allSame((i) => i.color ?? '') === c} style="background:{c || '#0b0b0b'}" aria-label={c || 'None'} onclick={() => change((i) => ({ ...i, color: c || undefined }))}>{c ? '' : '∅'}</button>
              {/each}
            </div>
            {/if}
            <div class="sec">Border</div>
            <div class="chips">
              {@render chip('None', pickedItems.every((i) => !flag('border', i)), () => change((i) => ({ ...i, show: { ...i.show, border: false } })))}
              {#each LINES as [l, v] (l)}
                {@render chip(l, pickedItems.every((i) => flag('border', i) && borderWidth(i) === v), () => change((i) => ({ ...i, borderW: v, show: { ...i.show, border: true } })))}
              {/each}
            </div>
            <div class="chips">
              {#each LINE_COLS as c (c)}
                <button type="button" class="sw line" class:on={pickedItems.every((i) => flag('border', i)) && allSame((i) => i.border ?? '') === c} style="border-color:{c || '#3a3a3a'}" aria-label={c ? `Border ${c}` : 'Border default'} title={c ? '' : 'Default'} onclick={() => change((i) => ({ ...i, border: c || undefined, show: { ...i.show, border: true } }))}></button>
              {/each}
            </div>
            <div class="sec">Show</div>
            <div class="chips">
              {#each [['edge', 'Colour edge'], ['action', 'Function'], ['id', 'ID'], ['value', 'Value'], ['bar', 'Bar']] as [f, l] (f)}
                {#if (f !== 'edge' && f !== 'action') || pickedItems.every((i) => i.obj && i.shape !== 'round')}
                  {@const on = pickedItems.every((i) => flag(f as 'name', i))}
                  {@render chip(l, on, () => change((i) => ({ ...i, show: { ...i.show, [f]: !on } })))}
                {/if}
              {/each}
            </div>
          {:else if edTab === 'position'}
            {@render stepper2('Pos X', allSame((i) => i.x), (d) => change((i) => ({ ...i, x: r2(i.x + d * 2) })), snapStep / 2)}
            {@render stepper2('Pos Y', allSame((i) => i.y), (d) => change((i) => ({ ...i, y: r2(i.y + d * 2) })), snapStep / 2)}
            {@render stepper2('Width', allSame((i) => sizeOf(i).w), (d) => change((i) => ({ ...i, w: Math.max(0.25, r2(sizeOf(i).w + d)) })))}
            {@render stepper2('Height', allSame((i) => sizeOf(i).h), (d) => change((i) => (i.shape === 'square' ? { ...i, w: Math.max(0.25, r2(sizeOf(i).w + d)) } : { ...i, h: Math.max(0.25, r2(sizeOf(i).h + d)) })))}
            {@render stepper2('Rotate °', allSame((i) => i.rot ?? 0), (d) => change((i) => ({ ...i, rot: ((i.rot ?? 0) + d + 360) % 360 })), 15)}
          {:else}
            {@const nameOn = pickedItems.every((i) => flag('name', i))}
            <div class="chips">
              {@render chip('Show name', nameOn, () => change((i) => ({ ...i, show: { ...i.show, name: !nameOn } })))}
            </div>
            <div class="sec">Custom text</div>
            <input class="txt" type="text" value={allSame((i) => i.text ?? '') ?? ''} placeholder={pickedItems.length > 1 ? '(differs)' : 'e.g. Truss 1, Downstage'} oninput={(e) => change((i) => ({ ...i, text: (e.currentTarget as HTMLInputElement).value || undefined }))} />
            <div class="sec">Position</div>
            {#if pickedItems.every(tileEl)}
              <!-- Inside / Outside (Moriz 15 Dec): the same chips place the text in the element or beside it. -->
              {@const inside = allSame(inMode)}
              <!-- One tile, tap toggles (Moriz: no switches, no On/Off pairs): name big, value below. -->
              <button type="button" class="vtile" onclick={() => { const out = inside !== false; change((i) => out ? { ...i, textIn: false, textPos: !i.textPos || i.textPos === 'center' ? 'below' : i.textPos } : { ...i, textIn: true }); }}>
                <span class="big">Text</span><span class="sv">{inside === undefined ? 'differs' : inside ? 'Inside' : 'Outside'}</span></button>
              <div class="chips">
                {#each (inside === false ? [['above', 'Above'], ['below', 'Below'], ['left', 'Left'], ['right', 'Right']] : [['center', 'Center'], ['above', 'Top'], ['below', 'Bottom'], ['left', 'Left'], ['right', 'Right']]) as [p, l] (p)}
                  {@const on = allSame((i) => (inMode(i) ? i.textPos ?? (i.obj ? undefined : 'center') : i.textPos ?? 'below')) === p}
                  <!-- Inside, a lit chip tapped again puts the name back in its usual corner. -->
                  {@render chip(l, on, () => change((i) => ({ ...i, textIn: inside ?? inMode(i), textPos: on && i.obj && inMode(i) ? undefined : (p as 'center') })))}
                {/each}
              </div>
              <div class="sec dim">Acts on the custom text, or on the name when there is none (custom text replaces the name). Inside with no chip lit: the name sits in its usual corner.</div>
            {:else}
            <div class="chips">
              {#each ['center', 'above', 'below', 'left', 'right'] as p (p)}
                {@render chip(p[0].toUpperCase() + p.slice(1), (allSame((i) => i.textPos ?? (isFixture(i) ? 'below' : 'center'))) === p, () => change((i) => ({ ...i, textPos: p as 'center' })))}
              {/each}
            </div>
            <div class="sec dim">Position and Size act on the custom text, or on the name when there is none. Center: inside (custom text replaces the name). Above / Below / Left / Right: beside the element.</div>
            {/if}
            <div class="sec">Size</div>
            <div class="chips">
              {#each [[0.75, 'S'], [1, 'M'], [1.5, 'L'], [2, 'XL']] as [v, l] (l)}
                {@render chip(String(l), allSame((i) => i.textSize ?? 1) === v, () => change((i) => ({ ...i, textSize: Number(v) })))}
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
    </div>
  {/if}
</div>

{#if maker && stored}
  <GridMaker layout={stored} start={maker.start} editing={maker.editing} lists={gridLists} poolCol={POOL_COL} swatch={gridSwatch} actions={gridActions} intoChoices={gridInto}
    groups={(show?.groups ?? []).map((g) => ({ id: g.id, name: g.name }))} sequences={(show?.sequences ?? []).map((q) => ({ id: q.id, name: q.name }))}
    onmake={makeGrid} onclose={() => (maker = null)} />
{/if}
{#if dd}
  {@const d = dd}
  {@const all = d.rows().map((r) => ({ words: String(r.id), no: String(r.id), name: r.name, on: d.isOn(r.id) }))}
  <Dropdown at={d.at} title={d.title} bind:filter={ddFilter} tabs={d.presets ? PRESET_TABS : []} bind:tab={ddTab}
    choices={ddFilter.trim() ? all.filter((c) => c.no.startsWith(ddFilter.trim()) || c.name.toLowerCase().includes(ddFilter.trim().toLowerCase())) : d.presets ? all.filter((c) => presetTabOf(c) === ddTab) : all}
    onpick={(w) => { const r = d.rows().find((x) => String(x.id) === w); if (r) d.fn(r.id); if (!d.multi) dd = null; }}
    onclose={() => (dd = null)} />
{/if}

{#if fnList}
  {@const f = fnList}
  <PickDropdown at={f.at} spec={f.spec} onclose={() => (fnList = null)} />
{/if}

{#if menuAt}
  <PickDropdown at={menuAt.at} onclose={() => (menuAt = null)} spec={menuSpec} />
{/if}

{#if layerAt}
  <PickDropdown at={layerAt} onclose={() => (layerAt = null)} spec={() => ({ title: 'Values show', numbers: false,
    choices: LAYER_NAMES.map(([v, n]) => ({ words: v, no: '', name: n, on: layer === v })), onpick: (w) => w && screens.setWindowSettings(id, { layer: w }) })} />
{/if}

<style>
  .eaddr { font-family: var(--mono, monospace); font-size: 12px; color: var(--dim); margin-right: 8px; white-space: nowrap; }
  .lv { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .bar { flex: none; display: flex; gap: 2px; padding: 3px; border-bottom: 1px solid var(--line); overflow-x: auto; align-items: center; }
  .bar.sub { background: #101010; }
  .tool { flex: none; height: 38px; width: auto; min-width: 64px; padding: 0 12px; white-space: nowrap; display: flex; flex-direction: column; justify-content: center; line-height: 1.1; }
  .tool .sm { font-size: 9px; color: var(--dim); letter-spacing: .04em; }
  .pk, .obj { border-left: 4px solid var(--pc) !important; }
  .small .tool { padding: 0 8px; }
  .tool.red { color: #f0a49a; }
  .hint { font-size: 11px; padding: 0 8px; white-space: nowrap; }
  .ren { display: flex; gap: 2px; }
  .ren input { height: 36px; width: 160px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; user-select: text; }
  .msg { padding: 4px 8px; font-size: 11px; }
  .float { position: absolute; top: 6px; right: 6px; display: flex; gap: 4px; z-index: 2; }
  .fk { height: 34px; width: auto; min-width: 60px; padding: 0 12px; opacity: .85; }
  .done { color: var(--sel); }
  .planwrap { flex: 1; min-height: 0; position: relative; display: flex; }
  .plan { flex: 1; min-height: 0; width: 100%; background: #0b0b0b; touch-action: none; user-select: none; }
  .plan.editing { background: #0d0d0b; }
  .canvas { fill: #101010; stroke: #2e2e2e; stroke-width: 0.04; pointer-events: none; }
  .el { cursor: pointer; }
  /* pointer-events: fill, not all: "all" also hits the (unpainted) 1-unit default stroke. */
  .hit { fill: none; stroke: none; pointer-events: fill; cursor: pointer; }
  /* Drawings live, and see-through boxes always: presses go to what is on them (Setup finds the box by its line). */
  .thru, .thru :global(*) { pointer-events: none; }
  .ln { pointer-events: none; }
  .lbl { font-size: 0.34px; font-family: var(--mono); paint-order: stroke; stroke: #000; stroke-width: 0.06px; pointer-events: none; }
  .val { font-size: 0.22px; font-family: var(--mono); fill: #cfcfcf; paint-order: stroke; stroke: #000; stroke-width: 0.05px; pointer-events: none; }
  .xn { font-size: 0.2px; font-family: var(--mono); fill: #0b0b0b; font-weight: 600; pointer-events: none; }
  .oid { font-size: 0.2px; font-family: var(--mono); fill: #8f8f8f; pointer-events: none; }
  .cnum { font-size: 0.4px; font-weight: 700; font-family: var(--mono); pointer-events: none; }
  .oname { font-size: 0.3px; font-weight: 600; pointer-events: none; }
  .ocue { font-size: 0.24px; font-family: var(--mono); pointer-events: none; }
  .onext { font-size: 0.2px; font-family: var(--mono); fill: #6f6f6f; pointer-events: none; }
  .oact { font-size: 0.2px; fill: #c9a227; pointer-events: none; }
  .ctext { fill: #bdbdbd; pointer-events: none; }
  .pick { fill: none; stroke: #f2f2f2; stroke-width: 0.04; stroke-dasharray: 0.12 0.08; pointer-events: none; }
  .pnum { font-size: 0.2px; font-family: var(--mono); fill: #f2f2f2; pointer-events: none; }
  .guide { stroke: #4dc3e3; stroke-width: 0.03; stroke-dasharray: 0.12 0.08; pointer-events: none; }
  .lasso { fill: rgba(227, 192, 77, 0.08); stroke: #e3c04d; stroke-width: 0.04; stroke-dasharray: 0.15 0.1; pointer-events: none; }
  .lasso.setup { fill: rgba(255, 255, 255, 0.05); stroke: #f2f2f2; }
  .empty { margin: auto; padding: 20px; text-align: center; display: flex; flex-direction: column; gap: 6px; }
  .ed { flex: none; width: 300px; background: #151515; border-left: 1px solid #2e2e2e; display: flex; flex-direction: column; }
  .ed.narrow { width: 46%; min-width: 190px; }
  .edh { display: flex; align-items: center; gap: 6px; padding: 4px 4px 4px 10px; font-size: 13px; color: var(--bright); }
  .tabs { display: flex; gap: 2px; padding: 0 3px 3px; border-bottom: 1px solid var(--line); }
  .tabs .tool { flex: 1; min-width: 0; }
  .edb { flex: 1; overflow: auto; padding: 6px 8px; display: flex; flex-direction: column; gap: 4px; }
  .ftiles { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 3px; margin-top: 4px; }
  .ftiles .wide { grid-column: span 5; }
  .ftiles .w3 { grid-column: span 3; }
  .ftiles .w2 { grid-column: span 2; }
  .ftiles .w2, .ftiles .w3 { padding: 7px 8px; }
  .ftiles .w2 .vv, .ftiles .w3 .vv { font-size: 16px; padding-right: 0; }
  .ftiles .w2 .ch, .ftiles .w3 .ch { display: none; }
  .st { position: relative; height: 62px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); text-align: left; padding: 7px 10px;
    display: flex; flex-direction: column; justify-content: space-between; font: inherit; border-radius: 0; min-width: 0; }
  .st.pc { border-left: 4px solid var(--pc); }
  .st .lbl { font-size: 11px; letter-spacing: .04em; text-transform: uppercase; color: var(--dim); display: flex; gap: 6px; white-space: nowrap; overflow: hidden; }
  .st .lbl .sub { text-transform: none; letter-spacing: 0; color: #9a9a9a; font-family: var(--mono, monospace); }
  .st .vv { font-size: 18px; font-weight: 600; color: var(--bright); line-height: 1.2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding-right: 16px; }
  .st .ch { position: absolute; right: 9px; bottom: 7px; color: var(--dim); font-size: 15px; }
  .st.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .sec { font-size: 10px; letter-spacing: .05em; text-transform: uppercase; color: var(--dim); margin-top: 6px; }
  .sec.dim { text-transform: none; letter-spacing: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 2px; }
  .vtile { display: flex; flex-direction: column; align-items: flex-start; justify-content: center; width: 50%; min-width: 120px; height: 56px; padding: 6px 10px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .vtile .big { font-size: 16px; font-weight: 600; color: var(--bright); line-height: 1.2; }
  .vtile .sv { font-size: 13px; color: #bdbdbd; }
  .dd { flex: none; padding: 3px; }
  .ddb { flex: none; display: flex; align-items: center; gap: 6px; width: 100%; max-width: 380px; height: 36px; padding: 0 8px; text-align: left;
    background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--text); font: inherit; cursor: pointer; }
  .ddb.pc { border-left: 4px solid var(--pc); }
  .ddb:hover { border-color: #4a4a4a; }
  .ddb .v { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ddb .car { color: var(--dim); }
  .chips .tool { height: 34px; min-width: 48px; }
  .fld { display: flex; align-items: center; gap: 2px; }
  .fl { width: 72px; font-size: 12px; color: var(--dim); }
  .fv { flex: 1; text-align: center; font-size: 13px; color: var(--bright); }
  .pm { width: 38px; height: 34px; flex: none; }
  .lkp :global(.ap) { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  /* Text over an appearance: a dark rim keeps names readable. */
  .lkd :global(text) { paint-order: stroke; stroke: rgba(0, 0, 0, .85); stroke-width: .035px; stroke-linejoin: round; }
  .sw { width: 34px; height: 34px; border: 1px solid #3a3a3a; border-radius: 3px; color: #777; }
  .sw.line { background: #0b0b0b; border-width: 4px; }
  .sw.on { outline: 2px solid var(--sel); outline-offset: -2px; }
  .txt { height: 36px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; user-select: text; }
</style>
