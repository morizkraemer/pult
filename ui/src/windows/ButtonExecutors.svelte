<script lang="ts">
  // Button executors (canvas "Pult · Button executors", boards 1 and 2):
  // the button-only executors 101 and up as a grid of keys. Each has one
  // key (Toggle by default) and no fader; they switch with the page like
  // the fader executors. Settings: follow the page or a fixed page, first
  // executor, columns, empty buttons, label. With a command typed (Assign,
  // Store, Edit, Delete …) a tap completes it instead of pressing the key.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { BUTTON_SLOT, buttonExecutors, execKeys, execView, keyLabel, type ExecView } from '../lib/executors';
  import { ring } from '../lib/ring.svelte';
  import { openExecutor } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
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
  const fitCols = $derived(Math.max(1, Math.min(16, Math.floor((W - 4) / (minW + 2)))));
  const fitRows = $derived(Math.max(1, Math.floor((H - 4) / (minH + 2))));
  // PROTOTYPE ring: the first controller ring this window shows.
  const rg = $derived(ring.rings[0] ?? null);
  // Grid mode: the window is a view onto the button grid (grid width wide)
  // and scrolls by rows so the ring stays in view. Ring mode: too narrow
  // for the grid, so it shows just the ring's buttons, laid out like the pads.
  const mode = $derived(!rg ? 'plain' : fitCols >= ring.grid ? 'grid' : 'ring');
  const cols = $derived(mode === 'grid' ? ring.grid : mode === 'ring' ? rg!.cols : typeof settings.columns === 'number' ? settings.columns : fitCols);
  const rows = $derived(mode === 'ring' ? Math.min(rg!.rows, fitRows) : fitRows);
  const ringRow = $derived(rg ? Math.floor((rg.origin - first) / ring.grid) : 0);
  const topRow = $derived(mode === 'grid' && rg ? Math.max(0, Math.min(ringRow, ringRow + rg.rows - rows)) : 0);
  const box = $derived(mode === 'grid' && rg ? { r: ringRow - topRow, c: (rg.origin - first) % ring.grid, h: Math.min(rg.rows, rows - (ringRow - topRow)), w: rg.cols } : mode === 'ring' && rg ? { r: 0, c: 0, h: rows, w: rg.cols } : null);
  const showEmpty = $derived(settings.empty !== false);
  const views = $derived.by<ExecView[]>(() => {
    const show = engine.show;
    if (!show) return [];
    if (mode === 'grid') return buttonExecutors(show, engine.snap, page, first + topRow * ring.grid, cols * rows);
    if (mode === 'ring' && rg) return Array.from({ length: cols * rows }, (_, i) => execView(show, engine.snap, page, rg.origin + Math.floor(i / cols) * ring.grid + (i % cols)));
    const fit = cols * rows;
    if (showEmpty) return buttonExecutors(show, engine.snap, page, first, fit);
    const last = Math.max(first, ...show.executors.filter((e) => (e.page === page || e.fixed) && e.slot >= first).map((e) => e.slot));
    return buttonExecutors(show, engine.snap, page, first, last - first + 1).filter((v) => v.exec).slice(0, fit);
  });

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
</script>

<div class="be" bind:clientWidth={W} bind:clientHeight={H}>
  <div class="grid" style="grid-template-columns:repeat({cols},minmax(0,1fr));grid-template-rows:repeat({rows},minmax(0,1fr))">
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
  {#if box && rg}
    <div class="grid over" style="grid-template-columns:repeat({cols},minmax(0,1fr));grid-template-rows:repeat({rows},minmax(0,1fr))">
      <div class="ring" style="grid-row:{box.r + 1} / span {box.h};grid-column:{box.c + 1} / span {box.w};--rc:{rg.color}"><span class="tag">{rg.tag}</span></div>
      {#if mode === 'grid'}
        <!-- Other devices' rings, where they are in view. -->
        {#each ring.rings.slice(1) as o (o.device)}
          {@const r = Math.floor((o.origin - first) / ring.grid) - topRow}
          {#if r < rows && r + o.rows > 0}
            <div class="ring" style="grid-row:{Math.max(0, r) + 1} / span {Math.min(o.rows + Math.min(0, r), rows - Math.max(0, r))};grid-column:{((o.origin - first) % ring.grid) + 1} / span {o.cols};--rc:{o.color}"><span class="tag">{o.tag}</span></div>
          {/if}
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .be { height: 100%; position: relative; }
  .over { position: absolute; inset: 0; pointer-events: none; }
  .ring { margin: -2px; border: 2px solid var(--rc); border-radius: 3px; position: relative; }
  .tag { position: absolute; top: -2px; right: -2px; padding: 0 4px; font: 700 9px/13px 'JetBrains Mono', ui-monospace, monospace; color: #111; background: var(--rc); border-radius: 0 2px 0 2px; }
  .grid { height: 100%; display: grid; gap: 2px; padding: 3px; box-sizing: border-box; }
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
