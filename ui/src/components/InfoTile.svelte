<script lang="ts">
  // Display only (Playbacks / playback bar setting): an executor as a
  // label, no keys or knobs, so all of the tile shows what the executor's
  // Display mode asks for. Wide tiles put the name on the left and the cue
  // stack / next cue / value on the right. Tap does its Display tap function
  // (Select by default) or completes a typed command, hold or right-click opens its settings.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { modeFor } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  import { holdAction } from '../lib/swipey.svelte';
  import { executorMenu, openExecutor } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
  import ExecBody from './ExecBody.svelte';
  import ExecLabel from './ExecLabel.svelte';
  import { displayTap, holdsTap } from '../lib/execTap';
  // map: the executor's controls in console order (SurfaceView), drawn
  // bottom-right as a read-only legend when the tile has room for every line.
  let { x, page, kind, map = [] }: { x: ExecView; page: number; kind?: 'fader' | 'knob' | 'key'; map?: { kind: 'fader' | 'knob' | 'key'; text: string }[] } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty');
  const selected = $derived(e != null && ui.selectedExecutor === e.id);
  const mode = $derived(modeFor(engine.show, x));
  const words = $derived(`Executor ${e?.fixed ? e.page : page}.${x.slot}`);
  let w = $state(0), h = $state(0);
  const short = $derived(h > 0 && h < 38);
  const wide = $derived(w >= 260 && mode !== 'name');
  // Room: label (36) + padding, the body's smallest (20) if it shows one, 15 px a line.
  const showMap = $derived(map.length > 0 && !short && h >= 70 && h - 44 - (mode !== 'name' && !wide ? 20 : 0) >= map.length * 15);
  const tap = displayTap(() => e, () => words);
</script>

<button type="button" class="it" class:wide class:off={!on} class:run={x.running} class:sel={selected} class:short
  bind:clientWidth={w} bind:clientHeight={h} onclick={tap.click}
  onpointerdown={tap.down} onpointerup={tap.up} onpointerleave={tap.up} onpointercancel={tap.up}
  use:holdAction={e && rights.canProgram && !holdsTap(engine.show, e) ? () => openExecutor(e.id) : null}
  oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  <div class="l">
    <ExecLabel {x} {page} one={short} kind={showMap ? undefined : kind} />
    {#if !short && mode !== 'name' && !wide && h >= 70}<div class="bd"><ExecBody {x} {mode} small /></div>{/if}
    {#if showMap}
      <div class="map" aria-label="Controls">
        {#each map as c, i (i)}
          <div class="ml"><span class="mt" class:k={c.kind === 'key'}>{c.text}</span>{@render icon(c.kind)}</div>
        {/each}
      </div>
    {/if}
  </div>
  {#if wide && !short}<div class="r"><ExecBody {x} {mode} small={h < 70} /></div>{/if}
</button>

{#snippet icon(k: 'fader' | 'knob' | 'key')}
  <svg class="mi" viewBox="0 0 10 12" aria-hidden="true">
    {#if k === 'fader'}<rect x="4" y="0.5" width="2" height="11" rx="1" class="ft" /><rect x="1" y="5" width="8" height="3" rx="1" class="fc" />
    {:else if k === 'knob'}<path d="M2.2 9.3 A4 4 0 1 1 7.8 9.3" class="st" />
    {:else}<rect x="1" y="2" width="8" height="8" rx="1.5" class="st" />{/if}
  </svg>
{/snippet}

<style>
  .it { flex: 1; width: 100%; height: 100%; min-width: 0; min-height: 0; display: flex; gap: 8px; text-align: left; padding: 4px 6px; background: #1b1b1b;
    border: 1px solid var(--tile-line); border-radius: 2px; color: #e0e0e0; overflow: hidden; align-items: stretch; }
  .it.run { border-top: 2px solid var(--run); }
  .it.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .it.off { opacity: .45; }
  .l { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; overflow: hidden; }
  .wide .l { flex: 0 1 45%; }
  .r { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; border-left: 1px solid #2a2a2a; padding-left: 8px; }
  .short { align-items: center; padding: 2px 6px; }
  .bd { flex: 1 1 auto; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  /* Control map: one line per control, console order, text right-aligned, symbols in one column on the right. */
  .map { margin-top: auto; flex: none; display: flex; flex-direction: column; align-items: flex-end; }
  .ml { height: 15px; display: flex; align-items: center; gap: 6px; max-width: 100%; }
  .mt { font-size: 10px; color: #a0a0a0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .mt.k { color: #c9b36a; }
  .mi { flex: none; width: 10px; height: 12px; }
  .mi .ft { fill: #5c5c5c; } .mi .fc { fill: #9a9a9a; }
  .mi .st { fill: none; stroke: #8a8a8a; stroke-width: 1.4; stroke-linecap: round; }
  /* Two-row label from 38 px: tighter padding so it fits. */
  .it:not(.short) { padding-block: 2px; }
  .short .l { justify-content: center; }
</style>
