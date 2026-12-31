<script lang="ts">
  // Pult's one dropdown: a list under the thing that opened it (a sheet cell, a
  // button, a Select field). Typing filters; the mouse wheel / an encoder moves
  // the list cursor. Opens above when there is no room below.
  import { untrack } from 'svelte';
  import { FILTER_FROM } from '../lib/pickRule';
  import { clearCloses } from '../lib/popups.svelte';
  import { listCursor } from '../lib/cursor.svelte';
  import type { Choice } from '../lib/lineCells';
  import Look from './Look.svelte';
  import GoboDisc from './GoboDisc.svelte';
  import PresetPicture from './PresetPicture.svelte';

  let { at, title, hint = '', choices, filter = $bindable(''), tabs = [], tab = $bindable(''), focus = true, none = false, noneLabel = 'None', noneOn = false, numbers = true, tiles = false, actions = [], ontype, onpick, onclose }: {
    at: DOMRect; title: string; choices: Choice[]; filter?: string; none?: boolean;
    /** A line of help under the title; wraps inside the list. */
    hint?: string;
    /** Text of the None row (e.g. "None · own Speed fader") and whether it is the current pick. */
    noneLabel?: string; noneOn?: boolean;
    /** Optional tabs under the header (e.g. Sequences / Masters); `tab` is the shown one. */
    tabs?: { id: string; label: string }[]; tab?: string;
    /** false: don't focus the filter (no screen keyboard until it is tapped). */
    focus?: boolean;
    /** false: no number column (plain options). */
    numbers?: boolean;
    /** true: the choices as a grid of tiles (picture or look filling the tile, number and name on it) instead of rows. */
    tiles?: boolean;
    /** Extra rows above the list (e.g. "Use selection"). */
    actions?: { label: string; run: () => void }[];
    /** Enter with nothing matching: try the typed text as it is (e.g. "Fixture 101"). */
    ontype?: (text: string) => void;
    onpick: (words: string | null) => void; onclose: () => void;
  } = $props();

  // Tiles: up to 5 columns of 84 px, never wider than the screen.
  const TW = 84;
  const cols = $derived(Math.max(1, Math.min(5, choices.length, Math.floor((innerWidth - 16) / TW))));
  const W = $derived(tiles ? Math.max(240, cols * TW + 10) : Math.max(tabs.length > 4 ? 440 : tabs.length ? 320 : 240, Math.min(480, at.width)));
  // Number column as wide as the longest number (1 → narrow, 21.20 → wider).
  const nw = $derived(Math.max(2, ...choices.map((c) => c.no.length)) + 1);
  const left = $derived(Math.max(4, Math.min(innerWidth - W - 4, at.left)));
  // Below when there is room (or more room than above); never taller than the
  // screen space on that side, the list scrolls instead (Moriz: list cut off at the top).
  const roomBelow = $derived(innerHeight - at.bottom - 6);
  const roomAbove = $derived(at.top - 6);
  const below = $derived(roomBelow > 260 || roomBelow >= roomAbove);
  const maxH = $derived(Math.max(120, below ? roomBelow : roomAbove));
  // A search field only where there is something to search (as counted when it opened).
  const search = untrack(() => choices.length + (none ? 1 : 0) + actions.length >= FILTER_FROM || tabs.length > 0 || !!ontype || !!filter);
  let input: HTMLInputElement | undefined = $state();
  $effect(() => { if (focus) input?.focus(); });
  // Fixed position only works against the page: a pop-up (transformed) parent
  // would move and clip it, so the list lives on <body>.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy() { node.remove(); } };
  }
  clearCloses(() => true, () => onclose(), true);
</script>

