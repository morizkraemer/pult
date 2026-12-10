<script lang="ts">
  // MA3 "Select Speed Master" pop-up as an inline grid: None plus the 16
  // speed masters (Master 3.1-3.16), each with where it sits and its speed.
  import { engine } from '../lib/engine.svelte';
  import { SPEED_MASTERS, speedMasterExecs, speedMasterText } from '../lib/executors';

  let { value, none, onPick }: { value: number | null | undefined; none: string; onPick: (n: number | null) => void } = $props();
  const masters = Array.from({ length: SPEED_MASTERS }, (_, i) => i + 1);
</script>

<div class="pick" role="listbox" aria-label="Speed master">
  <button type="button" role="option" class="tile" class:sel={value == null} aria-selected={value == null} onclick={() => onPick(null)}>
    <span class="l">None</span><span class="n">{none}</span>
  </button>
  {#each masters as n}
    {@const at = speedMasterExecs(engine.show, n)}
    <button type="button" role="option" class="tile" class:sel={value === n} class:idle={!at.length} aria-selected={value === n} onclick={() => onPick(n)}>
      <span class="l">Speed 3.{n}</span>
      <span class="n">{at.length ? `Exec ${at[0].page}.${at[0].slot}` : 'no executor'} · {speedMasterText(engine.snap, n)}</span>
    </button>
  {/each}
</div>

<style>
  .pick { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 2px; }
  .tile { height: 44px; }
  .n { font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 10px; }
  .idle .l { color: #8a8a8a; }
</style>
