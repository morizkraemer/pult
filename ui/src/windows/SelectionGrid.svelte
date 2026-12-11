<script lang="ts">
  // MA3 Selection grid: every selected fixture has a cell (x, y). By default
  // the selection is one row in selection order. MAtricks count along the
  // grid's columns (X), rows (Y) or diagonals, so two trusses wrapped into
  // two rows fan the same way. Cells come from Columns (wrap the selection),
  // Transpose, or From layout (the fixtures' places on a layout).
  import { engine } from '../lib/engine.svelte';
  import { lineOf, readLayouts } from '../lib/layouts';
  import { activeOf, positionsOf, ROW_COLOURS, stepOfUnit, transformCells, transforms, units, weight } from '../lib/matricks';
  import { NO_MATRICKS, type FixtureId, type Matricks } from '../lib/types';
  import { mxp } from '../lib/mxProto.svelte';
  import { AXIS_IDS, LAYERS, fold, inStep, layerValue, mxUsed, place } from '../lib/mx';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import { cellAt, cellBounds, fit, moveCell, PH, PW, zoomAt, type View } from '../lib/selGrid';
  import type { WindowSettings } from '../lib/layout';

  let { id = '', settings = {} }: { id?: string; settings?: WindowSettings } = $props();

  const snap = $derived(engine.snap);
  const prog = $derived(snap?.state.programmer);
  const m = $derived<Matricks>({ ...NO_MATRICKS, ...(prog?.matricks ?? {}) });
  const sel = $derived(prog?.selection ?? []);
  const engGrid = $derived<[FixtureId, number, number][]>(snap?.selection?.grid ?? sel.map((f, k) => [f, k, 0]));
  // A Setup drop shows its result at once, until the engine's grid arrives
  // (else the box flashes back to its old cell for a frame).
  let pending = $state<[FixtureId, number, number][] | null>(null);
  const grid = $derived(pending ?? engGrid);
  const key = (cs: [FixtureId, number, number][]) => cs.map((c) => c.join(',')).sort().join(';');
  $effect(() => { if (pending && key(pending) === key(engGrid)) pending = null; });
  const set = (cells: [FixtureId, number, number][]) => engine.fire({ cmd: 'set_grid', cells: cells.map(([fixture, x, y]) => ({ fixture, x, y })) });
  const layouts = $derived(readLayouts(engine.show?.ui));
  let msg = $state('');

  // Width of the grid as it is now (for the Columns buttons).
  const cols = $derived(grid.length ? Math.max(...grid.map((c) => c[1])) + 1 : 0);
  function wrap(n: number) {
    n = Math.max(1, Math.min(sel.length || 1, n));
    // Wraps in MAtricks-free selection order, so Columns is predictable.
    set(sel.length && n < sel.length ? sel.map((f, k) => [f, k % n, Math.floor(k / n)]) : []);
  }
  function transpose() { set(grid.map(([f, x, y]) => [f, y, x])); }
  function fromLayout() {
    // The first layout that holds most of the selection.
    const best = [...layouts].sort((a, b) => count(b) - count(a))[0];
    if (!best || !count(best)) { msg = 'No layout holds the selected fixtures'; return; }
    msg = `From layout ${best.id} ${best.name}`;
    // Plan positions become grid lines: each distinct x (y) is a column (row).
    const pos = new Map(best.items.map((i) => [String(i.fixture), i]));
    // Positions closer than 0.75 plan units share a line (lineOf).
    const here = best.items.filter((i) => sel.some((f) => String(f) === String(i.fixture)));
    const lx = lineOf(here.map((i) => i.x)), ly = lineOf(here.map((i) => i.y));
    set(sel.flatMap((f): [FixtureId, number, number][] => { const p = pos.get(String(f)); return p ? [[f, lx.get(p.x)!, ly.get(p.y)!]] : []; }));
  }
  const count = (l: { items: { fixture: FixtureId }[] }) => l.items.filter((i) => sel.some((f) => String(f) === String(i.fixture))).length;

  // Unit of each fixture (for its Next step on a tap).
  const info = $derived.by(() => {
    const us = units(m, grid.map(([, x, y]) => [x, y]));
    const act = activeOf(m, us, prog?.step ?? null);
    const pos = positionsOf(m, act.map((i) => us[i]));
    const t = new Map(act.map((i, j) => [i, pos[j]]));
    return grid.map(([f, x, y], i) => ({ f, x, y, step: stepOfUnit(m, us[i]), on: t.has(i), w: t.has(i) ? (m.align === 'off' ? t.get(i)! : weight(m.align, t.get(i)!)) : 0 }));
  });
  // MA3 "MAtricks Transformation" (window setting, on by default): while
  // Blocks, Groups, Wings or Shuffle change the shape, cells are drawn where
  // MAtricks put them: x = fan position, one row per group / wing, fixtures
  // that share a position share a box.
  const mxOn = $derived(settings.matricks !== false);
  const protoOn = $derived(mxOn && mxp.mx.active && mxUsed(mxp.mx));
  const mxView = $derived(mxOn && (transforms(m) || protoOn));
  type Box = { key: string; ids: FixtureId[]; x: number; y: number; step: number; on: boolean; w: number; row: number | null; val?: string; wing?: number };
  // Prototype (MA3 X/Y/Z MAtricks): cells after Width, Shuffle and Shift,
  // dimmed outside the X/Y step, labelled with the first Layer that is set.
  const protoBoxes = $derived.by((): Box[] => {
    const pm = mxp.mx;
    const c3 = grid.map(([, x, y]) => [x, y, 0] as [number, number, number]);
    const f = fold(pm, c3), pl = place(pm, c3);
    const set = LAYERS.filter((l) => AXIS_IDS.some((a) => pm.layers[a][l.id]));
    return grid.map(([fx], i) => {
      const xs = pl[i].x, ys = pl[i].y;
      const fmt = (id: string, v: number) => (id === 'phase' ? `${Math.round(v)}°` : id === 'speed' ? `${Math.round(v)}bpm` : `${+v.toFixed(1)}s`);
      const val = set.length ? set.map((l) => fmt(l.id, layerValue(pm, pl[i], l.id)!)).join(' ') : undefined;
      // Shuffle / Shift move a cell to its new place on each axis.
      const x = pm.axes.x.shuffle || pm.axes.x.shift || pm.axes.x.block > 1 ? xs.unit * Math.max(1, pm.axes.x.block) + (f[i][0] % Math.max(1, pm.axes.x.block)) : f[i][0];
      const y = pm.axes.y.shuffle || pm.axes.y.shift ? ys.unit : f[i][1];
      return { key: String(fx), ids: [fx], x, y, step: xs.unit, on: inStep(pm, pl[i]), w: 0, row: null, val, wing: pm.axes.x.wings > 1 ? xs.wing : pm.axes.x.group > 1 ? xs.group : undefined };
    });
  });
  const boxes = $derived.by((): Box[] => {
    if (protoOn) return protoBoxes;
    if (!mxView) return info.map((c) => ({ key: String(c.f), ids: [c.f], x: c.x, y: c.y, step: c.step, on: c.on, w: c.w, row: null }));
    const us = units(m, grid.map(([, x, y]) => [x, y]));
    const at = transformCells(m, us);
    const by = new Map<string, Box>();
    info.forEach((c, i) => {
      const { x, y } = at[i], k = `${x},${y}`;
      const b = by.get(k);
      if (b) { b.ids.push(c.f); b.on ||= c.on; b.w = Math.max(b.w, c.w); }
      else by.set(k, { key: k, ids: [c.f], x, y, step: c.step, on: c.on, w: c.w, row: y });
    });
    return [...by.values()];
  });
  const minX = $derived(Math.min(0, ...boxes.map((c) => c.x)));
  const minY = $derived(Math.min(0, ...boxes.map((c) => c.y)));
  const w = $derived(Math.max(1, ...boxes.map((c) => c.x - minX + 1)));
  const rows = $derived(Math.max(1, ...boxes.map((c) => c.y - minY + 1)));
  const rowName = $derived(m.wings > 1 ? 'W' : 'G');
  // Sizes (boards 22A/22B): L = all tools, centre lines, outline, legend;
  // M = Columns, Up/Down, Fit, Setup, rest in ⋯; S = boxes and cursor, all in ⋯.
  let W = $state(0), H = $state(0);
  const size = $derived(W === 0 ? 'large' : W >= 760 && H >= 400 ? 'large' : W >= 470 && H >= 250 ? 'medium' : 'small');
  const small = $derived(size === 'small');
  let tools = $state(false);
  let barH = $state(44);
  // Large windows show the extra keys inline only when the row has room (no wrapping).
  const wide = $derived(size === 'large' && W >= 1160);
  function cycleMode() {
    const i = MODES.findIndex((x) => x[0] === mode);
    engine.fire({ cmd: 'set_grid_cursor', mode: MODES[(i + 1) % MODES.length][0] });
  }

  // ---- grid cursor, Setup, Down / Up
  const cursor = $derived<[number, number]>(prog?.cursor ?? [sel.length, 0]);
  const mode = $derived(prog?.cursor_mode ?? 'append_x');
  const MODES = [['append_x', 'Append X'], ['new_line', 'New Line'], ['none', 'None']] as const;
  const canUp = $derived((prog?.up?.length ?? 0) > 0);
  let setup = $state(false);
  // Setup moves real cells, so it is off while MAtricks redraw them.
  const setupOn = $derived(setup && !mxView);

  // ---- plan: zoom and pan (pinch / wheel, two fingers / right-drag / drag on empty space)
  let plan = $state<HTMLDivElement | null>(null);
  let PWd = $state(0), PHd = $state(0);
  let manual = $state<View | null>(null);
  const contentBounds = $derived(cellBounds([...boxes.map((b) => ({ x: b.x, y: b.y })), ...(mxView ? [] : [{ x: cursor[0], y: cursor[1] }])]));
  const view = $derived<View>(manual ?? fit(contentBounds, PWd || 400, PHd || 300, 12, mxView && size === 'large' ? 18 : 0));
  const ROWLAB = 30;

  type Gesture =
    | { kind: 'tap'; id: number; sx: number; sy: number; box: Box | null }
    | { kind: 'pan'; id: number; lx: number; ly: number }
    | { kind: 'box'; id: number; box: Box; sx: number; sy: number; dx: number; dy: number }
    | { kind: 'pinch' };
  let g = $state<Gesture | null>(null);
  const pts = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; cx: number; cy: number } | null = null;
  const local = (e: PointerEvent) => { const r = plan!.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top }; };

  function down(e: PointerEvent, box: Box | null) {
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
    if (box && setupOn && box.ids.length === 1) { g = { kind: 'box', id: e.pointerId, box, sx: p.x, sy: p.y, dx: 0, dy: 0 }; return; }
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
      manual = v; pinch = { d, cx, cy };
      return;
    }
    if (!g || g.kind === 'pinch' || g.id !== e.pointerId) return;
    if (g.kind === 'tap' && Math.hypot(p.x - g.sx, p.y - g.sy) > 8) g = { kind: 'pan', id: g.id, lx: g.sx, ly: g.sy };
    if (g.kind === 'pan') { manual = { ...view, x: view.x + p.x - g.lx, y: view.y + p.y - g.ly }; g.lx = p.x; g.ly = p.y; }
    if (g.kind === 'box') { g.dx = p.x - g.sx; g.dy = p.y - g.sy; }
  }
  function upP(e: PointerEvent, cancelled = false) {
    if (!pts.delete(e.pointerId)) return;
    if (pts.size < 2) pinch = null;
    const d = g;
    if (!d || d.kind === 'pinch') { if (!pts.size) g = null; return; }
    if (d.id !== e.pointerId) return;
    g = null;
    if (cancelled) return;
    if (d.kind === 'box') {
      const moved = Math.hypot(d.dx, d.dy) > 6;
      if (!moved) return tapBox(d.box);
      const to = { x: Math.round(d.box.x + d.dx / view.z / PW), y: Math.round(d.box.y + d.dy / view.z / PH) };
      const cells = moveCell(grid, d.box.ids[0], to);
      pending = cells;
      // Keep the view where it is (no refit jump after the drop); Fit refits.
      manual ??= view;
      setTimeout(() => { if (pending === cells) pending = null; }, 1000);
      set(cells);
      return;
    }
    if (d.kind === 'tap') {
      if (d.box) return tapBox(d.box);
      // Tap on an empty cell: the grid cursor goes there.
      if (mxView) return;
      const c = cellAt(view, d.sx, d.sy);
      engine.fire({ cmd: 'set_grid_cursor', x: c.x, y: c.y });
    }
  }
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
    const r = plan.getBoundingClientRect();
    // Trackpad: two-finger scroll pans, pinch (ctrlKey) zooms. Mouse wheel zooms.
    if (!e.ctrlKey && e.deltaMode === 0 && (e.deltaX !== 0 || Math.abs(e.deltaY) < 40)) { manual = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY }; return; }
    manual = zoomAt(view, Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), e.clientX - r.left, e.clientY - r.top);
  }
  const box0 = (b: Box) => g?.kind === 'box' && g.box.key === b.key ? `translate(${g.dx / view.z}px,${g.dy / view.z}px)` : '';
  // Centre lines and outline of the selection (plan pixels).
  const ob = $derived(cellBounds(boxes.map((b) => ({ x: b.x, y: b.y }))));
