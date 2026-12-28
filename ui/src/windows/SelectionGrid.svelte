<script lang="ts">
  // MA3 Selection grid: every selected fixture has a cell (x, y). By default
  // the selection is one row in selection order. MAtricks count along the
  // grid's columns (X), rows (Y) or diagonals, so two trusses wrapped into
  // two rows fan the same way. Cells come from the cursor and its area, or from
  // Setup: the tools, From (a layout or the 3D window) and moving by hand.
  import { engine } from '../lib/engine.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { lineOf, readLayouts } from '../lib/layouts';
  import { activeOf, hasLayers, layer, layerText, LAYERS, places, ROW_COLOURS, transformCells, transforms } from '../lib/matricks';
  import { toMatricks, type FixtureId, type Matricks } from '../lib/types';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import { cellAt, cellBounds, cellTiles, fit, gridLines, PH, PW, zoomAt, type View } from '../lib/selGrid';
  import { gridKey as key, idleTools, moveCells, pressTool, type Cell3, type Halved, type ToolId } from '../lib/gridTools';
  import { fillOf, lightsOf } from '../lib/cellFill';
  import AlignBar from '../components/AlignBar.svelte';
  import SelGridTools from '../components/SelGridTools.svelte';
  import SelGrid3d from '../components/SelGrid3d.svelte';
  import Dropdown from '../components/Dropdown.svelte';
  import { dot, eyeOf, toView, type V3 } from '../lib/stage3d/geo';
  import { lastView } from '../lib/stage3d/lastView';
  import type { WindowSettings } from '../lib/layout';
  import Icon from '../components/Icon.svelte';

  let { id = '', settings = {} }: { id?: string; settings?: WindowSettings } = $props();

  const snap = $derived(engine.snap);
  const prog = $derived(snap?.state.programmer);
  const m = $derived<Matricks>(toMatricks(prog?.matricks));
  const sel = $derived(prog?.selection ?? []);
  const engGrid = $derived<Cell3[]>(snap?.selection?.grid?.map(([f, x, y, z]) => [f, x, y, z ?? 0] as Cell3) ?? sel.map((f, k) => [f, k, 0, 0]));
  // A Setup drop shows its result at once, until the engine's grid arrives
  // (else the box flashes back to its old cell for a frame).
  let pending = $state<Cell3[] | null>(null);
  const grid = $derived(pending ?? engGrid);
  $effect(() => { if (pending && key(pending) === key(engGrid)) pending = null; });
  const set = (cells: Cell3[]) => engine.fire({ cmd: 'set_grid', cells: cells.map(([fixture, x, y, z]) => ({ fixture, x, y, z })) });
  const layouts = $derived(readLayouts(engine.show?.ui));

  // From ▾: places from a layout or from where the fixtures hang (3D window).
  const FROM3D = [['above', '3D from above', 'X Y'], ['front', '3D from the front', 'X Y'], ['room', '3D, all three axes', 'X Y Z'], ['view', '3D window as it looks now', 'X Y']] as const;
  let fromAt = $state<DOMRect | null>(null);
  const fromChoices = $derived([
    ...layouts.map((l) => ({ words: `layout ${l.id}`, no: '', name: `Layout ${l.id} ${l.name}`, on: false, note: `${count(l)} of ${sel.length}` })),
    ...FROM3D.map(([id, name, note]) => ({ words: id, no: '', name, on: false, note })),
  ]);
  function place(words: string | null) {
    fromAt = null;
    if (!words) return;
    if (words.startsWith('layout')) return fromLayout(Number(words.slice(7)));
    const at = new Map((engine.show?.fixtures ?? []).flatMap((f) => (f.position ? [[String(f.id), f.position] as const] : [])));
    const here = sel.filter((f) => at.has(String(f)));
    if (!here.length) { ui.echo = { text: 'The selected fixtures have no place in the 3D window yet', error: true }; return; }
    if (words === 'view' && !lastView.cam) { ui.echo = { text: 'Open a 3D window on this screen first', error: true }; return; }
    // Seen along the window's direction without perspective (MA3 "Planar"), so a straight truss stays one row.
    const eye = words === 'view' ? eyeOf(lastView.cam!) : null;
    const line = (v: (p: V3) => number) => { const l = lineOf(here.map((f) => v(at.get(String(f))!)), 0.4); return (f: FixtureId) => l.get(v(at.get(String(f))!))!; };
    const x = line((p) => (eye ? dot(toView(p), eye.right) : p[0])), y = line((p) => (eye ? -dot(toView(p), eye.up) : words === 'front' ? -p[2] : -p[1])), z = line((p) => p[2]);
    set(here.map((f): Cell3 => [f, x(f), y(f), words === 'room' ? z(f) : 0]));
  }
  function fromLayout(n: number) {
    const l = layouts.find((x) => x.id === n);
    if (!l) return;
    const pos = new Map(l.items.map((i) => [String(i.fixture), i]));
    const here = l.items.filter((i) => sel.some((f) => String(f) === String(i.fixture)));
    const lx = lineOf(here.map((i) => i.x)), ly = lineOf(here.map((i) => i.y));
    set(sel.flatMap((f): Cell3[] => { const p = pos.get(String(f)); return p ? [[f, lx.get(p.x)!, ly.get(p.y)!, 0]] : []; }));
  }
  const count = (l: { items: { fixture?: FixtureId }[] }) => l.items.filter((i) => sel.some((f) => String(f) === String(i.fixture))).length;

  // MAtricks place of each fixture (its X unit = its Next step on a tap).
  const ps = $derived(places(m, grid.map(([, x, y, z]) => [x, y, z])));
  const info = $derived.by(() => {
    const act = new Set(activeOf(m, ps, prog?.step ?? null));
    return grid.map(([f, x, y, z], i) => ({ f, x, y, z, step: ps[i][0].unit, on: act.has(i) }));
  });
  // MA3 "MAtricks Transformation" (window setting, on by default): while
  // Block, Group, Wings, Width, Shuffle or Shift change the shape, cells are
  // drawn where MAtricks put them: x = X fan slot, one row per X group /
  // wing (and Y line), fixtures that share a slot share a box. Layers
  // (Fade, Delay, Speed, Phase) show each fixture's value in its box.
  const mxOn = $derived(settings.matricks !== false && sel.length > 0);
  const shaped = $derived(mxOn && transforms(m));
  const mxView = $derived(mxOn && (shaped || hasLayers(m)));
  const setLayers = $derived(LAYERS.filter((l) => m.active && [m.x, m.y, m.z].some((a) => a[l.id])));
  const valOf = (i: number) => (setLayers.length ? setLayers.map((l) => layerText(l.id, layer(m, ps[i], l.id) ?? 0)).join(' ') : undefined);
  const xRows = $derived(m.x.group > 1 || m.x.wings > 1);
  type Box = { key: string; ids: FixtureId[]; x: number; y: number; z?: number; step: number; on: boolean; row: number | null; val?: string };
  const boxes = $derived.by((): Box[] => {
    const at = shaped ? transformCells(m, ps) : info;
    const by = new Map<string, Box>();
    info.forEach((c, i) => {
      const { x, y } = at[i], k = shaped ? `${x},${y}` : `${x},${y},${c.z}`;
      const b = by.get(k);
      if (b) { b.ids.push(c.f); b.on ||= c.on; }
      else if (shaped) by.set(k, { key: k, ids: [c.f], x, y, step: c.step, on: c.on, row: xRows ? ps[i][0].group * Math.max(1, m.x.wings) + ps[i][0].wing : null, val: valOf(i) });
      else by.set(k, { key: String(c.f), ids: [c.f], x, y, z: c.z, step: c.step, on: c.on, row: null, val: mxView ? valOf(i) : undefined });
    });
    return [...by.values()];
  });
  // Each box is filled with the light its fixtures give now (in Blind: what the programmer would give).
  const fill = $derived.by(() => { const s = engine.show, v = engine.seen; return (ids: FixtureId[]) => fillOf(s ? ids.flatMap((f) => lightsOf(s, f, v)) : [[0, 0, 0]]); });
  const minX = $derived(Math.min(0, ...boxes.map((c) => c.x)));
  const minY = $derived(Math.min(0, ...boxes.map((c) => c.y)));
  const w = $derived(Math.max(1, ...boxes.map((c) => c.x - minX + 1)));
  const rows = $derived(Math.max(1, ...boxes.map((c) => c.y - minY + 1)));
  const rowName = $derived(m.x.wings > 1 ? 'W' : 'G');
  const rowLabels = $derived(xRows && rows === Math.max(1, ...ps.map((p) => p[0].group * Math.max(1, m.x.wings) + p[0].wing + 1)));
  // Sizes (boards 22A/22B): L = centre lines, outline, legend;
  // M = no outline and legend; S = boxes and cursor. One bar at every size: Setup swaps its keys for the tools.
  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(W === 0 ? 'large' : W >= 760 && H >= 400 ? 'large' : W >= 470 && H >= 250 ? 'medium' : 'small');
  const small = $derived(size === 'small');
  const toolCols = $derived(W === 0 || W >= 760 ? 17 : W >= 470 ? 9 : 6);

  // ---- grid cursor, Setup, Down / Up
  const cursor = $derived<[number, number]>([prog?.cursor?.[0] ?? sel.length, prog?.cursor?.[1] ?? 0]);
  const layerZ = $derived(prog?.cursor?.[2] ?? 0);
  // The area for the next fixtures, in cells; `pull` while its corner is dragged and until the engine has it.
  let pull = $state<[number, number] | null>(null);
  const engArea = $derived<[number, number]>(prog?.cursor_to ? [prog.cursor_to[0] - cursor[0] + 1, prog.cursor_to[1] - cursor[1] + 1] : [1, 1]);
  const area = $derived(pull ?? engArea);
  const toLayer = (z: number) => engine.fire({ cmd: 'set_grid_cursor', z });
  const mode = $derived(prog?.cursor_mode ?? 'append_x');
  const MODES = [['append_x', 'Append X'], ['new_line', 'New Line'], ['none', 'None']] as const;
  const canUp = $derived((prog?.up?.length ?? 0) > 0);
  let setup = $state(false);
  // ---- tool bar, picked boxes (Setup), layers (Z), cursor area, 3D
  let picked = $state<ReadonlySet<FixtureId>>(new Set());
  $effect(() => { const s = new Set(sel); if ([...picked].some((f) => !s.has(f))) picked = new Set([...picked].filter((f) => s.has(f))); });
  const layersZ = $derived([...new Set([0, layerZ, ...grid.map((c) => c[3])])].sort((a, b) => a - b));
  const three = $derived(settings.view === '3d');
  const setThree = (on: boolean) => { if (id) screens.setWindowSettings(id, { view: on ? '3d' : 'flat' }); };
  const change = (cells: Cell3[]) => { pending = cells; setTimeout(() => { if (pending === cells) pending = null; }, 1000); set(cells); };
  let halves: Halved[] = [];
  const tool = (t: ToolId) => { const r = pressTool(t, grid, picked, halves); halves = r.halves; change(r.cells); };
  const shift = (dx: number, dy: number, dz = 0) => { change(moveCells(grid, picked, dx, dy, dz)); if (dz) toLayer(layerZ + dz); };
  /** MA3 Use MAtricks Positions and Reset MAtricks. */
  function keep() {
    const at = transformCells(m, ps);
    set(grid.map(([f, , , z], i): Cell3 => [f, at[i].x, at[i].y, z]));
    engine.fire({ cmd: 'set_matricks', matricks: toMatricks(undefined) });
  }
  const cellType = $derived.by(() => {
    if (!sel.length || !sel.every((f) => String(f).includes('.'))) return null;
    const f = engine.show?.fixtures.find((x) => x.id === parseInt(String(sel[0])));
    return engine.show?.fixture_types.find((t) => t.id === f?.fixture_type)?.name ?? null;
  });
  const storeCells = () => engine.send({ cmd: 'grid_store' }).then(
    () => (ui.echo = { text: `GridStore: Down puts the cells of every ${cellType} like this`, error: false }),
    (e) => (ui.echo = { text: (e as Error).message, error: true }));
  let curAt = $state<DOMRect | null>(null);
  const curName = $derived(MODES.find((x) => x[0] === mode)?.[1]);
  // Setup moves real cells, so it is off while MAtricks redraw them.
  const setupOn = $derived(setup && !shaped);
  const idle = $derived(setupOn ? idleTools(grid, picked) : new Set<ToolId>());

  // ---- plan: zoom and pan (pinch / wheel, two fingers / right-drag / drag on empty space)
  let plan = $state<HTMLDivElement | null>(null);
  let PWd = $state(0), PHd = $state(0);
  let manual = $state<View | null>(null);
  // After a drop the view stays put (no refit under the finger); the next selection fits again, unless the user zoomed.
  let held = false;
  const hold = () => { if (!manual) { manual = view; held = true; } };
  const selKey = $derived(sel.join());
  $effect(() => { void selKey; if (held) { held = false; manual = null; } });
  // Always from cell 0 / 0, so the grid stays in place from one selection to the next. Nothing selected: a few free cells.
  const contentBounds = $derived(cellBounds([{ x: 0, y: 0 }, ...(sel.length ? [] : [{ x: 3, y: 1 }]), ...boxes.map((b) => ({ x: b.x, y: b.y })), ...(mxView ? [] : [{ x: cursor[0], y: cursor[1] }, { x: cursor[0] + engArea[0] - 1, y: cursor[1] + engArea[1] - 1 }])]));
  const view = $derived<View>(manual ?? fit(contentBounds, (PWd || 400) - (mxView || small ? 0 : 44), (PHd || 300) - (setupOn && !small ? 46 : 0), 12, mxView && size === 'large' ? 18 : 0));
  const lines = $derived(gridLines(view, PWd, PHd));
  const ROWLAB = 30;

  type Gesture =
    | { kind: 'tap'; id: number; sx: number; sy: number; box: Box | null }
    | { kind: 'pan'; id: number; lx: number; ly: number }
    | { kind: 'box'; id: number; box: Box; sx: number; sy: number; dx: number; dy: number }
    | { kind: 'lasso'; id: number; sx: number; sy: number; x: number; y: number }
    | { kind: 'area'; id: number }
    | { kind: 'pinch' };
  let g = $state<Gesture | null>(null);
  const pts = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; cx: number; cy: number } | null = null;
  const local = (e: PointerEvent) => { const r = plan!.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top }; };

  function down(e: PointerEvent, box: Box | null, handle = false) {
    if (!plan) return;
    e.stopPropagation();
    plan.setPointerCapture?.(e.pointerId);
    const p = local(e);
    pts.set(e.pointerId, p);
    if (pts.size === 2) {
      const [a, b] = [...pts.values()];
      pinch = { d: Math.hypot(a.x - b.x, a.y - b.y), cx: (a.x + b.x) / 2, cy: (a.y + b.y) / 2 };
      g = { kind: 'pinch' };
      return;
    }
    if (e.button === 2) { g = { kind: 'pan', id: e.pointerId, lx: p.x, ly: p.y }; return; }
    if (handle) { pull = area; g = { kind: 'area', id: e.pointerId }; return; }
    if (box && setupOn) { g = { kind: 'box', id: e.pointerId, box, sx: p.x, sy: p.y, dx: 0, dy: 0 }; return; }
    g = { kind: 'tap', id: e.pointerId, sx: p.x, sy: p.y, box };
  }
  function moveP(e: PointerEvent) {
    if (!pts.has(e.pointerId)) return;
    const p = local(e);
    pts.set(e.pointerId, p);
    if (g?.kind === 'pinch' && pinch && pts.size >= 2) {
      const [a, b] = [...pts.values()];
      const d = Math.hypot(a.x - b.x, a.y - b.y), cx = (a.x + b.x) / 2, cy = (a.y + b.y) / 2;
      let v = zoomAt(view, d / (pinch.d || d), cx, cy);
      v = { ...v, x: v.x + cx - pinch.cx, y: v.y + cy - pinch.cy };
      manual = v; held = false; pinch = { d, cx, cy };
      return;
    }
    if (!g || g.kind === 'pinch' || g.id !== e.pointerId) return;
    if (g.kind === 'area') { const c = cellAt(view, p.x, p.y); pull = [Math.max(1, c.x - cursor[0] + 1), Math.max(1, c.y - cursor[1] + 1)]; return; }
    if (g.kind === 'lasso') { g.x = p.x; g.y = p.y; return; }
    if (setupOn && g.kind === 'tap' && !g.box && Math.hypot(p.x - g.sx, p.y - g.sy) > 8) { g = { kind: 'lasso', id: g.id, sx: g.sx, sy: g.sy, x: p.x, y: p.y }; return; }
    if (g.kind === 'tap' && Math.hypot(p.x - g.sx, p.y - g.sy) > 8) g = { kind: 'pan', id: g.id, lx: g.sx, ly: g.sy };
    if (g.kind === 'pan') { held = false; manual = { ...view, x: view.x + p.x - g.lx, y: view.y + p.y - g.ly }; g.lx = p.x; g.ly = p.y; }
    if (g.kind === 'box') { g.dx = p.x - g.sx; g.dy = p.y - g.sy; }
  }
  function upP(e: PointerEvent, cancelled = false) {
    if (!pts.delete(e.pointerId)) return;
    if (pts.size < 2) pinch = null;
    const d = g;
    if (!d || d.kind === 'pinch') { if (!pts.size) g = null; return; }
    if (d.id !== e.pointerId) return;
    g = null;
    if (cancelled) { pull = null; return; }
    if (d.kind === 'box') {
      const moved = Math.hypot(d.dx, d.dy) > 6;
      const f = d.box.ids[0];
      if (!moved) return pick(d.box.ids);
      const dx = Math.round(d.dx / view.z / PW), dy = Math.round(d.dy / view.z / PH);
      hold();
      change(moveCells(grid, picked.has(f) ? picked : new Set(d.box.ids), dx, dy));
      return;
    }
    if (d.kind === 'area') {
      hold();
      const [w, h] = area, [x, y] = cursor;
      engine.send({ cmd: 'set_grid_cursor', x, y, z: layerZ, to: [x + w - 1, y + h - 1, layerZ] }).catch((e) => (ui.echo = { text: (e as Error).message, error: true })).finally(() => (pull = null));
      return;
    }
    if (d.kind === 'lasso') {
      const [x0, x1] = [d.sx, d.x].sort((a, b) => a - b), [y0, y1] = [d.sy, d.y].sort((a, b) => a - b);
      const hit = boxes.filter((b) => (b.z ?? 0) === layerZ && view.x + (b.x * PW + 32) * view.z >= x0 && view.x + (b.x * PW + 32) * view.z <= x1 && view.y + (b.y * PH + 26) * view.z >= y0 && view.y + (b.y * PH + 26) * view.z <= y1);
      picked = new Set([...picked, ...hit.flatMap((b) => b.ids)]);
      return;
    }
    if (d.kind === 'tap') {
      if (d.box) return tapBox(d.box);
      // Tap on an empty cell: the grid cursor goes there.
      if (mxView) return;
      if (setupOn && picked.size) { picked = new Set(); return; }
      const c = cellAt(view, d.sx, d.sy);
      engine.fire({ cmd: 'set_grid_cursor', x: c.x, y: c.y, z: layerZ });
    }
  }
  /** Fixtures that share a cell are picked together. */
  function pick(ids: FixtureId[]) { const n = new Set(picked), off = n.has(ids[0]); for (const f of ids) if (off) n.delete(f); else n.add(f); picked = n; }
  function tapBox(b: Box) {
    // Off / - typed first: the tap completes the command (takes it out).
    // Else: only this fixture's Next step is active (selection and grid stay).
    const f = b.ids[0];
    ui.object(`Fixture ${b.ids.join(' + ')}`, () => {
      const n = info.length ? Math.max(...info.map((c) => c.step)) + 1 : 0;
      if (n > 1) engine.fire({ cmd: 'select_step', step: info.find((c) => c.f === f)?.step ?? 0 });
    });
  }
  function wheel(e: WheelEvent) {
    if (!plan) return;
    e.preventDefault();
    held = false;
    const r = plan.getBoundingClientRect();
    // Trackpad: two-finger scroll pans, pinch (ctrlKey) zooms. Mouse wheel zooms.
    if (!e.ctrlKey && e.deltaMode === 0 && (e.deltaX !== 0 || Math.abs(e.deltaY) < 40)) { manual = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY }; return; }
    manual = zoomAt(view, Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), e.clientX - r.left, e.clientY - r.top);
  }
  const box0 = (b: Box) => g?.kind === 'box' && (g.box.key === b.key || (picked.has(g.box.ids[0]) && picked.has(b.ids[0]))) ? `translate(${g.dx / view.z}px,${g.dy / view.z}px)` : '';
  // Centre lines and outline of the selection (plan pixels).
  const ob = $derived(cellBounds(boxes.map((b) => ({ x: b.x, y: b.y }))));
