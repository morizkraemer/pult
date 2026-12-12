<script lang="ts">
  // MAtricks title bar keys (MA3): Active, and Grid / Layers / Shuffle show or hide those groups.
  import { mxp, mxViews } from '../lib/mxProto.svelte';
  let { win }: { win: { id: string } } = $props();
  const v = $derived(mxViews.of(win.id));
  const KEYS = [['grid', 'Grid'], ['layers', 'Layers'], ['shuffle', 'Shuffle']] as const;
</script>

<span class="mb" role="toolbar" tabindex="-1" onpointerdown={(e) => e.stopPropagation()}>
  <button type="button" class="k act" class:on={mxp.mx.active} aria-pressed={mxp.mx.active} onclick={() => (mxp.mx.active = !mxp.mx.active)}>Active</button>
  {#each KEYS as [k, n]}
    <button type="button" class="k" class:on={v[k]} aria-pressed={v[k]} onclick={() => mxViews.set(win.id, { [k]: !v[k] })}>{n}</button>
  {/each}
</span>

<style>
  .mb { display: flex; gap: 2px; margin-left: 10px; align-items: center; }
  .k { height: 22px; padding: 0 8px; font-size: 11px; background: #1b1b1b; border: 1px solid #333; color: var(--dim); border-radius: 2px; }
  .k.on { color: var(--sel); border-color: var(--sel-line); background: var(--sel-bg); }
  .act.on { color: var(--run); border-color: var(--run-line); background: #17241a; }
  .act:not(.on) { color: var(--warn); }
</style>
