<script lang="ts">
  // MA3 Layout view (board "9 Layout view"): fixtures on a stage plan, live
  // colour and level. Tap selects (toggle), dragging on empty space lassoes
  // (selection order = drag direction). Edit: drag fixtures to move them,
  // add or remove the selection, arrange it as a row, grid or circle.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  import { fixtureAttributes, programmerAttributes } from '../lib/attributes';
  import type { WindowSettings } from '../lib/layout';
  import type { FixtureId } from '../lib/types';
  import { unitExists } from '../lib/fixtureId';
  import { arrange, bounds, firstFreeLayout, freeRow, lasso, look, place, readLayouts, snap, type Arrangement, type Layout, type LayoutItem } from '../lib/layouts';

  let { id, settings = {} }: { id: string; settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const snapState = $derived(engine.snap);
  const layouts = $derived(readLayouts(show?.ui));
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

  const pr = $derived(snapState?.state.programmer);
  const selected = $derived(new Set(pr?.selection ?? []));
  const active = $derived(new Set(snapState?.selection?.active ?? pr?.selection ?? []));
  const prog = $derived(show && pr ? programmerAttributes(show, pr.lines, pr.values) : new Map());
  // Items can be fixtures or cells (301.3).
  const dimmer = { get: (id: FixtureId) => (show ? fixtureAttributes(show, id).includes('Dimmer') : false) };
  const known = { has: (id: FixtureId) => (show ? unitExists(show, id) : false) };
  const box = $derived(bounds(items));

  function save(ls: Layout[]) {
    engine.send({ cmd: 'set_ui', key: 'layouts', value: ls.length ? ls : null }).catch((e) => (msg = e.message));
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

  const order = () => snapState?.selection?.active?.length ? snapState.selection.active : pr?.selection ?? [];
  function addSelection() {
    if (!stored) return;
    const ids = order().filter((f) => !stored.items.some((i) => i.fixture === f));
    if (!ids.length) { msg = 'Select fixtures that are not in this layout yet'; return; }
    const at = freeRow(stored);
    saveOne(place(stored, arrange('row', ids, at.x, at.y)));
  }
  function removeSelection() {
    if (!stored) return;
    saveOne({ ...stored, items: stored.items.filter((i) => !selected.has(i.fixture)) });
  }
  function arrangeSel(kind: Arrangement) {
    if (!stored) return;
    const ids = order();
    if (!ids.length) { msg = 'Select fixtures to arrange'; return; }
    // Starts where the first of them sits now, else in the free row.
    const first = stored.items.find((i) => i.fixture === ids[0]) ?? { ...freeRow(stored) };
    saveOne(place(stored, arrange(kind, ids, first.x, first.y)));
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
    if (e.button !== 0 || drag || !svg) return;
    e.stopPropagation();
    svg.setPointerCapture(e.pointerId);
    const p = pt(e);
    msg = '';
    if (fixture === undefined) { drag = { kind: 'lasso', pointer: e.pointerId, x0: p.x, y0: p.y, x1: p.x, y1: p.y }; return; }
    // In Edit, dragging a selected fixture moves every selected one with it.
    const group = selected.has(fixture) ? items.filter((i) => selected.has(i.fixture)) : items.filter((i) => i.fixture === fixture);
    drag = { kind: 'fixture', pointer: e.pointerId, fixture, x0: p.x, y0: p.y, moved: false, start: group };
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    const p = pt(e);
    if (drag.kind === 'lasso') { drag.x1 = p.x; drag.y1 = p.y; return; }
    const dx = p.x - drag.x0, dy = p.y - drag.y0;
    if (!drag.moved && Math.hypot(dx, dy) < 0.3) return;
    drag.moved = true;
    if (edit && rights.canProgram) moving = drag.start.map((i) => ({ ...i, x: snap(i.x + dx), y: snap(i.y + dy) }));
  }
  function up(e: PointerEvent) {
    if (drag && e.pointerId !== drag.pointer) return;
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.kind === 'lasso') {
      if (Math.hypot(d.x1 - d.x0, d.y1 - d.y0) < 0.3) return;
      const ids = lasso(items, d.x0, d.y0, d.x1, d.y1);
      if (ids.length) { engine.fire({ cmd: 'select', fixtures: ids, mode: 'add' }); ui.echo = { text: `Lasso: + Fixture ${ids.join(' + ')}`, error: false }; }
      return;
    }
    if (!d.moved) {
      // A tap with something typed completes the command, as on MA3.
      ui.object(`Fixture ${d.fixture}`, () => engine.fire({ cmd: 'select', fixtures: [d.fixture], mode: 'toggle' }));
      return;
    }
    if (moving && stored) { saveOne(place(stored, moving)); }
    moving = null;
  }
  // Capture lost (or cancelled) without a pointerup: drop the gesture.
  function cancel(e: PointerEvent) {
    // lostpointercapture bubbles up from the tapped fixture when capture
    // moves to the svg: only the svg's own loss ends the gesture.
    if (e.type === 'lostpointercapture' && e.target !== svg) return;
    if (drag && e.pointerId === drag.pointer) { drag = null; moving = null; }
  }
  const lassoRect = $derived(drag?.kind === 'lasso' ? { x: Math.min(drag.x0, drag.x1), y: Math.min(drag.y0, drag.y1), w: Math.abs(drag.x1 - drag.x0), h: Math.abs(drag.y1 - drag.y0) } : null);
</script>

<div class="lv">
  <div class="bar">
    {#each layouts as l (l.id)}
      <button type="button" class="tile c tab" class:sel={l.id === chosen} onclick={() => choose(l.id)}><span class="m n">{l.id}</span> {l.name}</button>
    {/each}
    {#if rights.canProgram}<button type="button" class="tile c tab emp" onclick={newLayout}>+ New</button>{/if}
    <span style="flex:1"></span>
    {#if stored && rights.canProgram}
      <button type="button" class="tile c tool" class:sel={edit} onclick={() => { edit = !edit; confirmDelete = false; }}>Edit</button>
    {/if}
  </div>
  {#if edit && stored}
    <div class="bar">
      <button type="button" class="tile c tool" onclick={addSelection}>Add selection</button>
      <button type="button" class="tile c tool" onclick={removeSelection}>Remove</button>
      <button type="button" class="tile c tool" onclick={() => arrangeSel('row')}>Row</button>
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
    </div>
  {/if}
  {#if msg}<div class="msg err">{msg}</div>{/if}
  {#if !stored}
    <div class="empty dim">
      {#if rights.canProgram}<b>No layout yet.</b> <span>+ New places the selection (or every fixture) on a plan. Edit then lets you drag them into place.</span>
      {:else}<b>No layout yet.</b>{/if}
    </div>
  {:else}
    <svg bind:this={svg} class="plan" class:editing={edit} viewBox="{box.x} {box.y} {box.w} {box.h}" preserveAspectRatio="xMidYMid meet"
      onpointerdown={(e) => down(e)} onpointermove={move} onpointerup={up} onpointercancel={cancel} onlostpointercapture={cancel}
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
  .tab { height: 38px; min-width: 88px; width: auto; padding: 0 10px; white-space: nowrap; }
  .tab .n { color: var(--dim); font-size: 10px; margin-right: 4px; }
  .tool { height: 38px; width: auto; padding: 0 12px; white-space: nowrap; }
  .tool.red { color: #f0a49a; }
  .ren { display: flex; gap: 2px; }
  .ren input { height: 36px; width: 160px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; user-select: text; }
  .msg { padding: 4px 8px; font-size: 11px; }
  .plan { flex: 1; min-height: 0; width: 100%; background: #0b0b0b; touch-action: none; user-select: none; }
  .plan.editing { background: #0d0d0b; }
  .fx { cursor: pointer; }
  .lbl { font-size: 0.34px; font-family: var(--mono); paint-order: stroke; stroke: #000; stroke-width: 0.06px; pointer-events: none; }
  .lasso { fill: rgba(227, 192, 77, 0.08); stroke: #e3c04d; stroke-width: 0.04; stroke-dasharray: 0.15 0.1; pointer-events: none; }
  .empty { margin: auto; padding: 20px; text-align: center; display: flex; flex-direction: column; gap: 6px; }
</style>
