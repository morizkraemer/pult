<script lang="ts">
  // Asks before the DMX output switch changes: switching on while another
  // desk sends gives two desks fighting over the lights.
  import { output } from '../lib/output.svelte';
  const on = $derived(output.on);
  function key(e: KeyboardEvent) {
    if (!output.asking) return;
    if (e.key === 'Escape') { e.preventDefault(); output.cancel(); }
  }
</script>

<svelte:window onkeydown={key} />
{#if output.asking}
  <div class="veil" role="presentation" onclick={() => output.cancel()}></div>
  <div class="pop" class:off={on} role="dialog" aria-label="DMX output">
    <div class="ph">DMX output is <span class={on ? 'pb' : 'err'}>{on ? 'ON' : 'OFF'}</span></div>
    <div class="body">
      {#if on}
        <p class="big">Turn Pult's DMX output <b class="err">OFF</b>?</p>
        <p class="dim">Pult stops sending Art-Net and sACN. The lights hold their last look or go to the other desk. Cues and the programmer keep running inside Pult.</p>
      {:else}
        <p class="big">Turn Pult's DMX output <b class="pb">ON</b>?</p>
        <p class="warn">Only one desk may send at a time. Switch the other desk (dot2) off first.</p>
      {/if}
    </div>
    <div class="keys">
      <button type="button" class="k cancel" onclick={() => output.cancel()}>Cancel</button>
      <button type="button" class="k go" class:turnoff={on} onclick={() => output.set(!on)}>{on ? 'Turn output OFF' : 'Turn output ON'}</button>
    </div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 40; background: rgba(0, 0, 0, .55); }
  .pop { position: fixed; z-index: 41; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(520px, 94vw);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; }
  .ph { height: 40px; display: flex; align-items: center; gap: 6px; padding: 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; font-size: 13px; }
  .body { padding: 18px 16px 6px; }
  .big { font-size: 20px; margin: 0 0 10px; color: var(--bright); }
  .dim, .warn { font-size: 13px; line-height: 1.45; margin: 0 0 8px; }
  .warn { color: var(--sel); }
  .keys { display: flex; gap: 8px; padding: 12px 16px 16px; }
  .k { flex: 1; height: 56px; font-size: 15px; font-weight: 600; border-radius: 2px; border: 1px solid #3a3a3a; background: #222; color: #d6d6d6; }
  .k.go { background: #173a1c; border-color: #3f7f47; color: #bfe8c3; }
  .k.go.turnoff { background: #4a1717; border-color: #a33; color: #ffd0d0; }
</style>
