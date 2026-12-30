<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  import { keepScroll } from '../lib/uiMemory.svelte';
  // The user-defined area of this screen: a dotted grid of near-square cells with windows on it.
  // As on MA3: tap an empty cell to add a window (or drag to draw one), drag
  // a title bar to move, drag the corner to resize, double tap a title bar to
  // fill the free space, ≡ opens the window's settings. Windows never overlap.
  import { engine } from '../lib/engine.svelte';
  import { TAP_SLOP, startDrag } from '../lib/drag';
  import { screens } from '../lib/screen.svelte';
  import { growFrom, maximize, placeMoved, placeResized, fits, type Rect, type WindowSpec } from '../lib/layout';
  import { windowDef } from '../windows/registry';
  import { changedAction } from '../lib/poolAction';
  import { rights } from '../lib/rights.svelte';
  import WinCells from './WinCells.svelte';
  import Icon from './Icon.svelte';

  const s = $derived(screens.screen);
  const g = $derived(s.grid);
  // A Playback-only screen cannot change its windows.
  const locked = $derived(s.locked || !rights.canProgram);
  let area: HTMLDivElement;
  // As many cells across as the screen is set to; the rows follow from the height,
  // so the cells are as square as a full area allows (lib/layout fitGrid).
  let AW = $state(0), AH = $state(0);
  $effect.pre(() => { if (AW && AH) screens.area = { w: AW, h: AH }; });
  $effect(() => { const box = () => area.getBoundingClientRect(); screens.areaBox = box; return () => { if (screens.areaBox === box) screens.areaBox = null; }; });

  type Drag =
    | { kind: 'move'; id: string; start: Rect; px: number; py: number; moved: boolean; tile?: boolean }
    | { kind: 'resize'; id: string; start: Rect; px: number; py: number }
    | { kind: 'draw'; cx: number; cy: number; px: number; py: number; moved: boolean };
  let drag = $state<Drag | null>(null);
  /** Where the dragged window (or new one) would land; bad = no room. */
  let ghost = $state<{ rect: Rect; bad: boolean } | null>(null);
  let lastTap = { id: '', t: 0 };

  function cellSize() {
    const r = area.getBoundingClientRect();
    return { w: r.width / g.cols, h: r.height / g.rows, left: r.left, top: r.top };
  }
  function cellAt(e: PointerEvent) {
    const c = cellSize();
    return { x: Math.max(0, Math.min(g.cols - 1, Math.floor((e.clientX - c.left) / c.w))), y: Math.max(0, Math.min(g.rows - 1, Math.floor((e.clientY - c.top) / c.h))) };
  }
  const others = (id?: string) => s.windows.filter((w) => w.id !== id);

  function startMove(e: PointerEvent, w: WindowSpec, tile = false) {
    if (e.button !== 0 || drag) return;
    // A locked screen still opens settings from a title tile.
    if (locked) { if (tile) screens.popup = { kind: 'settings', window: w.id }; return; }
    capture(e.currentTarget as HTMLElement, e);
    drag = { kind: 'move', id: w.id, start: { x: w.x, y: w.y, w: w.w, h: w.h }, px: e.clientX, py: e.clientY, moved: false, tile };
  }
  function startResize(e: PointerEvent, w: WindowSpec) {
    if (locked || e.button !== 0 || drag) return;
    e.stopPropagation();
    capture(e.currentTarget as HTMLElement, e);
    drag = { kind: 'resize', id: w.id, start: { x: w.x, y: w.y, w: w.w, h: w.h }, px: e.clientX, py: e.clientY };
  }
  function startDraw(e: PointerEvent) {
    if (locked || e.button !== 0 || e.target !== area || drag) return;
    capture(area, e);
    const c = cellAt(e);
    drag = { kind: 'draw', cx: c.x, cy: c.y, px: e.clientX, py: e.clientY, moved: false };
  }

  function capture(el: HTMLElement, e: PointerEvent) {
    startDrag(el, e, { move: onMove, end: (_, cancelled) => (cancelled ? (drag = null, ghost = null) : onUp()) });
  }
  function onMove(e: PointerEvent) {
    if (!drag) return;
    const c = cellSize();
    const dx = Math.round((e.clientX - drag.px) / c.w), dy = Math.round((e.clientY - drag.py) / c.h);
    if (drag.kind === 'move') {
      // A finger wobbles more than a mouse: a press is still a tap (settings on a
      // pool title, double tap on a title bar) until it travels TAP_SLOP px or
      // reaches another cell.
      if (dx || dy || Math.abs(e.clientX - drag.px) + Math.abs(e.clientY - drag.py) > TAP_SLOP) drag.moved = true;
      if (!drag.moved) return;
      const want = { ...drag.start, x: drag.start.x + dx, y: drag.start.y + dy };
      const r = placeMoved(want, g, others(drag.id));
      ghost = r ? { rect: r, bad: false } : { rect: want, bad: true };
    } else if (drag.kind === 'resize') {
      const id = drag.id;
      const w = s.windows.find((x) => x.id === id);
      const min = (w && (windowDef(w.type)?.minOf?.(w) ?? windowDef(w.type)?.min)) || { w: 1, h: 1 };
      ghost = { rect: placeResized(drag.start, drag.start.w + dx, drag.start.h + dy, g, others(drag.id), min), bad: false };
    } else {
      const p = cellAt(e);
      if (p.x !== drag.cx || p.y !== drag.cy) drag.moved = true;
      if (!drag.moved) return;
      const r = { x: Math.min(p.x, drag.cx), y: Math.min(p.y, drag.cy), w: Math.abs(p.x - drag.cx) + 1, h: Math.abs(p.y - drag.cy) + 1 };
      ghost = { rect: r, bad: !fits(r, g, s.windows) };
    }
  }

  function onUp() {
    const d = drag;
    drag = null;
    const gh = ghost;
    ghost = null;
    if (!d) return;
    if (d.kind === 'move') {
      if (!d.moved && d.tile) { screens.popup = { kind: 'settings', window: d.id }; return; }
      if (!d.moved) {
        // Double tap on the title bar: as large as the free space allows.
        const now = Date.now();
        if (lastTap.id === d.id && now - lastTap.t < 350) {
          screens.moveWindow(d.id, maximize(d.start, g, others(d.id)));
          lastTap = { id: '', t: 0 };
        } else lastTap = { id: d.id, t: now };
        return;
      }
      if (gh && !gh.bad) screens.moveWindow(d.id, gh.rect);
    } else if (d.kind === 'resize') {
      if (gh) screens.moveWindow(d.id, gh.rect);
    } else {
      if (!d.moved) {
        const r = growFrom(d.cx, d.cy, g, s.windows);
        if (r) screens.popup = { kind: 'add', rect: r };
      } else if (gh && !gh.bad) screens.popup = { kind: 'add', rect: gh.rect };
    }
  }

  const pos = (r: Rect) => `left:calc(${(r.x / g.cols) * 100}% + 3px);top:calc(${(r.y / g.rows) * 100}% + 3px);width:calc(${(r.w / g.cols) * 100}% - 6px);height:calc(${(r.h / g.rows) * 100}% - 6px)`;
  const zoom = (w: WindowSpec) => (w.settings?.font === 'small' ? 0.85 : w.settings?.font === 'large' ? 1.25 : 1);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="area" class:locked={locked} class:editing={drag !== null} bind:this={area}
  style="--cols:{g.cols};--rows:{g.rows}" bind:clientWidth={AW} bind:clientHeight={AH} onpointerdown={startDraw}>
  {#each s.windows as w (w.id)}
    {@const def = windowDef(w.type)}
    {@const title = def?.title?.(w, engine.show) ?? def?.name ?? w.type}
    {@const tile = def?.header === 'tile'}
    {@const side = !tile && !!def?.sideBar?.(w)}
    {@const bar = !tile && !side && w.settings?.titleBar !== false}
    <section class="win gw" class:poolwin={tile} class:side class:onerow={tile && w.h === 1} class:moving={drag && 'id' in drag && drag.id === w.id} style="{pos(w)}{tile && def?.color ? `;--pool-c:${def.color}` : ''}" aria-label={title}>
      {#if bar}
        <div class="wt" onpointerdown={(e) => startMove(e, w)}>
          <button type="button" class="logo" aria-label="Settings of {title}" onpointerdown={(e) => e.stopPropagation()}
            onclick={() => (screens.popup = { kind: 'settings', window: w.id })}><Icon n="menu" /></button>
          <b>{title}</b>
          {#if def?.bar}<span class="wbar"><def.bar win={w} /></span>{/if}
        </div>
      {:else if side}
        <!-- No room for a title bar: ≡ beside the body. Tap = settings, drag = move (as a pool's title). -->
        <button type="button" class="logo" aria-label="Settings of {title}" onpointerdown={(e) => startMove(e, w, true)}
          onclick={(e) => { if (e.detail === 0) screens.popup = { kind: 'settings', window: w.id }; }}><Icon n="menu" /></button>
      {:else if !tile}
        <button type="button" class="logo float" aria-label="Settings of {title}" onpointerdown={(e) => startMove(e, w)}
          onclick={() => (screens.popup = { kind: 'settings', window: w.id })}><Icon n="menu" /></button>
      {/if}
      <div class="wb" class:pool={tile} use:scrollbar data-keep={`${s.view ?? '-'}:${w.id}:${w.type}`} use:keepScroll={`${s.view ?? '-'}:${w.id}:${w.type}`} style="zoom:{zoom(w)}">
        {#if def}
          <WinCells w={w.w} h={w.h} cols={g.cols} cw={AW / g.cols} ch={AH / g.rows} zoom={zoom(w)}>
            <def.body {...def.props?.(w) ?? {}} {...(tile ? { head: { title, w: w.w, h: w.h, list: w.settings?.display === 'list', action: changedAction(w.type, w.settings?.action), first: typeof w.settings?.firstIndex === 'number' ? w.settings.firstIndex : 1, move: (e: PointerEvent) => startMove(e, w, true) } } : {})} />
          </WinCells>
        {:else}
          <p class="dim" style="margin:8px">Unknown window "{w.type}". Delete it in its settings.</p>
        {/if}
      </div>
      {#if !locked}<span class="rz" aria-hidden="true" onpointerdown={(e) => startResize(e, w)}></span>{/if}
    </section>
  {/each}
  {#if ghost}<div class="ghost" class:bad={ghost.bad} style={pos(ghost.rect)}>{#if drag?.kind === 'draw'}<span class="gsz">{ghost.rect.w} × {ghost.rect.h}</span>{/if}</div>{/if}
  <!-- The drawn rectangle stays lit above the veil while the Add window pop-up is open, as on MA3. -->
  {#if screens.popup?.kind === 'add'}<div class="ghost pending" style={pos(screens.popup.rect)}><span class="gsz">{screens.popup.rect.w} × {screens.popup.rect.h}</span></div>{/if}
  {#if !s.windows.length}
    <div class="empty dim">
      <b>Empty screen</b>
      {#if !rights.canProgram}<span>This screen is Playback only. Recall a view with the view buttons.</span>
      {:else if locked}<span>Windows are locked. Unlock them in Menu, Configure display.</span>
      {:else}<span>Tap a grid cell to add a window, or drag to draw one. Tap a view button to recall a view.</span>{/if}
    </div>
  {/if}
</div>

<style>
  /* Grid dots sit on the cell corners. A percentage position is taken from (area - one cell), hence cols - 1. */
  .area { flex: 1; min-height: 0; position: relative; background-color: #050505; touch-action: none;
    background-image: radial-gradient(circle, #2c2c2c .7px, transparent 1.1px);
    background-size: calc(100% / var(--cols)) calc(100% / var(--rows));
    background-position: calc(-50% / (var(--cols) - 1)) calc(-50% / (var(--rows) - 1)); cursor: copy; }
  .area.locked { cursor: default; background-image: none; }
  .gw { position: absolute; cursor: default; border-radius: 8px; overflow: hidden; }
  .gw.moving { opacity: .5; }
  /* A pool has no frame line; a line in the pool's colour runs along its top, from the title block. */
  .gw.poolwin { border: 0; background: #000; }
  .wt { padding-left: 0; cursor: grab; touch-action: none; }
  .locked .wt { cursor: default; }
  .wb.pool { container-type: size; scroll-snap-type: y proximity; }
  .wbar { flex: 1; min-width: 0; display: flex; cursor: default; }
  .logo { width: var(--bar-h); height: calc(var(--bar-h) - 1px); flex: none; border: 0; border-right: 1px solid var(--line); background: #232323; color: #a8a8a8; font-size: 13px; padding: 0; }
  .gw.side { flex-direction: row; }
  .side .logo { height: auto; cursor: grab; touch-action: none; }
  .side .wb { min-width: 0; }
  .logo:hover { color: var(--sel); }
  .logo.float { position: absolute; left: 0; top: 0; z-index: 2; width: var(--chip-h); height: var(--chip-h); border: 1px solid var(--line); opacity: .6; }
  .rz { position: absolute; right: 0; bottom: 0; width: var(--chip-h); height: var(--chip-h); cursor: nwse-resize; touch-action: none; z-index: 2;
    background: linear-gradient(135deg, transparent 78%, #4a4a4a 78%); }
  .ghost { position: absolute; border-radius: 8px; border: 2px dashed var(--sel); background: rgba(227, 192, 77, .08); pointer-events: none; z-index: 3; }
  .ghost.pending { z-index: 21; border-style: solid; background: rgba(227, 192, 77, .14); }
  .gsz { position: absolute; right: 6px; bottom: 4px; font-size: 12px; font-weight: 600; color: var(--sel); }
  .ghost.bad .gsz { color: var(--warn); }
  .ghost.bad { border-color: var(--warn); background: rgba(217, 128, 128, .08); }
  .empty { position: absolute; left: 25%; right: 25%; top: 40%; display: flex; flex-direction: column; align-items: center; gap: 4px; text-align: center; pointer-events: none; }
  .empty b { color: #d6d6d6; font-weight: 600; }
</style>