<svelte:window onkeydowncapture={(e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); onclose(); } }} />
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" use:portal onpointerdown={onclose}></div>
<div class="cp" use:portal style="left:{left}px;{below ? `top:${at.bottom + 2}px` : `bottom:${innerHeight - at.top + 2}px`};width:{W}px;max-height:{maxH}px" role="dialog" aria-label={title}>
  <div class="hd"><b>{title}</b>
    {#if search}<input bind:this={input} class="m" placeholder="type to filter" bind:value={filter}
      onkeydown={(e) => { if (e.key === 'Enter') { if (choices.length) onpick(choices[0].words); else if (ontype && filter.trim()) ontype(filter.trim()); } }} />{/if}
  </div>
  {#if hint}<div class="ht">{hint}</div>{/if}
  {#if tabs.length}<div class="tb" role="tablist">{#each tabs as t (t.id)}<button type="button" role="tab" class="tile c" class:sel={tab === t.id} aria-selected={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>{/each}</div>{/if}
  <div class="ls" class:plain={!numbers} class:tl={tiles} style="--nw:{nw}ch;--cols:{cols}" role="listbox" aria-label={title} use:listCursor={{ items: '.opt', key: (e: HTMLElement) => e.dataset.k ?? '', modal: true }}>
    {#each actions as a (a.label)}<button type="button" role="option" aria-selected="false" class="opt act" data-k={'@' + a.label} onclick={a.run}><span class="m n">›</span><span class="nm">{a.label}</span></button>{/each}
    {#if none && tiles}<button type="button" role="option" aria-selected={noneOn} class="opt tt" class:on={noneOn} data-k="" onclick={() => onpick(null)}>{#if numbers}<span class="m tn">–</span>{/if}<span class="tnm">{noneLabel}</span></button>
    {:else if none}<button type="button" role="option" aria-selected={noneOn} class="opt" class:on={noneOn} data-k="" onclick={() => onpick(null)}><span class="m n">–</span><span class="nm" class:dim={!noneOn}>{noneLabel}</span></button>{/if}
    {#each choices as c (c.words)}
      {#if tiles}
      <button type="button" role="option" class="opt tt" class:on={c.on} aria-selected={c.on} data-k={c.words} onclick={() => onpick(c.words)}>{#if c.look}<Look look={c.look} below={14} />{/if}{#if c.edge?.length}<span class="edge">{#each c.edge as d, i (i)}<i style="background:{d}"></i>{/each}</span>{/if}{#if c.pic}<span class="tp"><PresetPicture pic={c.pic} uid={'dd' + c.words} fill /></span>{:else if c.image}<span class="tp"><GoboDisc src={c.image} size={40} /></span>{:else if c.color}<span class="tp sw" style="background:{c.color}"></span>{/if}{#if numbers}<span class="m tn">{c.no}</span>{/if}<span class="tnm">{c.name || '—'}</span></button>
      {:else}
      <button type="button" role="option" class="opt" class:on={c.on} aria-selected={c.on} data-k={c.words} onclick={() => onpick(c.words)}>{#if c.edge?.length}<span class="edge">{#each c.edge as d, i (i)}<i style="background:{d}"></i>{/each}</span>{/if}<span class="m n">{c.no}</span><span class="nm">{#if c.pic}<span class="pp"><PresetPicture pic={c.pic} uid={'dl' + c.words} fill /></span>{:else if c.look}<span class="lk"><Look look={c.look} inset={1} /></span>{:else if c.image}<GoboDisc src={c.image} size={26} />{:else if c.color}<span class="sw" style="background:{c.color}"></span>{/if}<span class="tx">{c.name || '—'}</span>{#if c.dots?.length}<span class="dots">{#each c.dots as d, i (i)}<i style="background:{d}"></i>{/each}</span>{/if}{#if c.note}<span class="nt">{c.note}</span>{/if}</span></button>
      {/if}
    {:else}<div class="dim none">{filter.trim() ? (ontype ? 'nothing matches · Enter takes it as typed' : 'nothing matches') : 'nothing stored yet'}</div>{/each}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 60; }
  .cp { position: fixed; z-index: 61; background: var(--win); border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; display: flex; flex-direction: column; }
  .hd { display: flex; align-items: center; gap: 6px; min-height: 37px; padding: 4px 8px; border-bottom: 1px solid var(--line); font-size: 12px; }
  .hd b { flex: 0 1 auto; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--bright); font-weight: 600; }
  .hd input { flex: 1 0 96px; width: 96px; min-width: 0; height: 28px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .ht { padding: 5px 8px 6px; border-bottom: 1px solid var(--line); color: var(--dim); font-size: 12px; line-height: 1.35; overflow-wrap: anywhere; }
  .tb { display: flex; gap: 2px; padding: 3px 4px; border-bottom: 1px solid var(--line); }
  .tb .tile { flex: 1; min-width: 0; height: 32px; font-size: 11px; padding: 0 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ls { max-height: calc(8 * 32px); min-height: 0; flex: 0 1 auto; overflow-y: auto; }
  .hd, .ht, .tb { flex: none; }
  .opt { display: grid; grid-template-columns: var(--nw, 6ch) 1fr; gap: 8px; align-items: center; width: 100%; height: 32px; padding: 0 8px; text-align: left;
    background: none; border: 0; border-bottom: 1px solid #1c1c1c; color: var(--text); font: inherit; cursor: pointer; }
  .opt:hover { background: #171717; }
  .plain .opt { grid-template-columns: 1fr; }
  .plain .opt .n { display: none; }
  .opt.on { background: var(--sel-bg); color: var(--sel); }
  .opt .n { color: var(--dim); font-size: 12px; }
  .opt.on .n { color: var(--sel); }
  .opt .nm { display: flex; align-items: center; gap: 7px; min-width: 0; overflow: hidden; white-space: nowrap; }
  .opt .tx { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .opt .lk { position: relative; flex: none; width: 34px; height: 22px; background: #363636; overflow: hidden; }
  .opt .sw { flex: none; width: 14px; height: 14px; border: 1px solid #0008; }
  .opt .dots { flex: none; display: flex; gap: 3px; }
  .opt .dots i { width: 7px; height: 7px; border-radius: 1px; }
  .opt .nt { flex: none; color: var(--dim); font-size: 11px; }
  /* Coloured border, split when there are several: left on a row, on top of a tile. */
  .opt { position: relative; }
  .opt .edge { position: absolute; left: 0; top: 0; bottom: 0; width: 4px; display: flex; flex-direction: column; }
  .opt .edge i { flex: 1; }
  .opt.tt .edge { right: 0; bottom: auto; width: auto; height: 3px; flex-direction: row; }
  /* Inside the lit outline and the list cursor's white frame; a tile's number moves below it. */
  .opt:global([data-cursor]) .edge { left: 2px; top: 2px; bottom: 2px; }
  .opt.tt.on .edge, .opt.tt:global([data-cursor]) .edge { left: 2px; right: 2px; top: 2px; bottom: auto; }
  .tt .edge ~ .tn { top: 6px; }
  .act .nm { color: var(--bright); }
  .none { padding: 8px; }
  .opt .pp { position: relative; flex: none; width: 24px; height: 24px; }
  /* Tiles: a pool-tile grid; the picture fills the tile above the name. */
  .ls.tl { display: grid; grid-template-columns: repeat(var(--cols), 1fr); gap: 2px; padding: 4px; max-height: calc(4 * 80px + 8px); }
  .ls.tl .opt.act, .ls.tl .none { grid-column: 1 / -1; }
  .opt.tt { position: relative; display: block; height: 78px; padding: 0; background: #262626; border: 1px solid #333; text-align: center; overflow: hidden; }
  .opt.tt:hover { background: #2e2e2e; }
  .opt.tt.on { background: #262626; outline: 2px solid var(--sel); outline-offset: -2px; color: var(--bright); }
  .tt .tp { position: absolute; left: 50%; top: 15px; width: 40px; height: 40px; transform: translateX(-50%); display: grid; place-items: center; }
  .tt .tp.sw { border-radius: 50%; border: 1px solid #0008; }
  .tt .tn { position: absolute; left: 4px; top: 2px; font-size: 11px; color: var(--dim); }
  .tt .tnm { position: absolute; left: 2px; right: 2px; bottom: 3px; font-size: 12px; line-height: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-shadow: 0 1px 2px #000; }
</style>
