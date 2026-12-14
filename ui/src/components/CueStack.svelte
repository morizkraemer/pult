<script lang="ts">
  // An executor's cue stack (Display: Cue stack): the current cue
  // highlighted, the cues after it below, as many rows as fit.
  import { engine } from '../lib/engine.svelte';
  import { cueNum, cueStack } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  let { x, small = false }: { x: ExecView; small?: boolean } = $props();
  const rows = $derived(cueStack(engine.show, x));
</script>

<div class="cs" class:small>
  {#each rows as r (r.number)}
    <div class="row" class:cur={r.cur}><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span></div>
  {:else}
    <div class="row none">No cues</div>
  {/each}
</div>

<style>
  .cs { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 1px; }
  .row { flex: none; display: flex; gap: 5px; align-items: baseline; height: 14px; padding: 0 3px; font-size: 10px; color: #a8a8a8; white-space: nowrap; overflow: hidden; border-radius: 1px; }
  .row.cur { background: color-mix(in srgb, var(--run) 22%, transparent); color: #fff; }
  .n { flex: none; min-width: 16px; text-align: right; font-size: 9px; color: inherit; opacity: .8; }
  .t { overflow: hidden; text-overflow: ellipsis; }
  .none { color: #666; }
  .small .row { height: 12px; font-size: 9px; }
</style>
