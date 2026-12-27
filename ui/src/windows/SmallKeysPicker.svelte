<script lang="ts">
  // Command keys window settings: the full keypad or only chosen keys (lib/smallKeys).
  // Same places as the Keys pop-up, so a key is found where it always is.
  import { screens } from '../lib/screen.svelte';
  import { placeResized, type WindowSpec } from '../lib/layout';
  import { LONG, POPUP_PAD, POPUP_PAGES } from '../lib/keysPopup.svelte';
  import { DIGITS, KEYPAD_MIN, ownMode, pickedKeys, toggleKeys } from '../lib/smallKeys';

  let { win }: { win: WindowSpec } = $props();
  const own = $derived(ownMode(win.settings));
  const picked = $derived(pickedKeys(win.settings));
  const set = (keys: string) => screens.setWindowSettings(win.id, { keys });
  /** Back to the full keypad: a window made small for a few keys grows to where it fits, if there is room. */
  function full() {
    screens.setWindowSettings(win.id, { mode: 'full' });
    const s = screens.screen;
    screens.moveWindow(win.id, placeResized(win, Math.max(win.w, KEYPAD_MIN.w), Math.max(win.h, KEYPAD_MIN.h), s.grid, s.windows.filter((w) => w.id !== win.id), { w: win.w, h: win.h }));
  }
  const allDigits = $derived(DIGITS.every((l) => picked.includes(l)));
</script>

{#snippet key(l: string, cls = '')}
  <button type="button" class="k {cls}" class:on={picked.includes(l)} aria-pressed={picked.includes(l)} onclick={() => set(toggleKeys(picked, [l]))}>{LONG[l] ?? l}</button>
{/snippet}

<div class="head">
  <span class="k0">Shows</span>
  <button type="button" class="q" class:on={!own} onclick={full}>Full keypad</button>
  <button type="button" class="q" class:on={own} onclick={() => screens.setWindowSettings(win.id, { mode: 'own' })}>Chosen keys</button>
</div>
{#if own}
<div class="head">
  <span class="k0">Keys<small>{picked.length} chosen. Tap a key to show or hide it.</small></span>
  <button type="button" class="q" class:on={allDigits} onclick={() => set(toggleKeys(picked, DIGITS))}>Numbers 0–9</button>
</div>
<div class="cols">
  <div class="side">
    {#each [...POPUP_PAGES.keys, ...POPUP_PAGES.options] as s (s.name)}
      <div class="g" aria-label={s.name}>{#each s.keys as l}{@render key(l)}{/each}</div>
    {/each}
  </div>
  <div class="side">
    <div class="g">{#each POPUP_PAD as l}{@render key(l, l === 'Please' ? 'wide' : DIGITS.includes(l) ? 'num' : '')}{/each}</div>
  </div>
</div>
{/if}

<style>
  .head { display: flex; align-items: center; gap: 4px; min-height: 48px; padding: 4px 12px; }
  .k0 { flex: 1; color: #d0d0d0; }
  .k0 small { display: block; margin-top: 2px; font-size: 11px; color: var(--dim); }
  .q { height: 40px; padding: 0 12px; background: #1f1f1f; border: 1px solid #363636; border-radius: 2px; color: #d6d6d6; }
  .cols { display: flex; gap: 12px; padding: 4px 12px 12px; border-bottom: 1px solid #242424; }
  .side { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 8px; }
  .g { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); grid-auto-rows: 36px; gap: 2px; }
  .k { min-width: 0; padding: 0; background: #1b1b1b; border: 1px solid #333; border-radius: 2px; color: #a8a8a8; font-size: 12px; white-space: nowrap; }
  .num { font-family: var(--mono); font-size: 15px; }
  .wide { grid-column: span 5; }
  .k.on, .q.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
</style>
