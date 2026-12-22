<script lang="ts">
  // "Output is off" card over every screen, in the look of the screen lock.
  // Nothing behind it can be touched until somebody chooses: turn output on,
  // or keep it off and work without output (header shows OUTPUT OFF).
  import { outputAway } from '../lib/outputAway.svelte';
  import { lock } from '../lib/lock.svelte';

  const time = $derived(outputAway.offAt?.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }));
  $effect(() => {
    // The console behind the card gets no keys; F9 / Pause still lock.
    const k = (e: KeyboardEvent) => {
      if (!outputAway.asking || lock.screens || ['F9', 'Pause', 'Tab', 'Enter', ' '].includes(e.key)) return;
      e.preventDefault(); e.stopImmediatePropagation();
    };
    addEventListener('keydown', k, true);
    return () => removeEventListener('keydown', k, true);
  });
</script>

{#if outputAway.asking}
  <div class="off" role="dialog" aria-label="Output is off">
    <div class="card">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.5v8" /><path d="M7 6.6a7.5 7.5 0 1 0 10 0" /></svg>
      <b>Output is off</b>
      <span class="why">{outputAway.byAway ? `No Pult screen in the foreground for ${outputAway.after} min` : 'Turned off by hand'}{time ? ` · off since ${time}` : ''}</span>
      <p>Pult sends no Art-Net and no sACN. Another console may be running the lights, so check before you turn it on.</p>
      <div class="keys">
        <button type="button" onclick={() => outputAway.keepOff()}><b>Keep off</b><small>Work without output</small></button>
        <button type="button" class="go" onclick={() => outputAway.turnOn()}><b>Turn output on</b><small>Art-Net and sACN</small></button>
      </div>
    </div>
  </div>
{/if}

<style>
  /* Under the screen lock (2000): a locked screen has to be unlocked first. */
  .off { position: fixed; inset: 0; z-index: 1990; background: rgba(0, 0, 0, .55); display: flex; align-items: center; justify-content: center;
    touch-action: none; user-select: none; -webkit-user-select: none; }
  .card { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 22px 24px 20px; width: min(460px, 94vw); background: rgba(23, 23, 23, .95);
    border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); text-align: center; }
  svg { width: 40px; height: 40px; fill: none; stroke: #e06c6c; stroke-width: 1.6; stroke-linecap: round; margin-bottom: 4px; }
  .card > b { font-size: 22px; color: #e6e6e6; font-weight: 600; }
  .why { font-size: 13px; color: var(--sel); }
  p { font-size: 13px; line-height: 1.45; color: #a8a8a8; margin: 6px 0 12px; max-width: 46ch; }
  .keys { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; width: 100%; }
  .keys button { min-height: 64px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px;
    background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .keys b { font-size: 15px; font-weight: 600; }
  .keys small { font-size: 11px; color: var(--dim); }
  .keys .go { border-color: #3e7d3e; background: #1b2e1b; }
  .keys .go b { color: #8fdc8f; }
</style>
