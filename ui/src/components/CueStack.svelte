<script lang="ts">
  // An executor's cue stack (Display: Cue stack): the current cue
  // highlighted, the cues after it below, as many rows as fit. While an
  // X-Fade or Temp fader drives the fade, the cue it comes from is shown
  // with the current one and how far the fade has run.
  // PROTOTYPE: three looks for that fade, picked by localStorage 'xfLook'
  // (A fill, B from/to line, C two bars). Remove the unpicked ones.
  import { engine } from '../lib/engine.svelte';
  import { cueNum, cueStack } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  let { x, small = false }: { x: ExecView; small?: boolean } = $props();
  const rows = $derived(cueStack(engine.show, x));
  const look = (typeof localStorage !== 'undefined' && localStorage.getItem('xfLook')) || 'A';
  const pct = (p: number) => `${Math.round(p * 100)}%`;
  const from = $derived(rows.find((r) => r.from));
  const cur = $derived(rows.find((r) => r.progress != null));
</script>

<div class="cs" class:small>
  {#if look === 'B' && from && cur}
    <!-- B: one block for the fade: from → to, a bar with the fader's progress, then the rest of the stack. -->
    <div class="xf">
      <div class="ft"><span class="m n">{cueNum(from.number)}</span><span class="arr">→</span><span class="m n to">{cueNum(cur.number)}</span><span class="t">{cur.name}</span><span class="pc">{pct(cur.progress!)}</span></div>
      <div class="bar"><div class="fill" style:width={pct(cur.progress!)}></div></div>
    </div>
    {#each rows.filter((r) => !r.from && r.progress == null) as r (r.number)}
      <div class="row"><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span></div>
    {/each}
  {:else if look === 'C' && from && cur}
    <!-- C: like an A/B crossfader: the cue it leaves empties while the cue it goes to fills. -->
    {#each rows as r (r.number)}
      {#if r.from}
        <div class="row lv out" style:--p={pct(1 - cur.progress!)}><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span><span class="pc">{pct(1 - cur.progress!)}</span></div>
      {:else if r.progress != null}
        <div class="row lv in" style:--p={pct(r.progress)}><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span><span class="pc">{pct(r.progress)}</span></div>
      {:else}
        <div class="row"><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span></div>
      {/if}
    {/each}
  {:else}
    <!-- A (and every look when no fader drives the fade): the current row fills with the progress, the cue it comes from above. -->
    {#each rows as r (r.number)}
      <div class="row" class:cur={r.cur} class:from={r.from} class:fading={r.progress != null} style:--p={r.progress != null ? pct(r.progress) : null}><span class="m n">{cueNum(r.number)}</span><span class="t">{r.name}</span>{#if r.progress != null}<span class="pc">{pct(r.progress)}</span>{/if}</div>
    {:else}
      <div class="row none">No cues</div>
    {/each}
  {/if}
</div>

<style>
  .cs { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 1px; }
  .row { flex: none; display: flex; gap: 5px; align-items: baseline; height: 14px; padding: 0 3px; font-size: 10px; color: #a8a8a8; white-space: nowrap; overflow: hidden; border-radius: 1px; }
  .row.cur { background: color-mix(in srgb, var(--run) 22%, transparent); color: #fff; }
  .row.from { color: #8a8a8a; }
  .row.cur.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 50%, transparent) var(--p), color-mix(in srgb, var(--run) 10%, transparent) var(--p)); }
  .row.lv { color: #fff; }
  .row.lv.in { background: linear-gradient(to right, color-mix(in srgb, var(--run) 50%, transparent) var(--p), #2a2a2a var(--p)); }
  .row.lv.out { color: #d0d0d0; background: linear-gradient(to right, #6a6a6a var(--p), #2a2a2a var(--p)); }
  .pc { margin-left: auto; flex: none; font-size: 9px; color: #fff; font-variant-numeric: tabular-nums; }
  .n { flex: none; min-width: 16px; text-align: right; font-size: 9px; color: inherit; opacity: .8; }
  .t { overflow: hidden; text-overflow: ellipsis; }
  .none { color: #666; }
  .xf { flex: none; display: flex; flex-direction: column; gap: 2px; padding: 1px 3px 3px; margin-bottom: 1px; background: color-mix(in srgb, var(--run) 14%, transparent); border-radius: 1px; }
  .ft { display: flex; gap: 4px; align-items: baseline; font-size: 10px; color: #fff; white-space: nowrap; overflow: hidden; }
  .ft .n { min-width: 0; font-size: 10px; opacity: 1; color: #9a9a9a; }
  .ft .n.to { color: #fff; font-weight: 600; }
  .arr { color: var(--run); font-size: 10px; }
  .bar { height: 4px; background: #2a2a2a; border-radius: 2px; overflow: hidden; }
  .fill { height: 100%; background: var(--run); }
  .small .row { height: 12px; font-size: 9px; }
</style>
