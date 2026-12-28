<script lang="ts">
  // Button executors (canvas "Pult · Button executors", boards 1 and 2):
  // the keys of the ring surface (Buttons, Menu > Surfaces) as a grid. Each has one
  // key (Toggle by default) and no fader. A header bar (number, FIX, key
  // mode) is the label: tap selects, hold or right-click opens settings
  // (MA3: hold the label in the playback bar). The rest of the button is
  // the key, with the name at the bottom. They switch with the page like
  // the fader executors. Settings: follow the page or a fixed page, first
  // executor, ring, empty buttons, label. With a command typed (Assign,
  // Store, Edit, Delete …) a tap completes it instead of pressing the key.
  //
  // Controller rings (canvas "Pult · Controller ring"): a window wide
  // enough for a whole row of the button grid shows the grid row by row
  // and draws every controller's ring on it; drag a ring by its tag. It
  // follows its ring by whole banks. Narrower, a window with a
  // ring shows just the ring's buttons, laid out like the pads.
  import Look from '../components/Look.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { darkText, execLook } from '../lib/appearance';
  import { untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { exclusiveGroup, execKeys, execView, keyLabel, type ExecView } from '../lib/executors';
  import { executorMenu, isMenuPress, openExecutor } from '../lib/executorPopup';
  import { holdAction } from '../lib/swipey.svelte';
  import { rights } from '../lib/rights.svelte';
  import { dragRing, gridWidth, ringFirst, ringCol, ringDrag, ringRow, rings, type ShownRing } from '../lib/ring.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { cueNum } from '../lib/execDisplay';
  import { screenKey } from '../lib/cueList.svelte';
  import Icon from '../components/Icon.svelte';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  let rawW = $state(0);
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const current = $derived(engine.snap?.state.page ?? 1);
  const page = $derived(typeof settings.page === 'number' ? settings.page : current);
  const rf = $derived(ringFirst(engine.show?.input));
  const first = $derived(typeof settings.first === 'number' ? settings.first : rf);
  const showEmpty = $derived(settings.empty !== false);

  // Fixed columns like MA3: every window shows the button grid's width
  // (Mapping > grid width, default 8, the same grid the controller rings
  // move on), so an executor sits in the same place at every window size;
  // the buttons stretch or shrink instead of wrapping. Rows start at the
  // `first` setting's row.
  const grid = $derived(gridWidth(engine.show?.input));
  // Width of one button with all grid columns shown.
  const cellW = $derived(W > 0 ? (W - 6) / grid - 2 : 999);
  // Buttons need about 64 × 52 px with header bar and key (the key mode
  // shows from 84 px), 40 × 30 with the name only.
  const nameOnly = $derived(settings.label === 'name' || cellW < 64 || (H > 0 && H < 110));
  const slim = $derived(cellW < 84);
  const minH = $derived(nameOnly ? 30 : 52);
  // Too narrow for the whole row even with names only: show a part of the
  // row (columns 1-4, 5-8 …) with arrows; the buttons keep their columns.
  const MIN_W = 40;
  const parts = $derived(cellW >= MIN_W ? 1 : Math.min(grid, Math.ceil(grid / Math.max(1, Math.floor((W - 6) / (MIN_W + 2))))));
  const partW = $derived(Math.ceil(grid / parts));
  let part = $state(0);
  const partNow = $derived(Math.min(part, parts - 1));

  // Rings on the button grid (a ring on the faders shows in Playbacks).
  const all = $derived.by<ShownRing[]>(() => rings(engine.show).filter((r) => r.area === 'buttons'));
  // Rings are drawn when the window shows the current page (they follow it).
  const ringsHere = $derived(page === current ? all : []);
  // The ring a narrow window shows: the one set in its settings, else the first.
  const own = $derived(ringsHere.find((r) => r.device === settings.ring) ?? (settings.ring === 'none' ? undefined : ringsHere[0]));
  const ringsOn = $derived(engine.snap?.input?.ring_on ?? []);

  // grid: the button grid at its fixed width (or a part of each row when
  // too narrow); ring: too narrow for the row, a window with a ring shows
  // just that ring's buttons, laid out like the pads.
  const mode = $derived(parts > 1 && own ? 'ring' : 'grid');
  const col0 = $derived(mode === 'grid' ? partNow * partW : 0);
  const cols = $derived(mode === 'ring' ? own!.cols : Math.min(partW, grid - col0));
  // Fixed bank like MA3: the window shows `rows` rows of the grid (8 × 4 by
  // default) starting at the First executor row, and the buttons stretch to
  // fill it. Too short for the whole bank: part of its rows, with ▲ ▼.
  const bankRows = $derived(typeof settings.rows === 'number' ? Math.max(1, Math.min(16, settings.rows)) : 4);
  const fitIn = (h: number) => Math.max(1, Math.floor((h - 6) / (minH + 2)));
  const pager = $derived(mode === 'grid' && (parts > 1 || fitIn(H) < bankRows));
  const fitRows = $derived(fitIn(H - (pager ? 20 : 0)));
  const partRows = $derived(Math.min(bankRows, fitRows));
  const rowParts = $derived(Math.ceil(bankRows / partRows));
  let rowPart = $state(0);
  const rowNow = $derived(Math.min(rowPart, rowParts - 1));
  const rows = $derived(mode === 'ring' ? Math.min(own!.rows, fitRows) : Math.min(partRows, bankRows - rowNow * partRows));

  // First grid row of the bank (rows counted from 101): the `first`
  // setting's row; when the window's ring moves out of it, the window
  // follows by whole banks so columns and rows stay where they were.
  const firstRow = $derived(Math.max(0, Math.floor((first - rf) / grid)));
  let bank = $state(0);
  const dragging = $derived(ringDrag.active);
  $effect(() => { firstRow; bank = 0; });
  const ringAt = $derived(mode === 'grid' && own && !dragging ? ringRow(own, grid, rf) : null);
  $effect(() => {
    const r = ringAt;
    if (r == null) return;
    untrack(() => {
      const b = Math.max(0, Math.floor((r - firstRow) / bankRows));
      bank = b;
      rowPart = Math.max(0, Math.floor((r - firstRow - b * bankRows) / partRows));
    });
  });
  const topRow = $derived(firstRow + bank * bankRows + rowNow * partRows);
  const top = $derived(rf + topRow * grid);

  // Slot shown in window cell i (row by row).
  const slotAt = (i: number) => mode === 'ring' && own
    ? own.origin + Math.floor(i / cols) * grid + (i % cols)
    : top + Math.floor(i / cols) * grid + col0 + (i % cols);
  const views = $derived.by<ExecView[]>(() => {
    const show = engine.show;
    if (!show) return [];
    return Array.from({ length: cols * rows }, (_, i) => execView(show, engine.snap, page, slotAt(i)));
  });

  // Boxes to draw, in window cells (rows and columns from 1), cut to what is in view.
  const boxes = $derived.by(() => {
    if (mode === 'ring' && own) return [{ r: own, row: 1, col: 1, h: rows, w: own.cols, handle: false }];
    if (mode !== 'grid') return [];
    return ringsHere.flatMap((r) => {
      const y = ringRow(r, grid, rf) - topRow;
      const y0 = Math.max(0, y), y1 = Math.min(rows, y + r.rows);
      if (y1 <= y0) return [];
      // Cut to the columns in view (a part of the row when narrow).
      const c0 = ringCol(r, grid, rf), c1 = c0 + Math.min(r.cols, grid);
      const x0 = Math.max(col0, c0), x1 = Math.min(col0 + cols, c1);
      if (x1 <= x0) return [];
      return [{ r, row: y0 + 1, col: x0 - col0 + 1, h: y1 - y0, w: x1 - x0, handle: y >= 0 && x1 === c1 }];
    });
  });

  function grab(e: PointerEvent, r: ShownRing) {
    if (!rights.canProgram) return;
    dragRing(e, r, grid);
  }

  const words = (v: ExecView) => `Executor ${v.exec?.fixed ? v.exec.page : page}.${v.slot}`;
  const typing = () => !!ui.line.trim() || !!ui.pick;

  let held = $state<number | null>(null);
  // The release goes to the executor that was pressed, even if the page changed.
  let heldExec: number | null = null;
  function down(ev: PointerEvent, v: ExecView) {
    if (isMenuPress(ev)) return; // right-click opens the settings, never fires
    if (typing() || !v.exec) { ui.object(words(v), () => {}); return; }
    if (screenKey(v.exec, execKeys(v.exec)[0], (ev.currentTarget as Element).getBoundingClientRect())) return;
    held = v.slot; heldExec = v.exec.id;
    engine.fire({ cmd: 'executor_key', executor: v.exec.id, key: 0, pressed: true });
  }
  function up() {
    if (heldExec == null) return;
    engine.fire({ cmd: 'executor_key', executor: heldExec, key: 0, pressed: false });
    held = null; heldExec = null;
  }
  const isSel = (v: ExecView) => v.exec != null && ui.selectedExecutor === v.exec.id;
  const menuOf = (ev: MouseEvent, v: ExecView) => executorMenu(ev, rights.canProgram ? v.exec?.id : null);
  // Header tap: select the executor, or complete a typed command (Edit, Store …).
  function label(v: ExecView) {
    ui.object(words(v), () => { if (v.exec) ui.selectedExecutor = isSel(v) ? null : v.exec.id; });
  }
  const keyOf = (v: ExecView) => keyLabel(execKeys(v.exec)[0] ?? 'empty');
  const tpl = $derived(`grid-template-columns:repeat(${cols},minmax(0,1fr));grid-template-rows:repeat(${rows},minmax(0,1fr))`);
</script>

<div class="be" class:slim bind:clientWidth={rawW} bind:clientHeight={rawH}>
  <div class="area">
  <div class="grid" style={tpl}>
    {#each views as v (v.slot)}
      {#if nameOnly}
        <!-- Small: the whole button is the key (settings: Edit + tap, or right-click). -->
        <button type="button" class="bx no" class:on={v.running} class:held={held === v.slot} class:e={!v.exec} class:gap={!v.exec && !showEmpty} class:fix={v.exec?.fixed} class:sel={isSel(v)}
          data-bslot={mode === 'ring' ? undefined : v.slot}
          onpointerdown={(ev) => down(ev, v)} onpointerup={up} onpointerleave={up} onpointercancel={up} oncontextmenu={(ev) => menuOf(ev, v)}
          aria-label="{words(v)}{v.name ? ' ' + v.name : ''}">
          {#if execLook(engine.show, v.exec)}{@const lk = execLook(engine.show, v.exec)!}<Look look={lk} inset={3} below={18} />{/if}
          <span class="l" class:lkt={!!execLook(engine.show, v.exec)} class:dk={darkText(execLook(engine.show, v.exec))}>{v.name || (v.exec ? '' : v.slot)}</span>
        </button>
      {:else}
        <!-- Header bar = the executor's label (MA3 playback bar label): tap
             selects or completes a typed command, hold or right-click opens
             the settings, never fires. Below it the key; name at the bottom. -->
        <div class="bx" class:on={v.running} class:held={held === v.slot} class:e={!v.exec} class:gap={!v.exec && !showEmpty} class:fix={v.exec?.fixed} class:sel={isSel(v)}
          data-bslot={mode === 'ring' ? undefined : v.slot} role="group" oncontextmenu={(ev) => menuOf(ev, v)}>
          <button type="button" class="hd" onclick={() => label(v)} use:holdAction={v.exec && rights.canProgram ? () => openExecutor(v.exec!.id) : null}
            aria-label="{words(v)} label">
            <span class="num">{v.exec?.fixed ? v.exec.page : page}.{v.slot}</span>{#if v.exec?.fixed}<span class="fx">FIX</span>{/if}{#if exclusiveGroup(engine.show, v.exec)}{@const g = exclusiveGroup(engine.show, v.exec)}<span class="xg" title="Exclusive group {g}">X{g}</span>{/if}
            <span class="md">{v.exec ? keyOf(v) : ''}</span>
          </button>
          <button type="button" class="k" onpointerdown={(ev) => down(ev, v)} onpointerup={up} onpointerleave={up} onpointercancel={up}
            aria-label="{words(v)}{v.name ? ' ' + v.name : ''}">
            {#if execLook(engine.show, v.exec)}{@const lk = execLook(engine.show, v.exec)!}<Look look={lk} inset={3} below={18} />{/if}
            <span class="q">{#if v.running && v.playback}Cue {cueNum(v.playback.cue_number)}{/if}</span>
            <span class="l" class:lkt={!!execLook(engine.show, v.exec)} class:dk={darkText(execLook(engine.show, v.exec))}>{v.name || ' '}</span>
          </button>
        </div>
      {/if}
    {/each}
  </div>
  {#if boxes.length}
    <div class="grid over" style={tpl}>
      {#each boxes as b (b.r.device)}
        <!-- Dashed while the device's pads play something else (pads mode off). -->
        <div class="ring" class:drag={dragging && ringDrag.device === b.r.device} class:idle={!ringsOn.includes(b.r.device)}
          style="grid-row:{b.row} / span {b.h};grid-column:{b.col} / span {b.w};--rc:{b.r.color}">
          {#if b.handle && mode === 'grid'}
            <span class="tag h" role="slider" tabindex="-1" aria-label="Move the {b.r.tag} ring" aria-valuenow={b.r.origin} title="{b.r.device}: drag onto buttons or faders"
              onpointerdown={(e) => grab(e, b.r)}>{b.r.tag} <span class="gr"><Icon n="grip" /></span></span>
          {:else if b.handle || mode === 'ring'}
            <span class="tag">{b.r.tag}</span>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  </div>
  {#if pager}
    <!-- Too small for the whole bank: part of it; the buttons keep their places. -->
    <div class="pager">
      {#if parts > 1}
        <button type="button" disabled={partNow === 0} onclick={() => (part = partNow - 1)} aria-label="Columns to the left"><Icon n="left" /></button>
      {/if}
      {#if rowParts > 1}
        <button type="button" disabled={rowNow === 0} onclick={() => (rowPart = rowNow - 1)} aria-label="Rows above"><Icon n="up" /></button>
      {/if}
      <span>{top + col0}–{top + (rows - 1) * grid + col0 + cols - 1}</span>
      {#if rowParts > 1}
        <button type="button" disabled={rowNow >= rowParts - 1} onclick={() => (rowPart = rowNow + 1)} aria-label="Rows below"><Icon n="down" /></button>
      {/if}
      {#if parts > 1}
        <button type="button" disabled={partNow >= parts - 1} onclick={() => (part = partNow + 1)} aria-label="Columns to the right"><Icon n="right" /></button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .be { height: 100%; display: flex; flex-direction: column; overflow: hidden; }
  .area { flex: 1; min-height: 0; position: relative; }
  .pager { flex: none; height: 20px; display: flex; align-items: center; justify-content: space-between; gap: 4px; padding: 0 3px 3px;
    font: 10px/1 'JetBrains Mono', ui-monospace, monospace; color: #8f8f8f; }
  .pager button { height: 17px; min-width: 28px; padding: 0 6px; background: #222; border: 1px solid #2e2e2e; border-radius: 2px; color: #cfcfcf; }
  .pager button:disabled { opacity: .3; }
  .grid { height: 100%; display: grid; gap: 2px; padding: 3px; box-sizing: border-box; }
  .over { position: absolute; inset: 0; pointer-events: none; }
  .ring { margin: -2px; border: 2px solid var(--rc); border-radius: 3px; position: relative; }
  .ring.idle { border-style: dashed; }
  .ring.drag { box-shadow: 0 0 0 1px var(--rc), 0 0 12px color-mix(in srgb, var(--rc) 45%, transparent); }
  .tag { position: absolute; top: -2px; right: -2px; padding: 0 4px; font: 700 9px/13px 'JetBrains Mono', ui-monospace, monospace; color: #111; background: var(--rc); border-radius: 0 2px 0 2px; white-space: nowrap; }
  .tag.h { pointer-events: auto; cursor: grab; touch-action: none; }
  /* Bigger touch target than the tag itself. */
  .tag.h::before { content: ''; position: absolute; inset: -10px 0 -10px -12px; }
  .drag .tag.h { cursor: grabbing; }
  .gr { opacity: .7; }
  .bx { min-width: 0; min-height: 0; border-radius: 2px; display: flex; flex-direction: column; text-align: left;
    background: #191919; border: 1px solid #2e2e2e; color: #cfcfcf; overflow: hidden; padding: 0; }
  .bx.no { justify-content: center; align-items: center; text-align: center; padding: 2px 4px; touch-action: none; }
  /* Header bar: number, FIX, key mode. */
  .hd { flex: none; height: 16px; display: flex; align-items: center; gap: 4px; padding: 0 5px; background: #222; border: 0; border-bottom: 1px solid #2e2e2e;
    color: #8f8f8f; font: 9px/1 'JetBrains Mono', ui-monospace, monospace; text-align: left; min-width: 0; }
  .md { margin-left: auto; font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-transform: uppercase; letter-spacing: .03em; }
  .k { flex: 1; min-height: 0; display: flex; flex-direction: column; justify-content: space-between; padding: 3px 7px 6px; background: none; border: 0;
    color: inherit; text-align: left; touch-action: none; min-width: 0; }
  .q { font-size: 10px; white-space: nowrap; overflow: hidden; }
  .l { font-size: 12px; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .k .l { font-size: 15px; font-weight: 600; line-height: 1.1; }
  /* MA3: a button executor shows its sequence's appearance. */
  .k, .bx.no { position: relative; overflow: hidden; }
  .k > span, .bx.no > span.l { position: relative; }
  .lkt { color: #fff; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .lkt.dk { color: #111; text-shadow: 0 0 2px rgba(255, 255, 255, .6); }
  .no .l { font-size: 11px; }
  .bx.on { border-color: #3f5f42; color: #7fb383; background: #141c15; }
  .bx.on .hd { background: #1b261c; border-bottom-color: #3f5f42; color: #7fb383; }
  .bx.held { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .bx.sel { outline: 1px solid var(--sel-line); }
  .bx.sel .hd { background: var(--sel-bg); color: var(--sel); }
  .bx.e { opacity: .35; border-style: dashed; }
  /* Empty buttons off: the place stays (so the others keep theirs), nothing drawn. */
  .bx.gap { opacity: 0; }
  .slim .md { display: none; }
  .slim .k .l { font-size: 13px; }
  .slim .k { padding: 3px 5px 5px; }
  .bx.fix { border-style: dashed; border-color: #6a6a6a; }
  .xg { margin-left: 3px; padding: 0 3px; font-size: 8px; color: #9fc4e8; border: 1px solid #4a6a8a; border-radius: 1px; }
  .fx { padding: 0 3px; font-size: 8px; color: #111; background: #9a9a9a; border-radius: 1px; }
</style>