</script>

<div class="sg" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  <div class="bar">
    {#if setup && shaped}
      <span class="mx">MAtricks are moving the boxes.</span>
      <button type="button" class="tile c t" onclick={keep}>Keep these places</button>
      <button type="button" class="tile c t" onclick={() => id && screens.setWindowSettings(id, { matricks: false })}>Show without MAtricks</button>
      <span class="sp"></span>
    {:else if setup}
      <SelGridTools cols={toolCols} any={sel.length > 0} {idle} onrun={tool} onfrom={(at) => (fromAt = at)} />
    {:else}
      <button type="button" class="tile c t two" onclick={(e) => (curAt = e.currentTarget.getBoundingClientRect())} title="Where the cursor goes after a selection"><small>Cursor</small><span>{curName}&nbsp;<Icon n="down" /></span></button>
      {#if small}
        <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: canUp ? 'select_up' : 'select_down' })} disabled={!sel.length}>{canUp ? 'Up' : 'Down'}</button>
      {:else}
        <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: 'select_down' })} disabled={!sel.length}>Down</button>
        <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: 'select_up' })} disabled={!canUp}>Up</button>
      {/if}
      <span class="sp"></span>
      <button type="button" class="tile c t" class:sel={three} aria-pressed={three} onclick={() => setThree(!three)}>3D</button>
    {/if}
    <button type="button" class="tile c t setup" class:on={setup} aria-pressed={setup} onclick={() => { setup = !setup; picked = new Set(); }} title="Arrange the boxes: tools, or pick and drag them">Setup</button>
  </div>
  {#if three}
    <SelGrid3d cells={grid} cursor={[cursor[0], cursor[1], layerZ]} {picked} off={new Set(info.filter((c) => !c.on).map((c) => c.f))} {area} {fill} ontap={(f) => { const b = boxes.find((x) => x.ids.includes(f)); if (!b) return; if (setupOn) pick(b.ids); else tapBox(b); }} />
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="plan" class:setup={setupOn} bind:this={plan} bind:clientWidth={PWd} bind:clientHeight={PHd}
      onpointerdown={(e) => down(e, null)} onpointermove={moveP} onpointerup={(e) => upP(e)} onpointercancel={(e) => upP(e, true)}
      onlostpointercapture={(e) => upP(e, true)} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}>
      <svg class="lines" width={PWd} height={PHd} aria-hidden="true"><path d={lines} />
        {#if !mxView}{@const x0 = Math.round(view.x - 2 * view.z) + 0.5}{@const y0 = Math.round(view.y - 2 * view.z) + 0.5}
          <!-- The axes cross at cell 0 / 0. -->
          <path class="x" d="M0 {y0}H{PWd}" /><path class="y" d="M{x0} 0V{PHd}" />{/if}
      </svg>
      <div class="world" style="transform:translate({view.x}px,{view.y}px) scale({view.z})">
        {#if mxView && size === 'large'}
          {#each Array(w) as _, i (i)}<span class="ax m" style="left:{(minX + i) * PW}px;top:{(minY) * PH - 18}px;width:{PW - 4}px">X{i + 1}</span>{/each}
          {#if rowLabels}{#each Array(rows) as _, i (i)}<span class="ax m" style="left:{minX * PW - ROWLAB}px;top:{(minY + i) * PH}px;height:{PH - 4}px;width:{ROWLAB - 4}px;color:{ROW_COLOURS[i % ROW_COLOURS.length]}">{rowName}{i + 1}</span>{/each}{/if}
        {/if}
        {#if size !== 'small' && boxes.length > 1}
          {@const cx = ((ob.x0 + ob.x1) / 2) * PW - 2}
          {@const cy = ((ob.y0 + ob.y1) / 2) * PH - 2}
          <div class="cl v" style="left:{cx}px;top:{ob.y0 * PH - 10}px;height:{(ob.y1 - ob.y0) * PH + 16}px"></div>
          <div class="cl h" style="top:{cy}px;left:{ob.x0 * PW - 10}px;width:{(ob.x1 - ob.x0) * PW + 16}px"></div>
          {#if size === 'large'}<div class="outline" style="left:{ob.x0 * PW - 3}px;top:{ob.y0 * PH - 3}px;width:{(ob.x1 - ob.x0) * PW + 3}px;height:{(ob.y1 - ob.y0) * PH + 3}px"></div>{/if}
        {/if}
        {#if !mxView}
          <div class="cursor" style="left:{cursor[0] * PW}px;top:{cursor[1] * PH}px;width:{area[0] * PW + 1}px;height:{area[1] * PH + 1}px" title="Grid cursor: the next selected fixtures go here">
            {#if !setupOn && !small}<!-- svelte-ignore a11y_no_static_element_interactions --><span class="hd" onpointerdown={(e) => down(e, null, true)}></span>{/if}
          </div>
        {/if}
        {#each boxes as c (c.key)}
          {@const rows = cellTiles(c.ids)}
          {@const many = c.ids.length > 1}
          {@const step = c.val === undefined && !small && rows.length < 4}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="cell" class:off={!c.on} class:picked={setupOn && picked.has(c.ids[0])} class:far={!mxView && (c.z ?? 0) !== layerZ} class:multi={c.ids.length > 1} class:dragging={g?.kind === 'box' && g.box.key === c.key}
            onpointerdown={(e) => down(e, c)} title={c.ids.length > 1 ? c.ids.join(' ') : undefined}
            style="left:{c.x * PW}px;top:{c.y * PH}px;transform:{box0(c)}{c.row !== null ? `;border-bottom:3px solid ${ROW_COLOURS[c.row % ROW_COLOURS.length]}` : ''}">
            <!-- The MAtricks value, and the step of a shared cell, have their own strip below the fill. -->
            <div class="fills" class:strip={c.val !== undefined || (many && step)}>
              {#each rows as r, i (i)}<div class="fr">{#each r as t, k (k)}{@const f = fill(t.ids)}<div class="fl {f.text}" style:background={f.background || null}>
                {#each t.text as x, n (n)}<span class="m id" class:pair={c.ids.length === 2}>{x}</span>{/each}{#if step && !many}<span class="m st">{c.step + 1}</span>{/if}
              </div>{/each}</div>{/each}
            </div>
            {#if c.val !== undefined}<span class="m vl">{c.val}</span>{:else if many && step}<span class="m vl sh">{c.step + 1}</span>{/if}
          </div>
        {/each}
      </div>
      {#if g?.kind === 'lasso'}<div class="lasso" style="left:{Math.min(g.sx, g.x)}px;top:{Math.min(g.sy, g.y)}px;width:{Math.abs(g.x - g.sx)}px;height:{Math.abs(g.y - g.sy)}px"></div>{/if}
      {#if manual || (!mxView && (!small || layersZ.length > 1))}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="zs" onpointerdown={(e) => e.stopPropagation()}>
          {#if !mxView && (!small || layersZ.length > 1)}
          <span class="ax3 Z">Z</span>
          {#each layersZ as z (z)}<button type="button" class="tile c z m" class:sel={z === layerZ} onclick={() => toLayer(z)}>{z}</button>{/each}
          <button type="button" class="tile c z" aria-label="New layer" onclick={() => toLayer(Math.max(...layersZ) + 1)}>+</button>
          {/if}
          {#if manual}<button type="button" class="tile c z" title="Show all boxes" onclick={() => (manual = null)}>Fit</button>{/if}
        </div>
      {/if}
      {#if size === 'large' && setupOn && !picked.size && sel.length}
        <div class="legend dim">tap or lasso boxes to pick them, drag to move · tools change the picked boxes, or all</div>
      {:else if size === 'large' && !mxView && !(setupOn && sel.length)}
        <div class="legend dim"><span class="cur-sw"></span>next fixtures go here · tap an empty cell to move it, pull its corner for an area{sel.length ? ' · tap a box = its Next step' : ''}</div>
      {/if}
    </div>
  {/if}
  {#if !small && settings.align !== false}<div class="abr"><AlignBar /></div>{/if}
  {#if setupOn && !small && (picked.size || cellType)}
    <div class="bar pick">
      <span class="pk">{picked.size} picked</span>
      {#each [['X', 1, 0, 0], ['Y', 0, 1, 0], ['Z', 0, 0, 1]] as [n, dx, dy, dz] (n)}
        <span class="ax3 {n}">{n}</span>
        <button type="button" class="tile c b" aria-label="{n} minus 1" disabled={!picked.size} onclick={() => shift(-dx, -dy, -dz)}>−</button>
        <button type="button" class="tile c b" aria-label="{n} plus 1" disabled={!picked.size} onclick={() => shift(+dx, +dy, +dz)}>+</button>
      {/each}
      <span class="sp"></span>
      {#if cellType}<button type="button" class="tile c t" title="MA3 GridStore: Down uses this arrangement for every fixture of this type" onclick={storeCells}>Save for all {cellType}</button>{/if}
      <button type="button" class="tile c t" onclick={() => (picked = picked.size === sel.length ? new Set() : new Set(sel))}>{picked.size === sel.length ? 'None' : 'All'}</button>
    </div>
  {/if}
</div>
{#if fromAt}<Dropdown at={fromAt} title="Places from" choices={fromChoices} numbers={false} focus={false} onpick={place} onclose={() => (fromAt = null)} />{/if}
{#if curAt}<Dropdown at={curAt} title="After a selection the cursor goes" choices={MODES.map(([k, l]) => ({ words: k, no: '', name: l, on: k === mode, note: k === 'append_x' ? 'next free cell in the row' : k === 'new_line' ? 'start of the next row' : 'stays where it is' }))} numbers={false} focus={false} onpick={(w) => { curAt = null; if (w) engine.fire({ cmd: 'set_grid_cursor', mode: w as 'append_x' }); }} onclose={() => (curAt = null)} />{/if}

<style>
  .sp { flex: 1; }
  .two { display: flex; flex-direction: column; align-items: center; justify-content: center; line-height: 1.15; }
  .two small { font-size: 10px; color: var(--dim); }
  /* Lies over the plan, so picking the first box doesn't move the grid. */
  .pick { position: absolute; z-index: 4; left: 0; right: 0; bottom: 0; background: var(--win); border-bottom: 0; border-top: 1px solid var(--line); flex-wrap: nowrap; }
  .pick .b { width: 40px; }
  .mx { padding: 0 8px; font-size: 13px; }
  .pick .pk { padding: 0 8px; font-size: 12px; color: #e8a46a; min-width: 70px; }
  .ax3 { font: 700 12px var(--mono, monospace); padding: 0 4px 0 10px; } .ax3.X { color: #d0686d; } .ax3.Y { color: #6f9be8; } .ax3.Z { color: #6fb98a; }
  .setup .cell.picked { border: 2px solid #f0a050; background: #3a2614; box-shadow: 0 0 0 2px rgba(240, 160, 80, 0.4); }
  .cell:not(.far) { z-index: 1; }
  .cell.far { opacity: 0.3; pointer-events: none; box-shadow: none !important; }
  .hd { position: absolute; right: -9px; bottom: -9px; width: 18px; height: 18px; pointer-events: auto; cursor: nwse-resize; }
  .hd::after { content: ''; position: absolute; inset: 4px; background: #6f9be8; }
  .lasso { position: absolute; border: 1px dashed #f2f2f2; background: rgba(255, 255, 255, 0.05); pointer-events: none; }
  .zs { position: absolute; right: 6px; top: 6px; display: flex; flex-direction: column; align-items: center; gap: 2px; }
  .zs .ax3 { padding: 0 0 2px; }
  .z { width: 40px; height: 40px; }
  .vl { position: absolute; left: 0; right: 0; bottom: 2px; text-align: center; font-size: 11px; color: #e58b7f; white-space: nowrap; overflow: hidden; }
  .sg { position: relative; height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .bar { flex: none; display: flex; gap: 2px; padding: 3px; align-items: flex-start; border-bottom: 1px solid var(--line); }
  .bar .mx, .pick { align-items: center; align-self: center; }
  .b { width: 44px; height: 42px; font-size: 16px; }
  .t { flex: none; width: auto; height: 42px; padding: 0 12px; }
  .t:disabled, .b:disabled { color: #555; }
  .setup.on { border-color: #d8823a; color: #e8a46a; }
  .abr { flex: none; height: 48px; padding: 3px; border-top: 1px solid var(--line); }
  .plan { position: relative; flex: 1; min-height: 0; overflow: hidden; touch-action: none; user-select: none; background: #0e0e0e; }
  .world { position: absolute; left: 0; top: 0; transform-origin: 0 0; }
  .lines { position: absolute; inset: 0; pointer-events: none; } .lines path { stroke: #2e2e2e; stroke-width: 1; shape-rendering: crispEdges; }
  .lines .x { stroke: #6b3a3d; } .lines .y { stroke: #3a5078; }
  /* Neighbours share their border, on the grid line. */
  .cell, .cursor { margin: -2px 0 0 -2px; }
  .cell { position: absolute; width: 69px; height: 57px; box-sizing: border-box; background: #161616; border: 1px solid var(--sel-line); display: flex; flex-direction: column; align-items: center; justify-content: center; overflow: hidden; cursor: pointer; }
  .setup .cell { border-color: #d8823a; box-shadow: 0 0 0 2px rgba(216, 130, 58, 0.22); cursor: grab; }
  .cell.dragging { z-index: 3; opacity: 0.85; cursor: grabbing; }
  .id { position: relative; color: var(--sel); font-size: 12px; pointer-events: none; }
  .st { position: relative; color: var(--dim); font-size: 10px; pointer-events: none; }
  .cell.off { border-color: #4a4128; }
  .cell.off .id { color: #8a7530; }
  .setup .cell .id { color: #e8a46a; }
  .cell.multi .id { font-size: 10px; line-height: 11.5px; white-space: nowrap; } .cell.multi .id.pair { font-size: 12px; line-height: 14px; }
  .fills { position: absolute; inset: 0; display: flex; flex-direction: column; } .fills.strip { bottom: 14px; }
  .vl.sh { color: var(--dim); font-size: 10px; }
  .fr { flex: 1; min-height: 0; display: flex; }
  .fl { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; pointer-events: none; }
  .fl.lit .id, .fl.lit .st { color: #000; }
  .fl.mid .id, .fl.mid .st { color: #fff; text-shadow: 0 0 2px #000, 0 0 2px #000, 0 0 3px #000; }
  .cursor { position: absolute; box-sizing: border-box; border: 2px solid #6f9be8; background: rgba(111, 155, 232, 0.14); pointer-events: none; }
  .cl { position: absolute; pointer-events: none; }
  .cl.v { width: 0; border-left: 1px solid rgba(214, 90, 80, 0.7); }
  .cl.h { height: 0; border-top: 1px solid rgba(214, 90, 80, 0.7); }
  .outline { position: absolute; border: 2px solid #5fae6a; box-sizing: border-box; pointer-events: none; }
  .ax { position: absolute; font-size: 10px; color: var(--dim); display: flex; align-items: center; justify-content: center; height: 16px; pointer-events: none; }
  .legend { position: absolute; left: 8px; bottom: 6px; font-size: 11px; pointer-events: none; }
  .cur-sw { display: inline-block; width: 12px; height: 10px; border: 2px solid #6f9be8; vertical-align: -2px; margin-right: 6px; box-sizing: border-box; }
</style>
