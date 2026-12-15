<script lang="ts">
  // A key in a controller strip that plays its own executor (a row of
  // keys set to "own executors" in Menu > Surfaces): number and name on
  // top, the executor's first key below. Right-click opens its settings.
  import { engine } from '../lib/engine.svelte';
  import { execKeys, keyLabel, type ExecView } from '../lib/executors';
  import { executorMenu, isMenuPress } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
  import { screenKey } from '../lib/cueList.svelte';
  import { ui } from '../lib/ui.svelte';
  import ExecBody from './ExecBody.svelte';
  import { modeFor } from '../lib/execDisplay';

  // key: which of the executor's keys (a strip key row plays key n of the strip executor; own executors key 1).
  // keyOnly: just the key's function, as the keys in a Playbacks strip.
  let { x, page, small = false, key = 0, keyOnly = false }: { x: ExecView; page: number; small?: boolean; key?: number; keyOnly?: boolean } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty');
  let pressed = $state(false);
  const mode = $derived(modeFor(engine.show, x));
  const stack = $derived(mode !== 'name');
  function down(ev: PointerEvent) {
    if (isMenuPress(ev)) return; // right-click opens the settings, never fires
    // MA3: with a command typed (Delete, Store, Edit …) the key completes it with this executor.
    if (ui.line.trim() || ui.pick) { ui.object(`Executor ${e?.fixed ? e.page : page}.${x.slot}`); return; }
    if (!e || !on) return;
    if (screenKey(e, execKeys(e)[key], (ev.currentTarget as Element).getBoundingClientRect())) return;
    pressed = true;
    engine.fire({ cmd: 'executor_key', executor: e.id, key, pressed: true });
  }
  function up() {
    if (!e || !pressed) return;
    pressed = false;
    engine.fire({ cmd: 'executor_key', executor: e.id, key, pressed: false });
  }
</script>

<button type="button" class="sk" class:stack class:small class:off={!on} class:run={x.running} class:sel={pressed}
  onpointerdown={down} onpointerup={up} onpointerleave={up} onpointercancel={up} oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  {#if keyOnly}<span class="ko">{on ? keyLabel(execKeys(e)[key]) : ''}</span>
  {:else}
    <span class="m num">{page}.{x.slot}</span>
    {#if small}<span class="nm">{x.name}</span>{:else}<span class="nm">{x.name || ' '}</span>{/if}
    {#if stack && !small}<ExecBody {x} {mode} small />{/if}
    {#if !small}<span class="m k">{on ? keyLabel(execKeys(e)[key]) : ''}</span>{/if}
  {/if}
</button>

<style>
  .sk { flex: none; height: 40px; min-width: 0; display: flex; flex-direction: column; align-items: stretch; justify-content: space-between; text-align: left;
    background: #1d1d1d; border: 1px solid var(--tile-line); border-radius: 2px; padding: 1px 4px 2px; color: #ddd; touch-action: none; overflow: hidden; }
  .sk.small { height: 26px; flex-direction: row; align-items: center; justify-content: flex-start; gap: 5px; padding: 0 5px; }
  .sk.small .nm { font-size: 11px; }
  .sk.stack { justify-content: flex-start; gap: 1px; }
  .sk.stack .k { margin-top: auto; }
  .sk.run { border-top: 2px solid var(--run); }
  .sk.sel { background: var(--sel-bg); }
  .sk.off { opacity: .45; }
  .ko { margin: auto; font-size: 12px; }
  .num { font-size: 8px; color: var(--dim); line-height: 1.1; }
  .nm { font-size: 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; line-height: 1.1; }
  .k { font-size: 9px; color: #c9b36a; text-align: center; line-height: 1.1; }
</style>
