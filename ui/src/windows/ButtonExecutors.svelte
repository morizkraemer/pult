<script lang="ts">
  // Button executors (canvas "Pult · Button executors", boards 1 and 2):
  // the button-only executors 101 and up as a grid of keys. Each has one
  // key (Toggle by default) and no fader; they switch with the page like
  // the fader executors. Settings: follow the page or a fixed page, first
  // executor, ring, empty buttons, label. With a command typed (Assign,
  // Store, Edit, Delete …) a tap completes it instead of pressing the key.
  //
  // Controller rings (canvas "Pult · Controller ring"): a window wide
  // enough for a whole row of the button grid shows the grid row by row
  // and draws every controller's ring on it; drag a ring by its tag. It
  // scrolls by rows to keep its ring in view. Narrower, a window with a
  // ring shows just the ring's buttons, laid out like the pads.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { BUTTON_SLOT, buttonExecutors, execKeys, execView, keyLabel, type ExecView } from '../lib/executors';
  import { openExecutor } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
  import { startDrag } from '../lib/drag';
  import { gridWidth, place, RING_FIRST, ringCol, ringRow, rings, type ShownRing } from '../lib/ring.svelte';
  import type { WindowSettings } from '../lib/layout';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  let W = $state(0);
  let H = $state(0);
  const current = $derived(engine.snap?.state.page ?? 1);
  const page = $derived(typeof settings.page === 'number' ? settings.page : current);
  const first = $derived(typeof settings.first === 'number' ? settings.first : BUTTON_SLOT);
  const nameOnly = $derived(settings.label === 'name' || (W > 0 && (W < 260 || H < 110)));
  // Buttons need about 84 × 52 px with number and key, 60 × 36 with the name only.
  const minW = $derived(nameOnly ? 60 : 84);
  const minH = $derived(nameOnly ? 36 : 52);
  const fitCols = $derived(Math.max(1, Math.min(32, Math.floor((W - 4) / (minW + 2)))));
  const fitRows = $derived(Math.max(1, Math.floor((H - 4) / (minH + 2))));
  const showEmpty = $derived(settings.empty !== false);

  const grid = $derived(gridWidth(engine.show?.input));
  // While a ring is dragged it moves here at once; the engine catches up.
  let dragOrigin = $state<{ device: string; origin: number } | null>(null);
  const all = $derived.by<ShownRing[]>(() => rings(engine.show).map((r) => (dragOrigin?.device === r.device ? { ...r, origin: dragOrigin.origin } : r)));
  // Rings are drawn when the window shows the current page (they follow it).
  const ringsHere = $derived(page === current ? all : []);
  // The ring a narrow window shows: the one set in its settings, else the first.
  const own = $derived(ringsHere.find((r) => r.device === settings.ring) ?? (settings.ring === 'none' ? undefined : ringsHere[0]));
  const ringsOn = $derived(engine.snap?.input?.ring_on ?? []);

  // grid: a view onto the button grid; ring: just one ring's buttons; plain: as before rings.
  const mode = $derived(ringsHere.length && fitCols >= grid ? 'grid' : own ? 'ring' : 'plain');
  const cols = $derived(mode === 'grid' ? grid : mode === 'ring' ? own!.cols : fitCols);
  const rows = $derived(mode === 'ring' ? Math.min(own!.rows, fitRows) : fitRows);

  // First grid row shown (rows counted from 101): starts at the `first`
  // setting's row and scrolls only as far as needed to keep `own` in view.
  const firstRow = $derived(Math.max(0, Math.floor((first - RING_FIRST) / grid)));
  let topRow = $state(0);
  let dragging = $state(false);
  $effect(() => { topRow = firstRow; });
  $effect(() => {
    if (mode !== 'grid' || !own || dragging) return;
    const r = ringRow(own, grid);
    const lo = Math.max(0, r + Math.min(own.rows, rows) - rows);
    const t = Math.max(lo, Math.min(topRow, r));
    if (t !== topRow) topRow = t;
  });
  const top = $derived(RING_FIRST + topRow * grid);

  const views = $derived.by<ExecView[]>(() => {
    const show = engine.show;
    if (!show) return [];
    if (mode === 'grid') return buttonExecutors(show, engine.snap, page, top, cols * rows);
    if (mode === 'ring' && own) return Array.from({ length: cols * rows }, (_, i) => execView(show, engine.snap, page, own.origin + Math.floor(i / cols) * grid + (i % cols)));
    const fit = cols * rows;
    if (showEmpty) return buttonExecutors(show, engine.snap, page, first, fit);
    const last = Math.max(first, ...show.executors.filter((e) => (e.page === page || e.fixed) && e.slot >= first).map((e) => e.slot));
    return buttonExecutors(show, engine.snap, page, first, last - first + 1).filter((v) => v.exec).slice(0, fit);
  });

  // Boxes to draw, in window cells (rows and columns from 1), cut to what is in view.
  const boxes = $derived.by(() => {
    if (mode === 'ring' && own) return [{ r: own, row: 1, col: 1, h: rows, w: own.cols, handle: false }];
    if (mode !== 'grid') return [];
    return ringsHere.flatMap((r) => {
      const y = ringRow(r, grid) - topRow;
      const y0 = Math.max(0, y), y1 = Math.min(rows, y + r.rows);
      if (y1 <= y0) return [];
      return [{ r, row: y0 + 1, col: ringCol(r, grid) + 1, h: y1 - y0, w: Math.min(r.cols, grid), handle: y >= 0 }];
    });
  });

  let gridEl = $state<HTMLDivElement>();
  // Drag a ring by its tag: it snaps to whole buttons and stays in view.
  function grab(e: PointerEvent, r: ShownRing) {
    if (mode !== 'grid' || !gridEl || !rights.canProgram) return;
    e.preventDefault(); e.stopPropagation();
    const rect = gridEl.getBoundingClientRect();
    const cw = (rect.width - 6 + 2) / cols, ch = (rect.height - 6 + 2) / rows;
    const at = (ev: PointerEvent) => ({ c: Math.floor((ev.clientX - rect.left - 3) / cw), r: Math.floor((ev.clientY - rect.top - 3) / ch) });
    const start = at(e);
    const o = { r: ringRow(r, grid) - topRow, c: ringCol(r, grid) };
    dragging = true;
    dragOrigin = { device: r.device, origin: r.origin };
    let sent = r.origin;
    startDrag(e.currentTarget as HTMLElement, e, {
      move: (ev) => {
        const p = at(ev);
        const row = Math.max(0, Math.min(rows - Math.min(r.rows, rows), o.r + p.r - start.r));
        const origin = place(topRow + row, o.c + p.c - start.c, r.cols, grid);
        dragOrigin = { device: r.device, origin };
        if (origin !== sent) { sent = origin; send(r, origin); }
      },
      end: () => { dragging = false; setTimeout(() => { if (!dragging) dragOrigin = null; }, 300); },
    });
  }
  function send(r: ShownRing, origin: number) {
    engine.send({ cmd: 'input_ring', ring: { device: r.device, origin, cols: r.cols, rows: r.rows, ...(r.color && engine.show?.input?.rings?.find((x) => x.device === r.device)?.color ? { color: r.color } : {}) } })
      .catch((err) => console.warn('input_ring', err.message));
  }

  const words = (v: ExecView) => `Executor ${v.exec?.fixed ? v.exec.page : page}.${v.slot}`;
  const typing = () => !!ui.line.trim() || !!ui.pick;

  let held = $state<number | null>(null);
  // The release goes to the executor that was pressed, even if the page changed.
  let heldExec: number | null = null;
  function down(v: ExecView) {
    if (typing() || !v.exec) { ui.object(words(v), () => {}); return; }
    held = v.slot; heldExec = v.exec.id;
    engine.fire({ cmd: 'executor_key', executor: v.exec.id, key: 0, pressed: true });
  }
  function up() {
    if (heldExec == null) return;
    engine.fire({ cmd: 'executor_key', executor: heldExec, key: 0, pressed: false });
    held = null; heldExec = null;
  }
  function menu(ev: MouseEvent, v: ExecView) {
    ev.preventDefault();
    if (v.exec && rights.canProgram) openExecutor(v.exec.id);
  }
  const keyOf = (v: ExecView) => keyLabel(execKeys(v.exec)[0] ?? 'empty');
  const tpl = $derived(`grid-template-columns:repeat(${cols},minmax(0,1fr));grid-template-rows:repeat(${rows},minmax(0,1fr))`);
