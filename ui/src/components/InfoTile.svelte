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
  let { x, page, kind }: { x: ExecView; page: number; kind?: 'fader' | 'knob' | 'key' } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty');
  const selected = $derived(e != null && ui.selectedExecutor === e.id);
  const mode = $derived(modeFor(engine.show, x));
  const words = $derived(`Executor ${e?.fixed ? e.page : page}.${x.slot}`);
  let w = $state(0), h = $state(0);
  // Prototype (localStorage pult.labelProto = 'v2'): two compact rows down to 30 px, one row only below.
  const proto = typeof localStorage !== 'undefined' && localStorage.getItem('pult.labelProto') === 'v2';
  const short = $derived(h > 0 && h < (proto ? 30 : 44));
  const compact = $derived(proto && h > 0 && h < 44);
  const wide = $derived(w >= 260 && mode !== 'name');
  const tap = displayTap(() => e, () => words);
</script>

<button type="button" class="it" class:wide class:off={!on} class:run={x.running} class:sel={selected} class:short class:compact
  bind:clientWidth={w} bind:clientHeight={h} onclick={tap.click}
  onpointerdown={tap.down} onpointerup={tap.up} onpointerleave={tap.up} onpointercancel={tap.up}
  use:holdAction={e && rights.canProgram && !holdsTap(engine.show, e) ? () => openExecutor(e.id) : null}
  oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  <div class="l">
    <ExecLabel {x} {page} one={short} {compact} {proto} {kind} />
    {#if !short && mode !== 'name' && !wide && h >= 70}<ExecBody {x} {mode} small />{/if}
  </div>
  {#if wide && !short}<div class="r"><ExecBody {x} {mode} small={h < 70} /></div>{/if}
</button>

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
  .short .l { justify-content: center; }
  .compact { padding: 2px 6px; }
  .compact .l { justify-content: center; }
</style>
