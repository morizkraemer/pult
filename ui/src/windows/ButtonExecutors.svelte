<script lang="ts">
  // Button executors (canvas "Pult · Button executors", boards 1 and 2):
  // the button-only executors 101 and up as a grid of keys. Each has one
  // key (Toggle by default) and no fader; they switch with the page like
  // the fader executors. Settings: follow the page or a fixed page, first
  // executor, columns, empty buttons, label. With a command typed (Assign,
  // Store, Edit, Delete …) a tap completes it instead of pressing the key.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { BUTTON_SLOT, buttonExecutors, execKeys, keyLabel, type ExecView } from '../lib/executors';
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
  const cols = $derived(typeof settings.columns === 'number' ? settings.columns : Math.max(1, Math.min(12, Math.floor((W - 4) / (minW + 2)))));
  const rows = $derived(Math.max(1, Math.floor((H - 4) / (minH + 2))));
  const showEmpty = $derived(settings.empty !== false);
  const views = $derived.by<ExecView[]>(() => {
    const show = engine.show;
    if (!show) return [];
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
</div>

<style>
  .be { height: 100%; }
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
