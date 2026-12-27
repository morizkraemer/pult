<script lang="ts">
  // Add window dialog. PROTOTYPE of three looks, picked with ?add=A|B|C in the address:
  // A icon + big name, B everything on one page, C a drawing of each window.
  import { scrollbar } from '../lib/scrollbar';
  import { screens } from '../lib/screen.svelte';
  import { placeResized, type Rect, type WindowType } from '../lib/layout';
  import { PICKER, PICK_TABS, pickAll, pickLabel, windowDef, type PickEntry, type PickTab } from '../windows/registry';
  import { windowDrawing, windowIcon } from '../lib/windowIcons';

  let { rect }: { rect: Rect } = $props();
  const look = (new URLSearchParams(location.search).get('add') ?? 'A').toUpperCase();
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

  // B: every window once, in four columns.
  const E = (...t: WindowType[]): PickEntry[] => t.map((type) => ({ type, ...(type === 'executor-config' ? { label: 'Executor settings' } : type === 'help' ? { label: 'Help' } : type === 'history' ? { label: 'Command history' } : {}) }));
  const COLS: { name: string; items: PickEntry[] }[][] = [
    [{ name: 'Sheets and viewers', items: E('fixture-sheet', 'sequence-sheet', 'track-sheet', 'layout', 'stage-3d', 'clock') },
      { name: 'Playback', items: E('playbacks', 'masters', 'running-playbacks', 'executor-config', 'decks') }],
    [{ name: 'Editors', items: E('color-picker', 'features', 'selection-grid', 'matricks', 'phaser-editor', 'shape-editor') },
      { name: 'Keys and system', items: E('encoder-bar', 'command-keys', 'history', 'help') }],
    [{ name: 'Pools', items: PICKER.Pools.flatMap((s) => s.items) }],
    [{ name: 'Presets', items: PICKER.Presets[0].items }],
  ];
</script>

{#snippet ico(e: PickEntry)}<span class="ico" class:pool={!!color(e)} style:background={color(e)}><svg viewBox="0 0 24 24" fill="currentColor">{@html windowIcon(e)}</svg></span>{/snippet}

<!-- Beside the drawn rectangle, not over it: on the side with more free columns. -->
<div class="pop {look}" class:right={rect.x < g.cols - rect.x - rect.w} class:left={rect.x > g.cols - rect.x - rect.w} role="dialog" aria-label="Add window">
  <div class="ph">Add window <span class="dim">{rect.w} × {rect.h} cells</span><span style="flex:1"></span>
    <button type="button" class="btn red" onclick={() => screens.clearScreen()}>Clear screen</button>
    <button type="button" class="btn" onclick={() => { screens.popup = null; screens.menu = 'display'; }}>Configure display</button>
    <button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
  {#if look === 'B'}
    <div class="cols" use:scrollbar>
      {#each COLS as col}<div>{#each col as sec}<div class="sec">{sec.name}</div>
        {#each sec.items as e}<button type="button" class="row" onclick={() => add(e)}>{@render ico(e)}<span class="l">{pickLabel(e)}</span></button>{/each}{/each}</div>{/each}
    </div>
  {:else}
    <div class="tabs">{#each PICK_TABS as t}<button type="button" class="tab" class:on={tab === t} onclick={() => (tab = t)}>{t}</button>{/each}
      {#if tab === 'All'}<span style="flex:1"></span><input class="find" placeholder="Filter" bind:value={find} aria-label="Filter windows" />{/if}</div>
    <div class="wrap" use:scrollbar>
      {#each secs as sec}
        {#if sec.name}<div class="sec">{sec.name}</div>{/if}
        <div class="items">
          {#each sec.items as e}<button type="button" class="it" onclick={() => add(e)}>
            {#if look === 'C'}<svg class="draw" viewBox="0 0 64 36">{@html windowDrawing(e, color(e))}</svg>{:else}{@render ico(e)}{/if}
            <span class="l">{pickLabel(e)}</span></button>{/each}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .pop { position: fixed; z-index: 21; left: 50%; top: 12%; transform: translateX(-50%); width: min(720px, 94vw); height: min(560px, 80vh); overflow: hidden;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 13px; }
  .pop.right { left: auto; right: 1%; transform: none; }
  .pop.left { left: 1%; transform: none; }
  .pop.B { width: min(800px, 96vw); height: min(612px, 84vh); top: 8%; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 12px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; font-size: 12px; white-space: nowrap; }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  .tabs { flex: none; display: flex; border-bottom: 1px solid #333; padding: 0 6px; }
  .tab { height: 44px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 14px; font-size: 14px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .find { flex: none; width: 160px; height: 32px; align-self: center; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; user-select: text; }
  .wrap { flex: 1; min-height: 0; overflow: auto; }
  .sec { padding: 12px 12px 0; font-size: 12px; font-weight: 600; color: #a8a8a8; }
  .items { display: grid; gap: 4px; padding: 8px; }
  .l { min-width: 0; color: #f0f0f0; font-weight: 500; line-height: 1.2; overflow: hidden; text-overflow: ellipsis; }
  .it:active, .row:active { filter: brightness(1.4); }

  .ico { flex: none; display: grid; place-items: center; width: 36px; height: 36px; border-radius: 3px; background: #343434; color: #e6e6e6; }
  .ico svg { width: 24px; height: 24px; }

  .A .items { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .A .it { height: 56px; display: flex; align-items: center; gap: 12px; padding: 0 10px; background: #242424; border: 0; border-radius: 3px; text-align: left; }
  .A .l { font-size: 15px; }

  /* Rows shrink on a low screen so all 12 lines of the longest column fit. */
  .cols { flex: 1; min-height: 0; overflow: auto; container-type: size; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0 8px; padding: 0 8px 8px; }
  .cols .sec { padding: 10px 4px 4px; height: 32px; }
  .row { width: 100%; height: clamp(30px, calc((100cqh - 72px) / 11 - 2px), 41px); margin-bottom: 2px; display: flex; align-items: center; gap: 10px; padding: 0 6px; background: #242424; border: 0; border-radius: 3px; text-align: left; }
  .row .ico { width: 28px; height: 28px; }
  .row .ico svg { width: 20px; height: 20px; }
  .row .l { font-size: 14px; white-space: nowrap; }

  .C .items { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .C .it { height: 128px; display: flex; flex-direction: column; gap: 6px; padding: 6px; background: #242424; border: 0; border-radius: 3px; text-align: left; }
  .draw { flex: 1; min-height: 0; width: 100%; background: #111; border-radius: 2px; }
  .C .l { flex: none; font-size: 14px; padding: 0 2px 1px; white-space: nowrap; }
</style>