</script>

    {#snippet modeKeys()}
      <span class="dim lb">Cursor</span>
      {#each MODES as [k, l] (k)}<button type="button" class="tile c t" class:sel={mode === k} aria-pressed={mode === k} onclick={() => engine.fire({ cmd: 'set_grid_cursor', mode: k })}>{l}</button>{/each}
    {/snippet}
    {#snippet downUp()}
      <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: 'select_down' })} disabled={!sel.length}>Down</button>
      <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: 'select_up' })} disabled={!canUp}>Up</button>
    {/snippet}
    {#snippet upOrDown()}
      <button type="button" class="tile c t" onclick={() => engine.fire({ cmd: canUp ? 'select_up' : 'select_down' })} disabled={!sel.length}>{canUp ? 'Up' : 'Down'}</button>
    {/snippet}
    {#snippet rest()}
      <button type="button" class="tile c t" onclick={transpose} disabled={!sel.length}>Transpose</button>
      <button type="button" class="tile c t" onclick={fromLayout} disabled={!sel.length || !layouts.length}>From layout</button>
      <button type="button" class="tile c t" onclick={() => set([])} disabled={!sel.length}>One row</button>
      {#if id}<button type="button" class="tile c t" class:sel={mxOn} aria-pressed={mxOn} onclick={() => screens.setWindowSettings(id, { matricks: !mxOn })}>MAtricks view</button>{/if}
    {/snippet}

<div class="sg" bind:clientWidth={W} bind:clientHeight={H}>
  <div class="bar" bind:clientHeight={barH}>
    {#if size !== 'small'}
      <span class="dim lb">Columns</span>
      <button type="button" class="tile c b" onclick={() => wrap(cols - 1)} aria-label="Fewer columns" disabled={cols <= 1}>−</button>
      <span class="m val">{cols || '–'}</span>
      <button type="button" class="tile c b" onclick={() => wrap(cols + 1)} aria-label="More columns" disabled={cols >= sel.length}>+</button>
    {/if}
    {#if size === 'large'}
      {@render modeKeys()}
      {@render downUp()}
    {:else if size === 'medium'}
      {@render upOrDown()}
    {/if}
    {#if size !== 'small'}
      <button type="button" class="tile c t" onclick={() => (manual = null)} disabled={!manual}>Fit</button>
      <button type="button" class="tile c t setup" class:on={setupOn} aria-pressed={setupOn} disabled={mxView} onclick={() => (setup = !setup)} title={mxView ? 'Turn MAtricks view off to move cells' : 'Drag cells to move them'}>Setup</button>
    {/if}
    {#if wide}{@render rest()}{/if}
    <button type="button" class="tile c b" class:sel={tools} aria-expanded={tools} aria-label="More tools" onclick={() => (tools = !tools)}>⋯</button>
  </div>
  {#if tools}
    <div class="bar pop" class:s={size === 'small'} style="top:{barH}px">
      {#if size === 'small'}
        <button type="button" class="tile c b" onclick={() => wrap(cols - 1)} aria-label="Fewer columns" disabled={cols <= 1}>−</button>
        <span class="m val">{cols || '–'}</span>
        <button type="button" class="tile c b" onclick={() => wrap(cols + 1)} aria-label="More columns" disabled={cols >= sel.length}>+</button>
        <button type="button" class="tile c t" onclick={() => (manual = null)} disabled={!manual}>Fit</button>
        <button type="button" class="tile c t setup" class:on={setupOn} disabled={mxView} onclick={() => (setup = !setup)}>Setup</button>
        <button type="button" class="tile c t" onclick={cycleMode} title="Grid cursor mode (tap to change)">{MODES.find((x) => x[0] === mode)?.[1]}</button>
        {@render upOrDown()}
      {:else if size === 'medium'}
        {@render modeKeys()}{@render downUp()}
      {/if}
      {#if !wide}{@render rest()}{/if}
      {#if size !== 'small'}<span class="dim lb">MAtricks along {m.axis === 'y' ? 'rows (Y)' : m.axis === 'xy' ? 'diagonals (X+Y)' : 'columns (X)'}</span>{/if}
    </div>
  {/if}
  {#if msg}<div class="dim msg">{msg}</div>{/if}
  {#if !sel.length}
    <div class="dim empty">Select fixtures to place them in the grid. The next one goes to the cursor (Append X, New Line or None).</div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="plan" class:setup={setupOn} bind:this={plan} bind:clientWidth={PWd} bind:clientHeight={PHd}
      onpointerdown={(e) => down(e, null)} onpointermove={moveP} onpointerup={(e) => upP(e)} onpointercancel={(e) => upP(e, true)}
      onlostpointercapture={(e) => upP(e, true)} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}>
      <div class="world" style="transform:translate({view.x}px,{view.y}px) scale({view.z})">
        {#if mxView && size === 'large'}
          {#each Array(w) as _, i (i)}<span class="ax m" style="left:{(minX + i) * PW}px;top:{(minY) * PH - 18}px;width:{PW - 4}px">X{i + 1}</span>{/each}
          {#if m.groups > 1 || m.wings > 1}{#each Array(rows) as _, i (i)}<span class="ax m" style="left:{minX * PW - ROWLAB}px;top:{(minY + i) * PH}px;height:{PH - 4}px;width:{ROWLAB - 4}px;color:{ROW_COLOURS[i % ROW_COLOURS.length]}">{rowName}{i + 1}</span>{/each}{/if}
        {/if}
        {#if size !== 'small' && boxes.length > 1}
          {@const cx = ((ob.x0 + ob.x1) / 2) * PW - 2}
          {@const cy = ((ob.y0 + ob.y1) / 2) * PH - 2}
          <div class="cl v" style="left:{cx}px;top:{ob.y0 * PH - 10}px;height:{(ob.y1 - ob.y0) * PH + 16}px"></div>
          <div class="cl h" style="top:{cy}px;left:{ob.x0 * PW - 10}px;width:{(ob.x1 - ob.x0) * PW + 16}px"></div>
          {#if size === 'large'}<div class="outline" style="left:{ob.x0 * PW - 5}px;top:{ob.y0 * PH - 5}px;width:{(ob.x1 - ob.x0) * PW + 6}px;height:{(ob.y1 - ob.y0) * PH + 6}px"></div>{/if}
        {/if}
        {#if !mxView}
          <div class="cursor" style="left:{cursor[0] * PW}px;top:{cursor[1] * PH}px" title="Grid cursor: the next selected fixture goes here"></div>
        {/if}
        {#each boxes as c (c.key)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="cell" class:off={!c.on} class:multi={c.ids.length > 1} class:dragging={g?.kind === 'box' && g.box.key === c.key}
            onpointerdown={(e) => down(e, c)}
            style="left:{c.x * PW}px;top:{c.y * PH}px;transform:{box0(c)}{c.row !== null && (m.groups > 1 || m.wings > 1) ? `;border-bottom:3px solid ${ROW_COLOURS[c.row % ROW_COLOURS.length]}` : ''}{c.wing !== undefined ? `;border-bottom:3px solid ${ROW_COLOURS[c.wing % ROW_COLOURS.length]}` : ''}">
            <div class="fill" class:neg={c.w < 0} style="height:{Math.round(Math.abs(c.w) * 100)}%"></div>
            <span class="m id">{c.ids.join(' ')}</span>
            {#if c.val !== undefined}<span class="m vl">{c.val}</span>{:else if !small}<span class="m st">{c.step + 1}</span>{/if}
          </div>
        {/each}
      </div>
      {#if size === 'large'}
        <div class="legend dim"><span class="cur-sw"></span>cursor ({MODES.find((x) => x[0] === mode)?.[1]}) · tap empty cell moves it · tap a box = its Next step · Off + tap takes it out{setupOn ? ' · Setup: drag boxes' : ''}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .vl { position: absolute; left: 0; right: 0; bottom: 2px; text-align: center; font-size: 11px; color: #e58b7f; white-space: nowrap; overflow: hidden; }
  .sg { position: relative; height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .pop { position: absolute; z-index: 5; left: 0; right: 0; background: var(--win); box-shadow: 0 6px 16px #0009; }
  .pop.s .t, .pop.s .b { height: 32px; } .pop.s .t { padding: 0 8px; } .pop.s .b { width: 36px; }
  .bar { flex: none; display: flex; gap: 2px; padding: 3px; align-items: center; border-bottom: 1px solid var(--line); flex-wrap: wrap; }
  .lb { padding: 0 6px; font-size: 11px; }
  .b { width: 44px; height: 40px; font-size: 16px; }
  .t { width: auto; height: 40px; padding: 0 12px; }
  .setup.on { border-color: #d8823a; color: #e8a46a; }
  .val { min-width: 28px; text-align: center; color: var(--bright); }
  .msg { font-size: 11px; padding: 3px 8px; }
  .plan { position: relative; flex: 1; min-height: 0; overflow: hidden; touch-action: none; user-select: none; background: #0e0e0e; }
  .world { position: absolute; left: 0; top: 0; transform-origin: 0 0; }
  .cell { position: absolute; width: 64px; height: 52px; box-sizing: border-box; background: #161616; border: 1px solid var(--sel-line); display: flex; flex-direction: column; align-items: center; justify-content: center; overflow: hidden; cursor: pointer; }
  .setup .cell { border-color: #d8823a; box-shadow: 0 0 0 2px rgba(216, 130, 58, 0.22); cursor: grab; }
  .cell.dragging { z-index: 2; opacity: 0.85; cursor: grabbing; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: rgba(229, 139, 127, 0.45); pointer-events: none; }
  /* Align / : this fixture moves the other way. */
  .fill.neg { background: rgba(127, 168, 229, 0.45); }
  .id { position: relative; color: var(--sel); font-size: 12px; pointer-events: none; }
  .st { position: relative; color: var(--dim); font-size: 10px; pointer-events: none; }
  .cell.off { border-color: #4a4128; }
  .cell.off .id { color: #8a7530; }
  .setup .cell .id { color: #e8a46a; }
  .cell.multi .id { font-size: 10px; text-align: center; line-height: 1.15; padding: 0 2px; }
  .cursor { position: absolute; width: 64px; height: 52px; box-sizing: border-box; border: 2px solid #6f9be8; background: rgba(111, 155, 232, 0.14); pointer-events: none; }
  .cl { position: absolute; pointer-events: none; }
  .cl.v { width: 0; border-left: 1px solid rgba(214, 90, 80, 0.7); }
  .cl.h { height: 0; border-top: 1px solid rgba(214, 90, 80, 0.7); }
  .outline { position: absolute; border: 2px solid #5fae6a; box-sizing: border-box; pointer-events: none; }
  .ax { position: absolute; font-size: 10px; color: var(--dim); display: flex; align-items: center; justify-content: center; height: 16px; pointer-events: none; }
  .legend { position: absolute; left: 8px; bottom: 6px; font-size: 11px; pointer-events: none; }
  .cur-sw { display: inline-block; width: 12px; height: 10px; border: 2px solid #6f9be8; vertical-align: -2px; margin-right: 6px; box-sizing: border-box; }
  .empty { padding: 12px; }
</style>
