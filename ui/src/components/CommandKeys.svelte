<script lang="ts">
  // On-screen command keys (lib/commandKeys.ts, shared with controllers).
  import { COMMAND_KEYS as keys, HOLD_MS, type CommandKey as Key, type Mode } from '../lib/commandKeys';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { controller } from '../lib/controller.svelte';
  import { keyLight } from '../lib/keyLights';
  // Keys light as on a controller (lib/keyLights.ts): Clear with something
  // to clear, the command being typed, Please blinking, modes while on.
  const ls = $derived(controller.lightState);
  const light = (l: string) => keyLight(l, ls);

  // Keys act when pressed, like console keys; click only for the keyboard
  // (Enter or Space on a focused key, detail 0).
  // fill: in a window the keys share its height instead of scrolling (MA3 scrolls lists, not keypads).
  let { fill = false }: { fill?: boolean } = $props();
  // Too short for every row at 28 px: two pages, commands and the number pad, behind tabs.
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  let rawW = $state(0);
  const narrow = $derived(rawW > 0 && layoutPx(winCells, rawW, 0).w <= 340);
  const split = $derived(fill && H > 0 && H < Math.ceil(keys.length / 5) * 28 + 40);
  const numAt = keys.findIndex((k) => k.l === '7');
  let pg = $state<'cmd' | 'num'>('cmd');
  const shown = $derived(!split ? keys : pg === 'cmd' ? keys.slice(0, numAt) : keys.slice(numAt));

  // Short names for a narrow keypad (board 15C), MA3-style abbreviations.
  const SHORT: Record<string, string> = {
    Fixture: 'Fixt', Group: 'Grp', Preset: 'Prst', Macro: 'Mcr', Sequ: 'Seq', Update: 'Upd', Delete: 'Del', Label: 'Lbl',
    Assign: 'Asgn', Highlt: 'Hlt', Freeze: 'Frz', '/Remove': '/Rem', '/CueOnly': '/CueO', Release: 'Rel', Invert: 'Inv',
    Unblock: 'Unbl', Stomp: 'Stmp', '/Filter': '/Filt', Pause: 'Pse', Clear: 'Clr', 'Feature +': 'Ft +', 'Feature -': 'Ft -',
  };

  // A key with a hold action (Store) runs it when held HOLD_MS.
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  function press(e: PointerEvent, k: Key) {
    if (e.button !== 0) return;
    e.preventDefault(); // keep focus where it is (the command line)
    k.act();
    clearTimeout(holdTimer);
    if (k.hold) holdTimer = setTimeout(() => k.hold?.(), HOLD_MS);
  }
  const release = () => clearTimeout(holdTimer);
</script>

<div class="box" class:fill class:split class:narrow bind:clientHeight={rawH} bind:clientWidth={rawW}>
{#if split}
  <div class="pgs" role="tablist">
    <button type="button" role="tab" class="pg" class:on={pg === 'cmd'} aria-selected={pg === 'cmd'} onclick={() => (pg = 'cmd')}>Commands</button>
    <button type="button" role="tab" class="pg" class:on={pg === 'num'} aria-selected={pg === 'num'} onclick={() => (pg = 'num')}>Numbers</button>
  </div>
{/if}
<div class="keys">
  {#each shown as k}
    <button type="button" class="k {k.kind ?? ''}" class:lit={light(k.l) === 'on'} class:blink={light(k.l) === 'blink'} class:held={controller.held.has(k.l)} class:wide={k.l === 'Please'} class:row={k.l === '7'}
      onpointerdown={(e) => press(e, k)} onpointerup={release} onpointerleave={release} onpointercancel={release} onclick={(e) => { if (e.detail === 0) k.act(); }}><span class="lg">{k.l}</span><span class="sh">{SHORT[k.l] ?? k.l}</span></button>
  {/each}
</div></div>

<style>
  .keys { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .k { height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0; touch-action: none; }
  .k:active, .k.held { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .lit { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .go { border-color: var(--sel-line); color: var(--sel); }
  .blink { animation: blink 0.5s steps(1) infinite alternate; }
  @keyframes blink { from { background: var(--sel-bg); color: var(--sel); } to { background: #1b1b1b; } }
  .wide { grid-column: span 5; }
  /* The number pad always starts a row of its own. */
  .row { grid-column-start: 1; }
  .box { contain: inline-size; }
  .box.fill { height: 100%; }
  .box.split { display: flex; flex-direction: column; }
  .split .keys { flex: 1; min-height: 0; height: auto; }
  .pgs { display: flex; gap: 2px; padding: 3px 3px 0; flex: none; }
  .pg { flex: 1; height: 26px; border: 1px solid var(--tile-line); background: #151515; color: var(--dim); font-size: 11px; border-radius: 2px; }
  .pg.on { color: var(--sel); border-color: #4a4a4a; background: #1c1c1c; }
  .fill .keys { height: 100%; box-sizing: border-box; grid-auto-rows: minmax(22px, 1fr); }
  .fill .k { height: auto; min-height: 0; }
  .sh { display: none; }
  /* Narrow window: short names, lower keys. */
  .narrow .lg { display: none; }
  .narrow .sh { display: inline; }
  .narrow .k { font-size: 11px; }
  .narrow:not(.fill) .k { height: 40px; }
  .narrow .num { font-size: 14px; }
</style>
