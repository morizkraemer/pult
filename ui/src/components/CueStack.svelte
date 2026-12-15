<script lang="ts">
  // An executor's cue stack (Display: Cue stack): the current cue
  // highlighted, the cues after it below, as many rows as fit. While an
  // X-Fade or Temp fader drives the fade, the cue it comes from sits dimmed
  // above and the current row fills with the fader's progress.
  import { engine } from '../lib/engine.svelte';
  import { cueNum, cueStack } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  let { x, small = false }: { x: ExecView; small?: boolean } = $props();
  const rows = $derived(cueStack(engine.show, x));
  const pct = (p: number) => `${Math.round(p * 100)}%`;
</script>

<div class="cs" class:small>
  {#each rows as r (r.number)}
    <div class="row" class:cur={r.cur} class:from={r.from} class:fading={r.progress != null} style:--p={r.progress != null ? pct(r.progress) : null}><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span>{#if r.progress != null}<span class="pc">{pct(r.progress)}</span>{/if}</div>
  {:else}
    <div class="row none">No cues</div>
  {/each}
</div>

<style>
  .cs { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 1px; }
  .row { flex: none; display: flex; gap: 5px; align-items: baseline; height: 14px; padding: 0 3px; font-size: 10px; color: #a8a8a8; white-space: nowrap; overflow: hidden; border-radius: 1px; }
  .row.cur { background: color-mix(in srgb, var(--run) 22%, transparent); color: #fff; }
  .row.from { color: #8a8a8a; }
  .row.cur.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 50%, transparent) var(--p), color-mix(in srgb, var(--run) 10%, transparent) var(--p)); }
  .pc { margin-left: auto; flex: none; font-size: 9px; color: #fff; font-variant-numeric: tabular-nums; }
  .n { flex: none; min-width: 16px; text-align: right; font-size: 9px; color: inherit; opacity: .8; }
  .t { overflow: hidden; text-overflow: ellipsis; }
  .none { color: #666; }
  .small .row { height: 12px; font-size: 9px; }
</style>
