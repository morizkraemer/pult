<script lang="ts">
  // On-screen command keys (lib/commandKeys.ts, shared with controllers).
  import { COMMAND_KEYS as keys, HOLD_MS, type CommandKey as Key, type Mode } from '../lib/commandKeys';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { controller } from '../lib/controller.svelte';
  import { keyLight } from '../lib/keyLights';
  import { keyName, placeKeys, SHORT } from '../lib/smallKeys';
  import { POPUP_PAGES } from '../lib/keysPopup.svelte';
  import CmdKey from './CmdKey.svelte';
  import Icon from './Icon.svelte';
  // Keys light as on a controller (lib/keyLights.ts): Clear with something
  // to clear, the command being typed, Please blinking, modes while on.
  const ls = $derived(controller.lightState);
  const light = (l: string) => keyLight(l, ls);

  // Keys act when pressed, like console keys; click only for the keyboard
  // (Enter or Space on a focused key, detail 0).
  // fill: in a window the keys share its height instead of scrolling (MA3 scrolls lists, not keypads).
  // picked: Chosen keys mode (window settings, lib/smallKeys): only these, at any size, no tabs. null = the full keypad.
  let { fill = false, picked = null }: { fill?: boolean; picked?: string[] | null } = $props();
  // Too short for every row at 28 px: pages behind tabs.
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  let rawW = $state(0);
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const narrow = $derived(rawW > 0 && W <= 340);
  const split = $derived(!picked && fill && H > 0 && H < Math.ceil(keys.length / 5) * 28 + 40);
  const own = $derived(picked && H > 0 && W > 0 ? placeKeys(picked, W - 6, H - 6) : null);
  const numAt = keys.findIndex((k) => k.l === '7');
  // Rows under 22 px on the Commands tab: the options (/Remove, Release, Up …) get a tab of
  // their own, as in the Keys pop-up, so no key is cut off.
  const three = $derived(split && (H - 36) / Math.ceil(numAt / 5) < 24);
  const isOption = (l: string) => POPUP_PAGES.options.some((s) => s.keys.includes(l));
  let pg = $state<'cmd' | 'opt' | 'num'>('cmd');
  const page = $derived(pg === 'opt' && !three ? 'cmd' : pg);
  const shown = $derived(!split ? keys : page === 'num' ? keys.slice(numAt)
    : keys.slice(0, numAt).filter((k) => !three || isOption(k.l) === (page === 'opt')));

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
{#if own}
  <div class="own" class:tiny={((W - 6) * own.key) / own.cols < 38} style="grid-template-columns: repeat({own.cols}, minmax(0, 1fr)); grid-template-rows: repeat({own.rows}, minmax(0, 1fr));">
    {#each own.keys as p (p.l)}
      <div class="at" style="grid-column: {p.x + 1} / span {p.w}; grid-row: {p.y + 1};"><CmdKey l={p.l} text={keyName(p.l, ((W - 6) * p.w) / own.cols)} /></div>
    {/each}
  </div>
{:else if picked}
  {#if !picked.length}<div class="none">No keys chosen: tap <Icon n="menu" /> to pick them</div>{/if}
{:else}
{#if split}
  <div class="pgs" role="tablist">
    {#each [['cmd', 'Commands'], ...(three ? [['opt', 'Options']] : []), ['num', 'Numbers']] as [id, label] (id)}
      <button type="button" role="tab" class="pg" class:on={page === id} aria-selected={page === id} onclick={() => (pg = id as typeof pg)}>{label}</button>
    {/each}
  </div>
{/if}
<div class="keys">
  {#each shown as k}
    <button type="button" class="k {k.kind ?? ''}" class:lit={light(k.l) === 'on'} class:blink={light(k.l) === 'blink'} class:held={controller.held.has(k.l)} class:wide={k.l === 'Please'} class:row={k.l === '7'}
      onpointerdown={(e) => press(e, k)} onpointerup={release} onpointerleave={release} onpointercancel={release} onclick={(e) => { if (e.detail === 0) k.act(); }}><span class="lg">{k.l}</span><span class="sh">{SHORT[k.l] ?? k.l}</span></button>
  {/each}
</div>
{/if}</div>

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
  /* Picked keys: 2 px between keys (1 px each side), as on the full keypad. */
  .own { height: 100%; box-sizing: border-box; display: grid; padding: 2px; }
  .none { padding: 12px; color: var(--dim); font-size: 12px; }
  .tiny :global(.k) { font-size: 9px; }
  .at { min-width: 0; min-height: 0; padding: 1px; display: grid; }
  .pgs { display: flex; gap: 2px; padding: 3px 3px 0; flex: none; }
  .pg { flex: 1; height: 26px; border: 1px solid var(--tile-line); background: #151515; color: var(--dim); font-size: 11px; border-radius: 2px; }
  .pg.on { color: var(--sel); border-color: #4a4a4a; background: #1c1c1c; }
  .fill .keys { height: 100%; box-sizing: border-box; grid-auto-rows: minmax(0, 1fr); }
  .fill .k { height: auto; min-height: 0; }
  .sh { display: none; }
  /* Narrow window: short names, lower keys. */
  .narrow .lg { display: none; }
  .narrow .sh { display: inline; }
  .narrow .k { font-size: 11px; }
  .narrow:not(.fill) .k { height: 40px; }
  .narrow .num { font-size: 14px; }
</style>
