<script lang="ts">
  // DMX output window: the output switch as a big key for a staff view.
  // S (1-2 cells): coloured state tile. M: key with state and hint.
  // L: key plus what is sent (routes). Tap always asks first.
  import { output } from '../lib/output.svelte';
  import { engine } from '../lib/engine.svelte';
  const on = $derived(output.on);
  const o = $derived(engine.show?.output);
  // `enabled` is left out of the JSON when true.
  const count = (rs: { enabled?: boolean }[] | undefined) => (rs ?? []).filter((r) => r.enabled !== false).length;
  const uni = (n: number) => `${n} universe${n === 1 ? '' : 's'}`;
  const routes = $derived(o ? [
    o.artnet_enabled !== false && count(o.artnet) ? `Art-Net ${uni(count(o.artnet))}` : '',
    o.sacn_enabled !== false && count(o.sacn) ? `sACN ${uni(count(o.sacn))}` : '',
  ].filter(Boolean).join(' · ') || 'no output routes' : '');
</script>

<div class="box">
  <button type="button" class="key" class:off={!on} class:unknown={!output.known} onclick={() => output.ask()}>
    <span class="lbl">DMX output</span>
    <span class="st">{on ? 'ON' : 'OFF'}</span>
    <span class="hint">{on ? 'Pult has the stage · tap to switch off' : 'Nothing is sent · tap to switch on'}</span>
    <span class="routes">{routes}</span>
  </button>
</div>

<style>
  .box { height: 100%; container-type: size; padding: 4px; box-sizing: border-box; }
  .key { width: 100%; height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
    border-radius: 3px; border: 1px solid var(--run-line); background: #13261a; color: var(--run); padding: 2px; overflow: hidden; }
  .key.off { border: 2px solid #c44; background: #6e1717; color: #fff; }
  .key.unknown { opacity: .5; }
  .lbl { font-size: clamp(9px, min(9cqw, 18cqh), 16px); color: inherit; opacity: .85; white-space: nowrap; }
  .st { font-size: clamp(14px, min(26cqw, 42cqh), 72px); font-weight: 800; line-height: 1; letter-spacing: .04em; }
  .hint, .routes { font-size: clamp(9px, min(4.5cqw, 9cqh), 14px); opacity: .8; white-space: nowrap; }
  .routes { opacity: .55; }
  /* Small: state only. */
  @container (max-height: 70px) { .hint, .routes { display: none; } }
  @container (max-width: 100px) { .lbl { display: none; } }
  @container (max-height: 140px) { .routes { display: none; } }
  @container (max-width: 240px) { .hint, .routes { display: none; } }
</style>
