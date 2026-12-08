<script lang="ts">
  // On-screen command keys (lib/commandKeys.ts, shared with controllers).
  import { COMMAND_KEYS as keys, type CommandKey as Key, type Mode } from '../lib/commandKeys';
  import { engine } from '../lib/engine.svelte';
  // Blind, Prvw, Highlt and Freeze light up while their mode is on.
  const on = (m?: Mode) => !!m && !!engine.snap?.state[m];

  // Keys act when pressed, like console keys; click only for the keyboard
  // (Enter or Space on a focused key, detail 0).
  // Short names for a narrow keypad (board 15C), MA3-style abbreviations.
  const SHORT: Record<string, string> = {
    Fixture: 'Fixt', Group: 'Grp', Preset: 'Prst', Phaser: 'Phsr', Sequ: 'Seq', Update: 'Upd', Delete: 'Del', Label: 'Lbl',
    Assign: 'Asgn', Highlt: 'Hlt', Freeze: 'Frz', '/Remove': '/Rem', '/CueOnly': '/CueO', Release: 'Rel', Invert: 'Inv',
    Unblock: 'Unbl', '/Filter': '/Filt', Pause: 'Pse', Clear: 'Clr', 'Feature +': 'Ft +', 'Feature -': 'Ft -',
  };

  function press(e: PointerEvent, k: Key) {
    if (e.button !== 0) return;
    e.preventDefault(); // keep focus where it is (the command line)
    k.act();
  }
</script>

<div class="box"><div class="keys">
  {#each keys as k}
    <button type="button" class="k {k.kind ?? ''}" class:lit={on(k.mode)} class:wide={k.l === 'Please'}
      onpointerdown={(e) => press(e, k)} onclick={(e) => { if (e.detail === 0) k.act(); }}><span class="lg">{k.l}</span><span class="sh">{SHORT[k.l] ?? k.l}</span></button>
  {/each}
</div></div>

<style>
  .keys { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .k { height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0; touch-action: none; }
  .k:active { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .lit { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .go { border-color: var(--sel); color: var(--sel); }
  .wide { grid-column: span 5; }
  .box { container-type: inline-size; }
  .sh { display: none; }
  /* Narrow window: short names, lower keys. */
  @container (max-width: 340px) {
    .lg { display: none; }
    .sh { display: inline; }
    .k { height: 40px; font-size: 11px; }
    .num { font-size: 14px; }
  }
</style>
