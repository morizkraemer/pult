<script lang="ts">
  // Add window dialog: tabs as on MA3 (see PICKER), an icon and a big name per window, sections side by side.
  import { scrollbar } from '../lib/scrollbar';
  import { screens } from '../lib/screen.svelte';
  import { placeResized, type Rect } from '../lib/layout';
  import { PICKER, PICK_TABS, pickAll, pickColumns, pickLabel, windowDef, type PickEntry, type PickTab } from '../windows/registry';
  import { windowAccent, windowIcon } from '../lib/windowIcons';
  import Icon from './Icon.svelte';

  let { rect }: { rect: Rect } = $props();
  const g = $derived(screens.screen.grid);
  const close = () => (screens.popup = null);
  let tab = $state<PickTab>('Common');
  let find = $state('');

  // A window drawn smaller than its minimum grows to it where there is room
  // (a 3 × 2 phaser editor is unusable); the drawn size is the floor.
  function add(e: PickEntry) {
    const min = windowDef(e.type)?.min ?? { w: 1, h: 1 };
    const s = screens.screen;
    const r = rect.w >= min.w && rect.h >= min.h && rect.w * rect.h >= (min.cells ?? 1) ? rect
      : placeResized(rect, Math.max(rect.w, min.w), Math.max(rect.h, min.h), s.grid, s.windows, { w: rect.w, h: rect.h, cells: min.cells });
    screens.addWindow(e.type, r, e.settings);
  }
  const hit = (e: PickEntry) => { const q = find.trim().toLowerCase(); return !q || pickLabel(e).toLowerCase().includes(q) || (e.ma3 ?? '').toLowerCase().includes(q); };
  const secs = $derived(tab === 'All' ? [{ name: undefined, items: pickAll().filter(hit) }] : PICKER[tab]);
  const color = (e: PickEntry) => windowDef(e.type)?.color;

  // Each section is its own column (or several), read downwards. All: four columns, so it fits without scrolling.
  const cols = $derived(tab === 'All' ? 4 : 3);
  const spans = $derived(pickColumns(secs, cols));
  // The tab's longest column; the Filter doesn't change it, so tiles stay put in size.
  const rows = $derived(tab === 'All' ? Math.ceil(pickAll().length / cols) : Math.max(...secs.map((s, i) => Math.ceil(s.items.length / spans[i]))));
  const named = $derived(secs.some((s) => s.name));
</script>

<!-- Beside the drawn rectangle, not over it: on the side with more free columns. -->
<div class="pop" class:right={rect.x < g.cols - rect.x - rect.w} class:left={rect.x > g.cols - rect.x - rect.w} role="dialog" aria-label="Add window">
  <div class="ph">Add window <span class="dim">{rect.w} × {rect.h} cells</span><span style="flex:1"></span>
    <button type="button" class="btn red" onclick={() => screens.clearScreen()}>Clear screen</button>
    <button type="button" class="btn" onclick={() => { screens.popup = null; screens.menu = 'display'; }}>Configure display</button>
    <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
  <div class="tabs">{#each PICK_TABS as t}<button type="button" class="tab" class:on={tab === t} onclick={() => (tab = t)}>{t}</button>{/each}
    {#if tab === 'All'}<span style="flex:1"></span><input class="find" placeholder="Filter" bind:value={find} aria-label="Filter windows" />{/if}</div>
  <div class="wrap" use:scrollbar>
    <div class="cols" class:four={cols === 4} style="--cols:{cols};--rows:{rows};--head:{named ? 30 : 0}px">
      {#each secs as sec, i}
        <div class="sec" style="grid-column: span {spans[i]}">
          {#if named}<div class="name">{sec.name}</div>{/if}
          <div class="items" style="--n:{spans[i]};--r:{tab === 'All' ? rows : Math.ceil(sec.items.length / spans[i])}">
            {#each sec.items as e}<button type="button" class="it" onclick={() => add(e)}>
              <span class="ico" style:background={color(e)}><Icon n={windowIcon(e)} size="70%" accent={windowAccent(e, color(e))} /></span>
              <span class="l">{pickLabel(e)}</span></button>{/each}
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .pop { position: fixed; z-index: 21; left: 50%; top: 12%; transform: translateX(-50%); width: min(720px, 94vw); height: min(560px, 80vh); overflow: hidden;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 13px; }
  .pop.right { left: auto; right: 1%; transform: none; }
  .pop.left { left: 1%; transform: none; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 12px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; font-size: 12px; white-space: nowrap; }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  .tabs { flex: none; display: flex; border-bottom: 1px solid #333; padding: 0 6px; }
  .tab { height: 44px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 14px; font-size: 14px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .find { flex: none; width: 160px; height: 32px; align-self: center; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; user-select: text; }
  /* Tiles shrink on a low screen so the longest column fits. */
  .wrap { flex: 1; min-height: 0; overflow: auto; container-type: size; }
  .cols { --h: clamp(34px, calc((100cqh - 16px - var(--head)) / var(--rows) - 4px), 56px); display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 8px; padding: 8px; align-items: start; }
  .sec .name { height: 30px; padding: 6px 4px 0; font-size: 13px; font-weight: 600; color: #a8a8a8; }
  .items { display: grid; grid-auto-flow: column; grid-template: repeat(var(--r), var(--h)) / repeat(var(--n), minmax(0, 1fr)); gap: 4px 8px; }
  .it { display: flex; align-items: center; gap: 12px; padding: 0 10px; background: #242424; border: 0; border-radius: 3px; text-align: left; }
  .it:active { filter: brightness(1.4); }
  .l { min-width: 0; color: #f0f0f0; font-size: 15px; font-weight: 500; line-height: 1.15; }
  .ico { flex: none; display: grid; place-items: center; width: min(36px, calc(var(--h) - 6px)); aspect-ratio: 1; border-radius: 3px; background: #343434; color: #e6e6e6; }
  .four .it { gap: 8px; padding: 0 6px; }
  .four .l { font-size: 13px; }
  .four .ico { width: 30px; }
</style>
