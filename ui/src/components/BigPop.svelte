<script lang="ts" module>
  import type { PickSpec } from './PickDropdown.svelte';
  /** A cell in the title row: small name, value below. `dd` opens Pult's Dropdown. */
  export interface PopCell { k: string; v: string; on?: boolean; red?: boolean; off?: boolean; run?: (el: Element) => void; dd?: () => PickSpec }
</script>
<script lang="ts">
  import { clearCloses } from '../lib/popups.svelte';
  // Pult's pop-up frame: every editor opens in it. The title is a pool cell in
  // the object's colour (tap the name to rename), the object's own settings are
  // cells beside it, the editor fills the rest. It leaves a margin on every
  // side, the view behind goes dark, and the bars below stay usable.
  //   full: editors, the same place and size every time
  //   fit:  settings, as wide but only as high as they need
  //   card: small ones with a few settings, in the middle
  //   side: by the window it changes (window settings)
  import type { Snippet } from 'svelte';
  import { movable } from '../lib/movable';
  import { settingsAt, settingsSide, type SettingsSide } from '../lib/dialogPlace';
  import type { Rect } from '../lib/layout';
  import { ui } from '../lib/ui.svelte';
  import { engine } from '../lib/engine.svelte';
  import { onMount } from 'svelte';
  import { recook } from '../lib/recook.svelte';
  import { appearanceSpec } from '../lib/pickSpecs';
  import PickDropdown, { tapPick } from './PickDropdown.svelte';
  import Look from './Look.svelte';
  import Icon from './Icon.svelte';

  let { no, name, color = '#3d4148', words, look, cells = [], size = 'full', by, onrename, onClose, children }: {
    no: string; name: string; color?: string; /** Command words of the object: gives Rename and Appearance. */ words?: string;
    /** Its appearance (pool number); leave out when it can't have one. */ look?: number | null; cells?: PopCell[];
    /** Renames it, for what has no Label command. */ onrename?: (name: string) => void;
    size?: 'full' | 'fit' | 'card' | 'side'; /** For `side`: the window's cells on the grid; `seen` = it must stay visible while it changes. */ by?: { rect: Rect; grid: { cols: number; rows: number }; seen: boolean }; onClose: () => void; children: Snippet } = $props();

  // The area the view's windows fill.
  const area = () => document.querySelector('.gw')?.parentElement?.getBoundingClientRect() ?? new DOMRect(0, 36, innerWidth, innerHeight - 36);
  let g = $state.raw(area());
  const small = $derived(g.width < (size === 'full' ? 800 : 700));
  const mx = $derived(small ? 10 : Math.round(g.width * 0.045)), my = $derived(small ? 10 : 24);
  const gBox = $derived({ x: g.left, y: g.top, w: g.width, h: g.height });
  // The window it belongs to, in pixels.
  const byWin = $derived.by(() => {
    if (size !== 'side' || !by) return null;
    const cw = g.width / by.grid.cols, ch = g.height / by.grid.rows;
    return { x: g.left + by.rect.x * cw, y: g.top + by.rect.y * ch, w: by.rect.w * cw, h: by.rect.h * ch, title: ch };
  });
  const sideW = $derived(Math.min(560, g.width * 0.45));
  let H = $state(0);
  // Chosen once the height is known, then kept: it doesn't jump when its content grows.
  let side = $state<SettingsSide | null>(null);
  $effect(() => { if (byWin && H && !side) side = settingsSide(byWin, gBox, { w: sideW, h: H }, by!.seen); });
  const box = $derived.by(() => {
    if (byWin && !small) {
      const at = settingsAt(side ?? 'below', byWin, gBox, { w: sideW, h: H }, byWin.title);
      return `left:${at.x}px;top:${at.y}px;width:${sideW}px;max-height:${g.height - 2 * my}px${side ? '' : ';visibility:hidden'}`;
    }
    if (size === 'card' && !small) return `left:${g.left + (g.width - 600) / 2}px;top:${g.top + my}px;width:600px;max-height:${g.height - 2 * my}px`;
    return `left:${g.left + mx}px;top:${g.top + my}px;width:${g.width - 2 * mx}px;${size === 'full' ? 'height' : 'max-height'}:${g.height - 2 * my}px`;
  });
  onMount(() => (size === 'full' ? recook.hold() : undefined));
  let naming = $state(false);
  let list = $state<{ spec: PickSpec; at: DOMRect } | null>(null);
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };
  function rename(v: string) { if (!naming) return; naming = false; if (!v.trim() || v === name) return; if (onrename) onrename(v.trim()); else void ui.run(`Label ${words} "${v.trim()}"`, true); }
  const cur = $derived(look == null ? undefined : engine.show?.appearances?.find((a) => a.id === look));
  const lookSpec = () => appearanceSpec(engine.show, 'Appearance', look, 'None', (n) => void ui.run(`Assign Appearance ${n ?? 0} At ${words}`, true));
  const tap = (c: PopCell, el: Element) => { if (!c.dd) return c.run?.(el); const spec = c.dd(); tapPick(spec, () => (list = { spec, at: el.getBoundingClientRect() })); };
  clearCloses(() => true, () => onClose());
  clearCloses(() => naming, () => (naming = false));
</script>

