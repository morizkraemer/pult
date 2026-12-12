<script lang="ts">
  // MA3 Layout view (board "9 Layout view"): fixtures on a stage plan, live
  // colour and level. Tap selects (toggle), dragging on empty space lassoes
  // (selection order = drag direction). Edit: drag fixtures to move them,
  // add or remove the selection, arrange it as a row, grid or circle.
  import { untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { startDrag } from '../lib/drag';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  import { fixtureAttributes, programmerAttributes } from '../lib/attributes';
  import type { WindowSettings } from '../lib/layout';
  import type { FixtureId } from '../lib/types';
  import { unitExists } from '../lib/fixtureId';
  import { sizeClass } from '../lib/winSize';
  import { places, ROW_COLOURS, transformCells, transforms } from '../lib/matricks';
  import { toMatricks } from '../lib/types';
  import { arrange, bounds, firstFreeLayout, freeRow, gridAfterLasso, lassoCells, look, place, readLayouts, sameLayouts, containsBox, snap, type Arrangement, type Layout, type LayoutItem } from '../lib/layouts';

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
  const chosen = $derived(typeof settings.layout === 'number' && layouts.some((l) => l.id === settings.layout) ? settings.layout : layouts[0]?.id ?? null);
  const stored = $derived(layouts.find((l) => l.id === chosen) ?? null);
  /** While dragging fixtures: their new spots, written on release. */
  let moving = $state<LayoutItem[] | null>(null);
  const items = $derived(stored ? (moving ? place(stored, moving).items : stored.items) : []);
  let edit = $state(false);
  let renaming = $state<string | null>(null);
  let confirmDelete = $state(false);
  let msg = $state('');
  // Small window (board 15C rule): the edit row keeps Add, Remove, Row and
  // folds the rest into ⋯ instead of squeezing every label.
  let W = $state(0), H = $state(0);
  const small = $derived(W > 0 && sizeClass(W, H) === 'small');
  let more = $state(false);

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
  // The plan keeps its zoom while a fixture is dragged: refitting under the
  // finger made the fixture run away from the pointer and the plan jump.
  // After a drop the plan keeps its view too, and only grows when a fixture
  // lands outside it; it refits on another layout or an explicit Fit / Add / Arrange.
  type Box = { x: number; y: number; w: number; h: number };
  let frozen = $state<Box | null>(null);
  let held = $state<{ layout: number | null; box: Box } | null>(null);
  $effect(() => {
    const b = bounds(items), h = untrack(() => held);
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
  const box = $derived(frozen ?? manual ?? held?.box ?? bounds(items));
  let saveT: ReturnType<typeof setTimeout> | undefined;
  function setView(v: Box) {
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
    if (!stored) return;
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
  function touchDown(e: PointerEvent) {
    if (e.pointerType !== 'touch') return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (touches.size === 2) {
      one?.stop(); one = null; drag = null; moving = null; frozen = null;
      const [a, b] = [...touches.values()];
      pinch = { d: Math.hypot(a.x - b.x, a.y - b.y) || 1, mid: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }, b: { ...box }, u: unitPx() };
      for (const id of touches.keys()) try { svg?.setPointerCapture(id); } catch { /* gone */ }
    }
  }
  function touchMove(e: PointerEvent) {
    if (!touches.has(e.pointerId)) return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (!pinch || touches.size < 2 || !svg) return;
    const [a, b] = [...touches.values()];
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
  }
  // Right (or middle) button drag pans.
  function panDown(e: PointerEvent) {
    if (!svg) return;
    const b0 = { ...box }, u = unitPx(), x0 = e.clientX, y0 = e.clientY;
    startDrag(svg, e, { move: (ev) => setView({ ...b0, x: b0.x - (ev.clientX - x0) * u, y: b0.y - (ev.clientY - y0) * u }) });
  }
  // MA3 Selection Mode: '2d' keeps the lasso's rows and columns in the
  // selection grid, 'linear' makes the lasso one row.
  const selMode = $derived(settings.selection === 'linear' ? 'linear' : '2d');

  function save(ls: Layout[]) {
    local = ls;
    engine.send({ cmd: 'set_ui', key: 'layouts', value: ls.length ? ls : null })
      // The engine has it; if its copy never matches (another screen wrote
      // meanwhile), show the engine's after a moment.
      .then(() => setTimeout(() => { if (local === ls) local = null; }, 3000))
      .catch((e) => { msg = e.message; if (local === ls) local = null; });
  }
  const saveOne = (l: Layout) => save(layouts.some((x) => x.id === l.id) ? layouts.map((x) => (x.id === l.id ? l : x)) : [...layouts, l]);
  const choose = (n: number) => { screens.setWindowSettings(id, { layout: n }); confirmDelete = false; renaming = null; };

  function newLayout() {
    const n = firstFreeLayout(layouts);
    // A new layout starts with the selection, or every fixture, in a grid.
    const ids = pr?.selection.length ? pr.selection : [...(show?.fixtures ?? [])].sort((a, b) => a.id - b.id).map((f) => f.id);
    saveOne({ id: n, name: `Layout ${n}`, items: arrange('grid', ids) });
    choose(n);
    edit = true;
  }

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
  function removeSelection() {
    if (!stored) return;
    saveOne({ ...stored, items: stored.items.filter((i) => !selected.has(i.fixture)) });
    refit();
  }
  function arrangeSel(kind: Arrangement) {
    if (!stored) return;
    const ids = order();
    if (!ids.length) { msg = 'Select fixtures to arrange'; return; }
    // Starts where the first of them sits now, else in the free row.
    const first = stored.items.find((i) => i.fixture === ids[0]) ?? { ...freeRow(stored) };
    saveOne(place(stored, arrange(kind, ids, first.x, first.y)));
    refit();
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
    screens.setWindowSettings(id, { layout: 'first' });
  }

  // ---- pointer: tap, lasso, move
  let svg = $state<SVGSVGElement | null>(null);
  type Drag =
    | { kind: 'lasso'; pointer: number; x0: number; y0: number; x1: number; y1: number }
    | { kind: 'fixture'; pointer: number; fixture: FixtureId; x0: number; y0: number; moved: boolean; start: LayoutItem[] };
  let drag = $state<Drag | null>(null);

  function pt(e: PointerEvent) {
    const m = svg?.getScreenCTM();
    if (!m) return { x: 0, y: 0 };
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return { x: p.x, y: p.y };
  }
  function down(e: PointerEvent, fixture?: FixtureId) {
    if ((e.button === 1 || e.button === 2) && stored) { e.stopPropagation(); e.preventDefault(); panDown(e); return; }
    if (e.button !== 0 || drag || !svg || pinch) return;
    e.stopPropagation();
    const p = pt(e);
    one = startDrag(svg, e, { move, end: (ev, cancelled) => { one = null; if (cancelled) cancel(); else up(); } });
    msg = '';
    if (fixture === undefined) { drag = { kind: 'lasso', pointer: e.pointerId, x0: p.x, y0: p.y, x1: p.x, y1: p.y }; return; }
    // In Edit, dragging a selected fixture moves every selected one with it.
    const group = selected.has(fixture) ? items.filter((i) => selected.has(i.fixture)) : items.filter((i) => i.fixture === fixture);
    drag = { kind: 'fixture', pointer: e.pointerId, fixture, x0: p.x, y0: p.y, moved: false, start: group };
    frozen = { ...box };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const p = pt(e);
    if (drag.kind === 'lasso') { drag.x1 = p.x; drag.y1 = p.y; return; }
    const dx = p.x - drag.x0, dy = p.y - drag.y0;
    if (!drag.moved && Math.hypot(dx, dy) < 0.3) return;
    drag.moved = true;
    // Outside Edit a drag that starts on a fixture lassoes, as on empty space
    // (on a packed plan there may be no empty space to start from).
    if (!(edit && rights.canProgram)) {
      // From the fixture's own spot, so it is inside the lasso.
      const f = drag.fixture, at = items.find((i) => i.fixture === f) ?? { x: drag.x0, y: drag.y0 };
      drag = { kind: 'lasso', pointer: drag.pointer, x0: at.x, y0: at.y, x1: p.x, y1: p.y };
      return;
    }
    // Follows the pointer smoothly; the spot snaps (0.5) on release.
    moving = drag.start.map((i) => ({ ...i, x: i.x + dx, y: i.y + dy }));
  }
  function up() {
    const d = drag;
    drag = null;
    frozen = null;
    if (!d) return;
    if (d.kind === 'lasso') {
      if (Math.hypot(d.x1 - d.x0, d.y1 - d.y0) < 0.3) return;
      const cells = lassoCells(items, d.x0, d.y0, d.x1, d.y1);
      const ids = cells.map((c) => c.fixture);
      if (!ids.length) return;
      // Cells the selection has now (none when the next selection starts fresh).
      const old = pr?.fresh || !pr?.selection.length ? [] : (snapState?.selection?.grid?.map(([f, x, y]): [FixtureId, number, number] => [f, x, y]) ?? pr.selection.map((f, k): [FixtureId, number, number] => [f, k, 0]));
      engine.fire({ cmd: 'select', fixtures: ids, mode: 'add' });
      if (selMode === '2d') {
        const g = gridAfterLasso(old, cells);
        if (g) engine.fire({ cmd: 'set_grid', cells: g.map(([fixture, x, y]) => ({ fixture, x, y })) });
      }
      ui.echo = { text: `Lasso: + Fixture ${ids.join(' + ')}`, error: false };
      return;
    }
    if (!d.moved) {
      // A tap with something typed completes the command, as on MA3.
      ui.object(`Fixture ${d.fixture}`, () => engine.fire({ cmd: 'select', fixtures: [d.fixture], mode: 'toggle' }));
      return;
    }
    if (moving && stored) {
      // The grabbed fixture snaps to the grid; the others keep their offsets
      // to it (a dragged circle stays a circle).
      const g0 = d.start.find((i) => i.fixture === d.fixture), g1 = moving.find((i) => i.fixture === d.fixture);
      const sx = g0 && g1 ? snap(g1.x) - g1.x : 0, sy = g0 && g1 ? snap(g1.y) - g1.y : 0;
      saveOne(place(stored, moving.map((i) => ({ ...i, x: Math.round((i.x + sx) * 100) / 100, y: Math.round((i.y + sy) * 100) / 100 }))));
    }
    moving = null;
  }
  // Cancelled, capture lost or window blurred without a pointerup: drop the gesture.
  function cancel() { drag = null; moving = null; frozen = null; }
  const lassoRect = $derived(drag?.kind === 'lasso' ? { x: Math.min(drag.x0, drag.x1), y: Math.min(drag.y0, drag.y1), w: Math.abs(drag.x1 - drag.x0), h: Math.abs(drag.y1 - drag.y0) } : null);
</script>

<div class="lv" class:small bind:clientWidth={W} bind:clientHeight={H}>
  <div class="bar">
    {#each layouts as l (l.id)}
      <button type="button" class="tile c tab" class:sel={l.id === chosen} onclick={() => ui.object(`Layout ${l.id}`, () => choose(l.id))}><span class="m n">{l.id}</span> {l.name}</button>
    {/each}
    {#if rights.canProgram}<button type="button" class="tile c tab emp" class:narrow={small} onclick={newLayout} aria-label="New layout">{small ? '+' : '+ New'}</button>{/if}
    <span style="flex:1"></span>
    {#if stored}<button type="button" class="tile c tool" class:sel={!manual} aria-pressed={!manual} title={manual ? 'Fit the layout to the window (Auto Fit)' : 'Auto Fit: pinch, wheel or right-drag to zoom and move'} onclick={fitView}>Fit</button>{/if}
    {#if stored && !small}<button type="button" class="tile c tool" class:sel={settings.matricks !== false} aria-pressed={settings.matricks !== false} onclick={() => screens.setWindowSettings(id, { matricks: settings.matricks === false })}>MAtricks</button>{/if}
    {#if stored && rights.canProgram}
      <button type="button" class="tile c tool" class:sel={edit} onclick={() => { edit = !edit; confirmDelete = false; }}>Edit</button>
    {/if}
  </div>
  {#if edit && stored}
    {#snippet rest()}
      <button type="button" class="tile c tool" onclick={() => arrangeSel('grid')}>Grid</button>
      <button type="button" class="tile c tool" onclick={() => arrangeSel('circle')}>Circle</button>
      <span style="flex:1"></span>
      {#if renaming !== null}
        <form class="ren" onsubmit={(e) => { e.preventDefault(); rename(); }}>
          <!-- svelte-ignore a11y_autofocus -->
          <input type="text" bind:value={renaming} autofocus aria-label="Layout name" />
          <button type="submit" class="tile c tool sel">OK</button>
        </form>
      {:else}
        <button type="button" class="tile c tool" onclick={() => (renaming = stored.name)}>Rename</button>
      {/if}
      <button type="button" class="tile c tool red" class:sel={confirmDelete} onclick={del}>{confirmDelete ? 'Tap again' : 'Delete'}</button>
    {/snippet}
    <div class="bar">
      <button type="button" class="tile c tool" onclick={addSelection}>{small ? 'Add' : 'Add selection'}</button>
      <button type="button" class="tile c tool" onclick={removeSelection}>Remove</button>
      <button type="button" class="tile c tool" onclick={() => arrangeSel('row')}>Row</button>
      {#if small}<button type="button" class="tile c tool" class:sel={more} aria-expanded={more} aria-label="More tools" onclick={() => (more = !more)}>⋯</button>{:else}{@render rest()}{/if}
    </div>
    {#if small && more}<div class="bar">{@render rest()}</div>{/if}
  {/if}
  {#if msg}<div class="msg err">{msg}</div>{/if}
  {#if !stored}
    <div class="empty dim">
      {#if rights.canProgram}<b>No layout yet.</b> <span>+ New places the selection (or every fixture) on a plan. Edit then lets you drag them into place.</span>
      {:else}<b>No layout yet.</b>{/if}
    </div>
  {:else}
    <svg bind:this={svg} class="plan" class:editing={edit} viewBox="{box.x} {box.y} {box.w} {box.h}" preserveAspectRatio="xMidYMid meet"
      onpointerdown={(e) => down(e)}
      onpointerdowncapture={touchDown} onpointermove={touchMove} onpointerup={touchUp} onpointercancel={touchUp}
      onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}
      role="application" aria-label="Layout {stored.id} {stored.name}">
      <defs><pattern id="dots-{id}" width="1" height="1" patternUnits="userSpaceOnUse"><circle cx="0" cy="0" r="0.04" fill="#2e2e2e" /></pattern></defs>
      <rect x={box.x} y={box.y} width={box.w} height={box.h} fill="url(#dots-{id})" />
      {#each items as it (String(it.fixture))}
        {@const v = snapState?.fixtures?.[it.fixture]}
        {@const lk = look(v, dimmer.get(it.fixture) ?? false)}
        {@const sel = selected.has(it.fixture)}
        {@const off = sel && !active.has(it.fixture)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g class="fx" transform="translate({it.x} {it.y})" onpointerdown={(e) => down(e, it.fixture)} opacity={known.has(it.fixture) ? 1 : 0.35}>
          <circle r="0.48" fill="#141414" stroke={sel ? (off ? '#8a7530' : '#e3c04d') : '#3a3a3a'} stroke-width={sel ? 0.07 : 0.04} />
          <circle r="0.4" fill={lk.rgb} opacity={0.08 + 0.92 * lk.level} />
          {#if prog.get(it.fixture)?.size}<circle cx="0.36" cy="-0.36" r="0.09" fill="#e58b7f" />{/if}
          {#if sel && mx?.get(String(it.fixture))}
            {@const t = mx.get(String(it.fixture))!}
            {#if t.colour}<path d="M -0.4 0.3 A 0.5 0.5 0 0 0 0.4 0.3" fill="none" stroke={t.colour} stroke-width="0.09" />{/if}
            {#if !small}<g transform="translate(0 0.72)"><rect x="-0.16" y="-0.14" width="0.32" height="0.28" rx="0.04" fill={t.colour ?? '#8f8f8f'} /><text y="0.08" text-anchor="middle" class="xn">{t.x + 1}</text></g>{/if}
          {/if}
          <text y="0.12" text-anchor="middle" class="lbl" fill={sel ? '#e3c04d' : '#e6e6e6'}>{it.fixture}</text>
        </g>
      {/each}
      {#if lassoRect}<rect class="lasso" x={lassoRect.x} y={lassoRect.y} width={lassoRect.w} height={lassoRect.h} />{/if}
    </svg>
  {/if}
</div>

<style>
  .lv { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .bar { flex: none; display: flex; gap: 2px; padding: 3px; border-bottom: 1px solid var(--line); overflow-x: auto; align-items: center; }
  .tab { flex: none; height: 38px; min-width: 88px; width: auto; padding: 0 10px; white-space: nowrap; }
  .tab .n { color: var(--dim); font-size: 10px; margin-right: 4px; }
  .tool { flex: none; height: 38px; width: auto; min-width: 64px; padding: 0 12px; white-space: nowrap; }
  .small .tool { padding: 0 8px; }
  .tab.narrow { min-width: 40px; padding: 0 6px; }
  .small .tab { min-width: 64px; padding: 0 6px; }
  .small .tab.narrow { min-width: 36px; }
  .tool.red { color: #f0a49a; }
  .ren { display: flex; gap: 2px; }
  .ren input { height: 36px; width: 160px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; user-select: text; }
  .msg { padding: 4px 8px; font-size: 11px; }
  .plan { flex: 1; min-height: 0; width: 100%; background: #0b0b0b; touch-action: none; user-select: none; }
  .plan.editing { background: #0d0d0b; }
  .fx { cursor: pointer; }
  .lbl { font-size: 0.34px; font-family: var(--mono); paint-order: stroke; stroke: #000; stroke-width: 0.06px; pointer-events: none; }
  .xn { font-size: 0.2px; font-family: var(--mono); fill: #0b0b0b; font-weight: 600; pointer-events: none; }
  .lasso { fill: rgba(227, 192, 77, 0.08); stroke: #e3c04d; stroke-width: 0.04; stroke-dasharray: 0.15 0.1; pointer-events: none; }
  .empty { margin: auto; padding: 20px; text-align: center; display: flex; flex-direction: column; gap: 6px; }
</style>
