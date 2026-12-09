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
  import { screens } from '../lib/screen.svelte';
  import type { WindowSettings } from '../lib/layout';

  let { id = '', settings = {} }: { id?: string; settings?: WindowSettings } = $props();

  const snap = $derived(engine.snap);
  const prog = $derived(snap?.state.programmer);
  const m = $derived<Matricks>({ ...NO_MATRICKS, ...(prog?.matricks ?? {}) });
  const sel = $derived(prog?.selection ?? []);
  const grid = $derived<[FixtureId, number, number][]>(snap?.selection?.grid ?? sel.map((f, k) => [f, k, 0]));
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

  // Per fixture: Next step and fan weight, as the engine computes them.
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
  const mxView = $derived(mxOn && transforms(m));
  type Box = { key: string; ids: FixtureId[]; x: number; y: number; step: number; on: boolean; w: number; row: number | null };
  const boxes = $derived.by((): Box[] => {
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
  // Small window (board 15C): columns − + stay, the other tools fold into ⋯.
  let W = $state(0);
  const small = $derived(W > 0 && W < 470);
  let tools = $state(false);
</script>

<div class="sg" bind:clientWidth={W}>
  <div class="bar">
    <span class="dim lb">Columns</span>
    <button type="button" class="tile c b" onclick={() => wrap(cols - 1)} aria-label="Fewer columns" disabled={cols <= 1}>−</button>
    <span class="m val">{cols || '–'}</span>
    <button type="button" class="tile c b" onclick={() => wrap(cols + 1)} aria-label="More columns" disabled={cols >= sel.length}>+</button>
    {#if small}<button type="button" class="tile c b" class:sel={tools} aria-expanded={tools} aria-label="More tools" onclick={() => (tools = !tools)}>⋯</button>{/if}
    {#if !small || tools}
    <button type="button" class="tile c t" onclick={transpose} disabled={!sel.length}>Transpose</button>
    <button type="button" class="tile c t" onclick={fromLayout} disabled={!sel.length || !layouts.length}>From layout</button>
    <button type="button" class="tile c t" onclick={() => set([])} disabled={!sel.length}>One row</button>
    {#if id}<button type="button" class="tile c t" class:sel={mxOn} aria-pressed={mxOn} onclick={() => screens.setWindowSettings(id, { matricks: !mxOn })}>MAtricks view</button>{/if}
    {/if}
    {#if !small}<span class="dim">MAtricks along {m.axis === 'y' ? 'rows (Y)' : m.axis === 'xy' ? 'diagonals (X+Y)' : 'columns (X)'}</span>{/if}
  </div>
  {#if msg}<div class="dim msg">{msg}</div>{/if}
  {#if !sel.length}
    <div class="dim empty">Select fixtures to place them in the grid.</div>
  {:else}
    {@const lab = mxView && !small ? 1 : 0}
    <div class="cells" style="grid-template-columns:{lab ? '28px ' : ''}repeat({w},minmax(44px,64px))">
      {#if lab}
        {#each Array(w) as _, i (i)}<span class="ax m" style="grid-column:{i + 2};grid-row:1">X{i + 1}</span>{/each}
        {#if m.groups > 1 || m.wings > 1}{#each Array(rows) as _, i (i)}<span class="ax m" style="grid-column:1;grid-row:{i + 2};color:{ROW_COLOURS[i % ROW_COLOURS.length]}">{rowName}{i + 1}</span>{/each}{/if}
      {/if}
      {#each boxes as c (c.key)}
        <div class="cell" class:off={!c.on} class:multi={c.ids.length > 1}
          style="grid-column:{c.x - minX + 1 + lab};grid-row:{c.y - minY + 1 + lab}{c.row !== null && (m.groups > 1 || m.wings > 1) ? `;border-bottom:3px solid ${ROW_COLOURS[c.row % ROW_COLOURS.length]}` : ''}">
          <div class="fill" style="height:{Math.round(c.w * 100)}%"></div>
          <span class="m id">{c.ids.join(' ')}</span>
          <span class="m st">{c.step + 1}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sg { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .bar { flex: none; display: flex; gap: 2px; padding: 3px; align-items: center; border-bottom: 1px solid var(--line); flex-wrap: wrap; }
  .lb { padding: 0 6px; font-size: 11px; }
  .b { width: 44px; height: 40px; font-size: 16px; }
  .t { width: auto; height: 40px; padding: 0 12px; }
  .val { min-width: 28px; text-align: center; color: var(--bright); }
  .bar > .dim:last-child { font-size: 11px; padding-left: 8px; }
  .msg { font-size: 11px; padding: 3px 8px; }
  .cells { flex: 1; overflow: auto; display: grid; gap: 4px; padding: 8px; align-content: start; }
  .cell { position: relative; height: 52px; background: #161616; border: 1px solid var(--sel); display: flex; flex-direction: column; align-items: center; justify-content: center; overflow: hidden; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: rgba(229, 139, 127, 0.45); }
  .id { position: relative; color: var(--sel); font-size: 12px; }
  .st { position: relative; color: var(--dim); font-size: 10px; }
  .cell.off { border-color: #4a4128; }
  .cell.off .id { color: #8a7530; }
  .empty { padding: 12px; }
  .cell.multi .id { font-size: 10px; text-align: center; line-height: 1.15; padding: 0 2px; }
  .ax { font-size: 10px; color: var(--dim); display: flex; align-items: center; justify-content: center; }
</style>
