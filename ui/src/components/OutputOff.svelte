<script lang="ts">
  // "Output is off" card over every screen, in the look of the screen lock.
  // Nothing behind it can be touched until somebody chooses: turn output on,
  // or keep it off and work without output (header shows OUTPUT OFF).
  import { outputAway } from '../lib/outputAway.svelte';
  import LockOverlay from './LockOverlay.svelte';
  import { lock } from '../lib/lock.svelte';

  const time = $derived(outputAway.offAt?.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }));
  const why = $derived(outputAway.offBy === 'away' ? 'No Pult screen in the foreground' : outputAway.offBy === 'hand' ? 'Turned off by hand' : 'The station settings could not be read');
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
  <LockOverlay icon="output" title="Output is off" subtitle={[why, time && `off since ${time}`].filter(Boolean).join(' · ')}>
    <div class="body">
      <p>Pult sends no Art-Net and no sACN. Another console may be running the lights, so check before you turn it on.</p>
      <div class="keys">
        <button type="button" onclick={() => outputAway.keepOff()}><b>Keep off</b><small>Work without output</small></button>
        <button type="button" class="go" onclick={() => outputAway.turnOn()}><b>Turn output on</b><small>Art-Net and sACN</small></button>
      </div>
    </div>
  </LockOverlay>
{/if}

<style>
  .body { width: min(440px, calc(92vw - 62px)); }
  p { font-size: 13px; line-height: 1.45; color: #a8a8a8; margin: 0 0 14px; }
  .keys { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; width: 100%; }
  .keys button { min-height: 64px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px;
    background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .keys b { font-size: 15px; font-weight: 600; }
  .keys small { font-size: 11px; color: var(--dim); }
  .keys .go { border-color: #3e7d3e; background: #1b2e1b; }
  .keys .go b { color: #8fdc8f; }
</style>