</script>

<div class="be" bind:clientWidth={W} bind:clientHeight={H}>
  <div class="grid" bind:this={gridEl} style={tpl}>
    {#each views as v (v.slot)}
      <button type="button" class="bx" class:on={v.running} class:held={held === v.slot} class:e={!v.exec} class:fix={v.exec?.fixed} class:sel={v.exec != null && ui.selectedExecutor === v.exec.id}
        class:no={nameOnly}
        onpointerdown={() => down(v)} onpointerup={up} onpointerleave={up} onpointercancel={up} oncontextmenu={(ev) => menu(ev, v)}
        aria-label="{words(v)}{v.name ? ' ' + v.name : ''}">
        {#if nameOnly}
          <span class="l">{v.name || (v.exec ? '' : v.slot)}</span>
        {:else}
          <span class="n"><span>{v.exec?.fixed ? v.exec.page : page}.{v.slot}</span>{#if v.exec?.fixed}<span class="fx">FIX</span>{/if}</span>
          <span class="l">{v.name || ' '}</span>
          <span class="f">{v.exec ? keyOf(v) : ' '}{#if v.running && v.playback} · {v.playback.cue_number}{/if}</span>
        {/if}
      </button>
    {/each}
  </div>
  {#if boxes.length}
    <div class="grid over" style={tpl}>
      {#each boxes as b (b.r.device)}
        <!-- Dashed while the device's pads play something else (pads mode off). -->
        <div class="ring" class:drag={dragging && dragOrigin?.device === b.r.device} class:idle={!ringsOn.includes(b.r.device)}
          style="grid-row:{b.row} / span {b.h};grid-column:{b.col} / span {b.w};--rc:{b.r.color}">
          {#if b.handle && mode === 'grid'}
            <span class="tag h" role="slider" tabindex="-1" aria-label="Move the {b.r.tag} ring" aria-valuenow={b.r.origin} title="{b.r.device}: drag to move"
              onpointerdown={(e) => grab(e, b.r)}>{b.r.tag} <span class="gr">⠿</span></span>
          {:else if b.handle || mode === 'ring'}
            <span class="tag">{b.r.tag}</span>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .be { height: 100%; position: relative; }
  .grid { height: 100%; display: grid; gap: 2px; padding: 3px; box-sizing: border-box; }
  .over { position: absolute; inset: 0; pointer-events: none; }
  .ring { margin: -2px; border: 2px solid var(--rc); border-radius: 3px; position: relative; }
  .ring.idle { border-style: dashed; }
  .ring.drag { box-shadow: 0 0 0 1px var(--rc), 0 0 12px color-mix(in srgb, var(--rc) 45%, transparent); }
  .tag { position: absolute; top: -2px; right: -2px; padding: 0 4px; font: 700 9px/13px 'JetBrains Mono', ui-monospace, monospace; color: #111; background: var(--rc); border-radius: 0 2px 0 2px; white-space: nowrap; }
  .tag.h { pointer-events: auto; cursor: grab; touch-action: none; }
  /* Bigger touch target than the tag itself. */
  .tag.h::before { content: ''; position: absolute; inset: -10px -6px -10px -10px; }
  .drag .tag.h { cursor: grabbing; }
  .gr { opacity: .7; }
  .bx { min-width: 0; min-height: 0; border-radius: 2px; padding: 4px 6px; display: flex; flex-direction: column; justify-content: space-between; text-align: left;
    background: #191919; border: 1px solid #2e2e2e; color: #cfcfcf; touch-action: none; overflow: hidden; }
  .bx.no { justify-content: center; align-items: center; text-align: center; padding: 2px 4px; }
  .n { font-family: 'JetBrains Mono', ui-monospace, monospace; font-size: 9px; color: #8f8f8f; display: flex; justify-content: space-between; }
  .l { font-size: 12px; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .no .l { font-size: 11px; }
  .f { font-size: 10px; color: #8f8f8f; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bx.on { border-color: #3f5f42; color: #7fb383; background: #141c15; }
  .bx.on .f { color: #7fb383; }
  .bx.held { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .bx.sel { outline: 1px solid var(--sel-line); }
  .bx.e { opacity: .35; border-style: dashed; }
  .bx.fix { border-style: dashed; border-color: #6a6a6a; }
  .fx { padding: 0 3px; font-size: 8px; color: #111; background: #9a9a9a; border-radius: 1px; }
</style>