<svelte:window onresize={() => (g = area())} onkeydown={(e) => { if (e.key !== 'Escape' || (e.defaultPrevented && !(e.target as Element).closest?.('[data-cmdline-bar]'))) return; if (list) list = null; else if (!naming) onClose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="shade" class:light={size === 'side'} style="left:{g.left}px;top:{g.top}px;width:{g.width}px;height:{g.height}px" onpointerdown={(e) => { if (e.target === e.currentTarget) e.currentTarget.dataset.d = '1'; }} onclick={(e) => { if (e.currentTarget.dataset.d) onClose(); }}></div>
<div class="bp {size}" class:small bind:offsetHeight={H} style="{box};--pc:{color}" use:movable={':scope > .hd'} role="dialog" aria-label="{no} {name}">
  <div class="hd">
    <div class="ti">
      <span class="no">{no}</span>
      {#if naming}<input use:focus value={name} onkeydown={(e) => { if (e.key === 'Enter') rename(e.currentTarget.value); if (e.key === 'Escape') naming = false; }} onblur={(e) => rename(e.currentTarget.value)} />
      {:else if words || onrename}<button type="button" class="nm" title="Tap to rename" onclick={() => (naming = true)}><span>{name}</span><Icon n="edit" size={16} /></button>
      {:else}<b class="nm">{name}</b>{/if}
    </div>
    {#if small}<button type="button" class="hc x" onclick={onClose} aria-label="Close"><Icon n="close" /></button><span class="brk"></span>{/if}
    {#if look !== undefined}
      <button type="button" class="hc" onclick={(e) => (list = { spec: lookSpec(), at: e.currentTarget.getBoundingClientRect() })}><i>Appearance</i><span>{#if cur}<em><Look look={cur} /></em>{/if}{cur ? cur.name : 'None'}</span></button>
    {/if}
    {#each cells as c (c.k)}
      <button type="button" class="hc" class:on={c.on} class:red={c.red} disabled={c.off} onclick={(e) => tap(c, e.currentTarget)}><i>{c.k}</i><span>{c.v}</span></button>
    {/each}
    {#if look !== undefined || cells.length || !small}<span class="fill"></span>{/if}
    {#if !small}<button type="button" class="hc x" onclick={onClose} aria-label="Close"><Icon n="close" /></button>{/if}
  </div>
  <div class="bd">{@render children()}</div>
</div>
{#if list}<PickDropdown at={list.at} spec={list.spec} onclose={() => (list = null)} />{/if}

<style>
  .shade { position: fixed; z-index: 20; background: rgba(0, 0, 0, .62); }
  .shade.light { background: rgba(0, 0, 0, .25); }
  .bp { position: fixed; z-index: 21; display: flex; flex-direction: column; gap: 2px; overflow: hidden; background: #000; border: 1px solid #5a5a5a; border-radius: 8px;
    box-shadow: 0 18px 60px 10px rgba(0, 0, 0, .9); color: var(--bright); font-size: 13px; }
  .hd { flex: none; height: 62px; display: flex; gap: 2px; }
  .ti { background: var(--pc); min-width: 260px; max-width: 46%; padding: 9px 14px; display: flex; flex-direction: column; justify-content: space-between; color: #fff; }
  .no { font: 12px var(--mono); opacity: .85; white-space: nowrap; }
  .nm { border: 0; background: none; padding: 0; color: #fff; font: inherit; font-size: 21px; font-weight: 700; line-height: 1.1; letter-spacing: -.3px; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; hyphens: none; }
  button.nm { display: flex; align-items: center; gap: 10px; max-width: 100%; } button.nm span { overflow: hidden; text-overflow: ellipsis; padding-bottom: 2px; } button.nm :global(svg) { flex: none; opacity: .7; }
  .ti input { height: 26px; background: rgba(0, 0, 0, .4); border: 0; color: #fff; font: inherit; font-size: 18px; font-weight: 700; padding: 0 6px; margin-left: -6px; }
  .hc { width: 122px; border: 0; background: #262626; color: #fff; font: inherit; font-size: 14px; font-weight: 600; text-align: left; padding: 9px 12px; display: flex; flex-direction: column; justify-content: space-between; border-radius: 0; }
  .hc i { font-style: normal; font-weight: 400; font-size: 11px; color: #a0a0a0; }
  .hc span { display: flex; align-items: center; gap: 6px; white-space: nowrap; overflow: hidden; }
  .hc em { position: relative; width: 26px; height: 18px; overflow: hidden; }
  .hc.on { background: var(--sel-bg); color: var(--sel); }
  .hc.red { color: #f0a49a; }
  .hc:disabled { opacity: .4; }
  .hc.x { width: 62px; align-items: center; justify-content: center; font-size: 18px; padding: 0; }
  .fill { flex: 1; background: #181818; }
  .bd { flex: 1; min-height: 0; display: flex; flex-direction: column; background: #111; overflow: auto; }
  .full > .bd { overflow: hidden; }
  .side > .bd > :global(*), .fit > .bd > :global(*), .card > .bd > :global(*) { flex: none; }
  .small .ti { min-width: 0; max-width: none; flex: 1; } .small .hd { height: auto; flex-wrap: wrap; } .small .hd > * { height: 56px; } .small .hd > .fill { display: none; } .small .hc:not(.x) { flex: 1 1 100px; width: auto; } .brk { flex-basis: 100%; height: 0 !important; margin-top: -2px; }
  .side .ti, .card .ti { min-width: 0; flex: 1; max-width: none; } .side .fill, .card .fill { display: none; } .side .hc { width: 74px; padding: 9px 10px; } .side .hc.x { width: 54px; padding: 0; } .side .nm { font-size: 18px; }
  /* Editors that still bring their own pop-up box and title bar. */
  .bd :global(.pop) { position: static; transform: none; width: 100%; height: 100%; max-height: none; border: 0; box-shadow: none; background: none; }
  .bd :global(.pop > .ph), .bd :global(.ec > .top) { display: none; }
</style>
