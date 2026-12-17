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
  import ExecLabel from './ExecLabel.svelte';
  import { modeFor } from '../lib/execDisplay';

  // key: which of the executor's keys (a strip key row plays key n of the strip executor; own executors key 1).
  // keyOnly: just the key's function, as the keys in a Playbacks strip.
  let { x, page, small = false, key = 0, keyOnly = false }: { x: ExecView; page: number; small?: boolean; key?: number; keyOnly?: boolean } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty');
  let pressed = $state(false);
  const mode = $derived(modeFor(engine.show, x));
  const stack = $derived(mode !== 'name');
  // Short tiles (labels rows, short bars): one-row label, no key line; the
  // cue stack / value only when there is room under the label and key line.
  let h = $state(0), kw = $state(0);
  const one = $derived(small || (h > 0 && h < 38));
  // Two-row label from 38 px; the key line under it from 50 px.
  const keyLine = $derived(!one && !(h > 0 && h < 50));
  const body = $derived(stack && !one && h >= 80);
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

<button type="button" class="sk" bind:clientHeight={h} bind:clientWidth={kw} class:stack={body} class:small={one} class:off={!on} class:run={x.running} class:sel={pressed}
  onpointerdown={down} onpointerup={up} onpointerleave={up} onpointercancel={up} oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  {#if keyOnly}<span class="ko">{on ? keyLabel(execKeys(e)[key]) : ''}</span>
  {:else}
    <ExecLabel {x} {page} level={false} {one} />
    {#if body}<div class="bd"><ExecBody {x} {mode} small /></div>{/if}
    {#if !keyLine && on && !small && kw >= 110 && one}<span class="m k1">{keyLabel(execKeys(e)[key])}</span>{/if}
    {#if keyLine}<span class="m k">{on ? keyLabel(execKeys(e)[key]) : ''}</span>{/if}
  {/if}
</button>

<style>
  .sk { flex: none; height: auto; min-height: 40px; max-height: 100%; min-width: 0; display: flex; flex-direction: column; align-items: stretch; justify-content: space-between; text-align: left;
    background: #1d1d1d; border: 1px solid var(--tile-line); border-radius: 2px; padding: 1px 4px 2px; color: #ddd; touch-action: none; overflow: hidden; }
  .sk.small { min-height: 0; flex-direction: row; align-items: center; justify-content: flex-start; gap: 5px; padding: 0 5px; }
  .sk.stack { justify-content: flex-start; gap: 1px; }
  .sk.small > :global(.el) { flex: 1 1 auto; min-width: 0; }
  .sk.stack .k { margin-top: auto; }
  .bd { flex: 1 1 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  .k { flex: none; }
  /* One row: the key's function at the end, small. */
  .k1 { flex: none; font-size: 9px; color: #c9b36a; }
  .sk.run { border-top: 2px solid var(--run); }
  .sk.sel { background: var(--sel-bg); }
  .sk.off { opacity: .45; }
  .ko { margin: auto; font-size: 12px; }
  .k { font-size: 9px; color: #c9b36a; text-align: center; line-height: 1.1; }
</style>
