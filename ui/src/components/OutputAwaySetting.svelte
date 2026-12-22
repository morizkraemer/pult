<script lang="ts">
  // Output configuration, first block: when output goes off by itself, and
  // the switch by hand. Kept on this pultd, not in the show; acts at once.
  import { outputAway, AWAY_CHOICES } from '../lib/outputAway.svelte';
</script>

<div class="head"><b>Output</b><span class="dim">Art-Net and sACN together; kept on this machine, not in the show</span></div>
<div class="row">
  <span class="l">Turn off when no Pult screen is in the foreground for</span>
  <div class="ch">
    {#each AWAY_CHOICES as m}
      <button type="button" class="tile c" class:sel={outputAway.after === m} onclick={() => outputAway.setAfter(m)}>{m === null ? 'Never' : `${m} min`}</button>
    {/each}
  </div>
  {#if outputAway.on}
    <button type="button" class="tile c now" onclick={() => outputAway.turnOff()}>Turn off now</button>
  {:else}
    <button type="button" class="tile c now on" onclick={() => outputAway.ask()}>Turn on …</button>
  {/if}
</div>

<style>
  .head { display: flex; gap: 10px; align-items: baseline; padding: 8px 8px 4px; font-size: 11px; }
  .head b { color: #d6d6d6; font-size: 12px; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; padding: 0 8px 6px; font-size: 12px; }
  .ch { display: flex; flex-wrap: wrap; gap: 2px; }
  .ch .tile { height: 44px; width: 68px; }
  .now { height: 44px; padding: 0 14px; margin-left: auto; color: #e06c6c; }
  .now.on { color: #8fdc8f; border-color: #3e7d3e; }
</style>
