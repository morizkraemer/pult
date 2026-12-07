<script lang="ts">
  // On-screen command keys (lib/commandKeys.ts, shared with controllers).
  import { COMMAND_KEYS as keys, type CommandKey as Key, type Mode } from '../lib/commandKeys';
  import { engine } from '../lib/engine.svelte';
  // Blind, Prvw, Highlt and Freeze light up while their mode is on.
  const on = (m?: Mode) => !!m && !!engine.snap?.state[m];

  // Keys act when pressed, like console keys; click only for the keyboard
  // (Enter or Space on a focused key, detail 0).
  function press(e: PointerEvent, k: Key) {
    if (e.button !== 0) return;
    e.preventDefault(); // keep focus where it is (the command line)
    k.act();
  }
</script>

<div class="keys">
  {#each keys as k}
    <button type="button" class="k {k.kind ?? ''}" class:lit={on(k.mode)} class:wide={k.l === 'Please'}
      onpointerdown={(e) => press(e, k)} onclick={(e) => { if (e.detail === 0) k.act(); }}>{k.l}</button>
  {/each}
</div>

<style>
  .keys { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .k { height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0; touch-action: none; }
  .k:active { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .lit { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .go { border-color: var(--sel); color: var(--sel); }
  .wide { grid-column: span 5; }
</style>
