<script lang="ts">
  import Look from './Look.svelte';
  import { darkText } from '../lib/appearance';
  import { scrollbar } from '../lib/scrollbar';
  import { listCursor, type ListCursorRef } from '../lib/cursor.svelte';
  import { poolMatch as matches } from '../lib/poolSearch';
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolAction } from '../lib/poolAction';
  import type { PoolHead } from '../lib/layout';
  import type { Picture } from '../lib/presetPicture';
  import { LINK_ICON, LINK_TEXT } from '../lib/presetLinks';
  import PresetPicture from './PresetPicture.svelte';
  import Icon from './Icon.svelte';
  import { ACTION_MARK, isHeld, press } from '../lib/poolAction';
  import { ui } from '../lib/ui.svelte';
  const MAX_ID = 9999;
  // columns 0 = as many as fit; showEmpty false = only stored objects.
  // swipe: the tile's object for Swipey commands (hold or drag out); none = no Swipey.
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, act, swipe, style = '', bare = false, showEmpty = true, head, picture, colNames = [] }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void;
      /** Runs a Pool action other than the pool's default (head.action) on a stored object; `pressed` = false when a held one is let go. */
      act?: (id: number, action: PoolAction, at: DOMRect, pressed: boolean) => void;
      swipe?: (t: Tile, empty: boolean) => SwipeTarget | null; style?: string; bare?: boolean; showEmpty?: boolean;
      /** List display: names of the extra columns (values in Tile.cols); wider windows show more of them. */
      colNames?: string[];
      /** Title tile in the first cell (MA3 pool title field): the window has no title bar and its objects are one screen grid cell each. */
      head?: PoolHead;
      /** What the object looks like (MA3 pool object symbol). Pools hand over data only: this file alone decides where a picture, padlock or dot stands, so every pool looks the same. */
      picture?: (id: number) => Picture | undefined } = $props();
  const uid = $props.id();

  // With a title tile the pool follows the screen grid: as many columns as the window has cells.
  // A fixed Columns setting is a maximum: objects never get narrower than one cell (a 1 wide pool is one column).
  const cols = $derived(head ? (columns > 0 ? Math.min(columns, head.w) : head.w) : columns);
  const asList = $derived(!!head?.list);
  // A list has one object per row, so the one-row rule (keep a cell free per row) does not apply.
  const oneRow = $derived(!!head && !asList && head.h === 1 && cols > 1);
  // List columns: number (one cell, at least 66 px so the picture beside it fits), name (2 parts), then as many extra columns as fit at one cell each.
  const listCols = $derived(head ? Math.max(0, Math.min(colNames.length, head.w - 3)) : 0);
  const listSide = $derived(!!head && head.h === 1 && head.w > 1);
  const gtc = $derived(head?.w === 1 ? '2.6em minmax(0,1fr)'
    : `${listSide ? '3em' : 'max(var(--cw), 66px)'} minmax(0,2fr)${' minmax(0,1fr)'.repeat(listCols)}`);
  // Pools always scroll (MA3 pools run to 9999): with empty slots shown there is always at least one
  // more window of empty rows below the last stored object, and another is added as you scroll near the end.
  // With empty slots hidden the pool scrolls only when its stored objects do not fit.
  let more = $state(1);
  // List display search (Moriz, 12 Dec; MA3 pools have none): number or name, every word must match.
  let q = $state('');
  const canSearch = $derived(!!head?.list && head.w >= 2 && head.h >= 2);
  const searching = $derived(canSearch && q.trim() !== '');
  let lc: ListCursorRef | null = null;
  // MA3 First Index: the window starts at this object number; objects below it are not shown (search still finds them).
  const first = $derived(Math.min(MAX_ID, Math.max(1, Math.round(head?.first ?? 1))));
  $effect(() => { void first; more = 1; });
  // Tiles are rebuilt on every 25 Hz snapshot (lit state, running) as new
  // objects, and a new object re-runs that tile's whole template. Keeping
  // the previous object when nothing on it changed means only changed tiles
  // update (pools with hundreds of slots cost a third of a core before).
  let kept = new Map<string, Tile>();
  const same = (a: Tile, b: Tile) => a.label === b.label && a.look === b.look && a.state === b.state && a.swatch === b.swatch
    && a.phaser === b.phaser && a.action === b.action && a.matricks === b.matricks && a.range === b.range && a.link === b.link && a.locked === b.locked && a.running === b.running && a.cls === b.cls && a.modes?.mode === b.modes?.mode && a.modes?.data === b.modes?.data
    && (a.cols ?? []).join('\u0001') === (b.cols ?? []).join('\u0001');
  function stable(list: Tile[]): Tile[] {
    const next = new Map<string, Tile>();
    const out = list.map((t) => {
      const k = `${t.id}`;
      const old = kept.get(k);
      const v = old && same(old, t) ? old : t;
      next.set(k, v);
      return v;
    });
    kept = next;
    return out;
  }
  const slots = $derived(stable(allSlots()));
  function allSlots(): Tile[] {
    if (searching) return tiles.filter((t) => matches(t, q)).sort((a, b) => a.id - b.id);
    const mine = tiles.filter((t) => t.id >= first);
    if (!showEmpty) return mine.sort((a, b) => a.id - b.id);
    // Slots are counted from the first index: `top` = slots up to the last stored object.
    const top = Math.max(0, ...mine.map((t) => t.id - first + 1));
    const room = MAX_ID - first + 1;
    const byId = new Map(mine.map((t) => [t.id, t]));
    const make = (n: number) => Array.from({ length: n }, (_, i) => byId.get(i + first) ?? { id: i + first, label: '' });
    if (head) {
      // One row high: the pinned title would hide the first slot of every later row, so each row keeps that cell free.
      if (asList) {
        // Two rows per grid cell; a window of empty rows below the last object (title row = first cell).
        const page = head.h * 2;
        return make(Math.min(room, Math.max(page - 2, top) + page * more));
      }
      const per = oneRow ? cols - 1 : cols;
      const max = Math.min(room, Math.max(cols * head.h - 1, top) + per * head.h * more);
      const count = oneRow ? Math.ceil(max / per) * per : Math.ceil((max + 1) / cols) * cols - 1;
      return make(Math.min(room, count));
    }
    const max = Math.max(minSlots, ...tiles.map((t) => t.id));
    const count = columns > 0 ? Math.ceil(max / columns) * columns : max;
    const all = new Map(tiles.map((t) => [t.id, t]));
    return Array.from({ length: count }, (_, i) => all.get(i + 1) ?? { id: i + 1, label: '' });
  }

  // Only the rows in view (and a margin) are drawn once a pool holds many
  // slots: a pool runs from 1 to its highest object, so Sequences at 1000+
  // drew 1 175 tiles and a Presets view 23 000 elements (0.6 s to switch,
  // 2.7 s on a tablet-class CPU). Grid tiles are placed in their grid cell
  // by row and column, so skipped rows keep their height; list rows get
  // spacers of whole rows.
  const VIRTUAL = 120, MARGIN = 3;
  const virtual = $derived(!!head && !searching && slots.length > VIRTUAL);
  const perRow = $derived(asList ? 1 : oneRow ? cols - 1 : cols);
  /** Grid cell of slot i (0-based row, column); the title takes the first cell. */
  const cellOf = (i: number): [number, number] => {
    if (asList) return [i, 0];
    if (oneRow) return [Math.floor(i / (cols - 1)), 1 + (i % (cols - 1))];
    return [Math.floor((i + 1) / cols), (i + 1) % cols];
  };
  const lastRow = $derived(slots.length ? cellOf(slots.length - 1)[0] : 0);
  let rowSpan = $state({ a: 0, b: 12 });
  let host: HTMLElement | undefined = $state();
  const shown = $derived(virtual ? slots.map((t, i) => ({ t, i })).filter(({ i }) => { const r = cellOf(i)[0]; return r >= rowSpan.a && r <= rowSpan.b; })
    : slots.map((t, i) => ({ t, i })));
  function measure() {
    const box = host?.closest('.wb') as HTMLElement | null;
    const el = host?.querySelector<HTMLElement>('[data-vrow]');
    if (!box || !el || !head) return;
    const b = box.getBoundingClientRect(), r = el.getBoundingClientRect();
    const pitch = asList ? r.height : b.height / Math.max(1, head.h);
    if (!(pitch > 0)) return;
    const top = Number(el.dataset.vrow) + (b.top - r.top) / pitch;
    const n = b.height / pitch;
    const a = Math.max(0, Math.floor(top) - MARGIN), z = Math.min(lastRow, Math.ceil(top + n) + MARGIN);
    if (a !== rowSpan.a || z !== rowSpan.b) rowSpan = { a, b: z };
  }
  $effect(() => {
    if (!virtual || !host) return;
    const box = host.closest('.wb') as HTMLElement | null;
    if (!box) return;
    let raf = 0;
    const on = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; measure(); }); };
    box.addEventListener('scroll', on, { passive: true });
    const ro = new ResizeObserver(on);
    ro.observe(box);
    on();
    return () => { box.removeEventListener('scroll', on); ro.disconnect(); cancelAnimationFrame(raf); };
  });
  $effect(() => { if (virtual) { void slots.length; void cols; queueMicrotask(measure); } });
  const listTop = $derived(virtual && asList ? rowSpan.a : 0);
  const listBottom = $derived(virtual && asList ? Math.max(0, lastRow - rowSpan.b) : 0);

  const CURSOR = { items: '[data-key]', key: (el: HTMLElement) => el.dataset.key, ref: (c: ListCursorRef) => (lc = c) };
  // While typing, the cursor sits on the first match; arrows move it, Enter taps it, Escape clears.
  $effect(() => { void q; if (searching) queueMicrotask(() => lc?.first()); });
  function searchKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); lc?.move(e.key === 'ArrowDown' ? 1 : -1); }
    else if (e.key === 'Enter') { e.preventDefault(); lc?.press(); }
    else if (e.key === 'Escape') { e.preventDefault(); q = ''; (e.target as HTMLInputElement).blur(); }
  }

  // MA3 Pool Action. A typed command, or a box waiting for an object, takes the tile first (onTap).
  const waits = () => !!ui.line.trim() || !!ui.pick;
  const held = $derived(!!head?.action && isHeld(head.action));
  function tap(e: MouseEvent, { id, action }: Tile, empty: boolean) {
    const a = action ?? head?.action;
    if (!a || empty || waits()) { onTap(id, empty); return; }
    if (a !== 'none' && !held) act?.(id, a, (e.currentTarget as Element).getBoundingClientRect(), true);
  }
  function down(e: PointerEvent, id: number, empty: boolean) {
    const a = head?.action;
    if (!a || !held || empty || waits() || e.button !== 0) return;
    const at = (e.currentTarget as Element).getBoundingClientRect();
    press(e, (on) => act?.(id, a, at, on));
  }
  // Held actions (Flash, Temp) have no Swipey keys: holding the tile is the action.
  const swipeOf = (t: Tile, empty: boolean) => (held && !empty && !waits() ? null : swipe?.(t, empty) ?? null);

  // Adds another window of empty rows once the scrolling window comes within one window of the end.
  function grow(node: HTMLElement) {
    const box = node.closest('.wb') as HTMLElement | null;
    if (!box) return;
    const check = () => { if (head && showEmpty && !searching && box.scrollHeight - box.scrollTop - box.clientHeight < box.clientHeight) more += 1; };
    box.addEventListener('scroll', check, { passive: true });
    return { destroy: () => box.removeEventListener('scroll', check) };
  }
</script>

{#snippet grid()}
  <div use:grow bind:this={host} class="grid" class:cells={!!head} style="grid-template-columns:{cols > 0 ? `repeat(${cols},minmax(0,1fr))` : 'repeat(auto-fill,minmax(78px,1fr))'};--rows:{head?.h ?? 1};--cols:{cols || 1}">
    {#if head}{@render titleBlock(head)}{/if}
    {#if virtual}<span aria-hidden="true" style="grid-row:{lastRow + 1};grid-column:1;visibility:hidden"></span>{/if}
    {#each shown as { t, i } (t.id)}
      {#if !virtual && oneRow && i > 0 && i % (cols - 1) === 0}<span aria-hidden="true"></span>{/if}
      {@const rc = virtual ? cellOf(i) : null}
      {@const pic = t.label && !t.look?.image ? picture?.(t.id) : undefined}
      <button type="button" data-key={t.id} data-vrow={rc?.[0]} style:grid-row={rc ? rc[0] + 1 : null} style:grid-column={rc ? rc[1] + 1 : null} class="tile {t.state ?? ''} {t.cls ?? ''} {t.label || t.look ? '' : 'emp'}" class:lk={!!t.look} class:dk={darkText(t.look)} style={t.swatch ? `border-top:4px solid ${t.swatch}` : ''}
        class:held class:inert={(t.action ?? head?.action) === 'none'} onpointerdown={(e) => down(e, t.id, !t.label && !t.look)} onclick={(e) => tap(e, t, !t.label && !t.look)} use:swipeTile={() => swipeOf(t, !t.label && !t.look)}>
        {#if t.look}<Look look={t.look} inset={3} below={15} />{/if}{#if pic}<PresetPicture {pic} uid="{uid}-{t.id}" />{/if}<span class="n">{t.id}</span>{#if t.phaser || t.matricks || t.range || t.link || t.modes || t.running || t.locked}<span class="ph">{#if t.running}<span class="dot" title="Running"></span>{/if}{#if t.phaser}<span title="Holds a phaser"><Icon n="sine" /></span>{/if}{#if t.range}<span class="mxm" title="Range: runs from point to point over the fixtures"><Icon n="range" /></span>{/if}{#if t.link}<span class="mxm lnk" title={LINK_TEXT[t.link]}><Icon n={LINK_ICON[t.link]} /></span>{/if}{#if t.matricks}<span class="mxm" title="Keeps MAtricks and fades"><Icon n="matricks" /></span>{/if}{#if t.modes}<i title="Preset mode {t.modes.mode}{t.modes.data ? `, also holds ${t.modes.data}` : ''} (U universal, G global, S selective)"><b>{t.modes.mode}</b>{t.modes.data}</i>{/if}{#if t.locked}<span class="pad" title="Locked"><Icon n="lock" /></span>{/if}</span>{/if}<span class="l">{t.label}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#snippet titleBlock(h: PoolHead)}
  <button type="button" class="tile title" aria-label="{h.title}: tap for settings, drag to move" onpointerdown={h.move}>
    <span class="n"><Icon n="menu" />{#if h.mark && !h.action}<i>{h.mark}</i>{/if}{#if h.action}<i class="act">{ACTION_MARK[h.action]}</i>{/if}</span><span class="l" style="--ch:{Math.max(4, h.title.length)}">{h.title}</span>
  </button>
{/snippet}

{#snippet list(h: PoolHead)}
  <div use:grow use:listCursor={CURSOR} bind:this={host} class="plist" class:side={listSide} class:narrow={h.w === 1}
    style="--rows:{h.h};--cols:{h.w};--gtc:{gtc}">
    <div class="lhead">
      {@render titleBlock({ ...h })}
      {#if !listSide && h.w > 1}<span class="lab">Name</span>{#each colNames.slice(0, listCols) as c}<span class="lab">{c}</span>{/each}{/if}
      {#if canSearch}
        <label class="srch" class:on={searching}>
          <Icon n="search" size={14} />
          <input type="text" bind:value={q} placeholder="Search {h.title}" aria-label="Search {h.title}" autocomplete="off" spellcheck="false" onkeydown={searchKey} />
          {#if searching}{#if h.w >= 4}<span class="hits">{slots.length}</span>{/if}<button type="button" class="x" aria-label="Clear search" onclick={() => (q = '')}><Icon n="close" /></button>{/if}
        </label>
      {/if}
    </div>
    {#if searching && !slots.length}<p class="none">No {h.title} matches “{q.trim()}”</p>{/if}
    {#if listTop}<div aria-hidden="true" class="lpad" style="--n:{listTop}"></div>{/if}
    {#each shown as { t, i } (t.id)}
      {@const pic = t.label && !t.look?.image ? picture?.(t.id) : undefined}
      <button type="button" data-key={t.id} data-vrow={virtual ? i : undefined} class="lrow {t.state ?? ''} {t.cls ?? ''}" class:emp={!t.label}
        class:held class:inert={(t.action ?? head?.action) === 'none'} onpointerdown={(e) => down(e, t.id, !t.label)} onclick={(e) => tap(e, t, !t.label)} use:swipeTile={() => swipeOf(t, !t.label)}>
        <span class="no"><span class="n">{t.id}</span>{#if t.label}{#if t.look}<span class="lpic lk"><Look look={t.look} /></span>{:else if pic}<span class="lpic"><PresetPicture {pic} uid="{uid}-{t.id}" fill /></span>{:else if t.swatch}<span class="sw" style="background:{t.swatch}"></span>{/if}{#if t.phaser}<span class="phz" title="Holds a phaser"><Icon n="sine" /></span>{/if}{#if t.range}<span class="mxm" title="Range: runs from point to point over the fixtures"><Icon n="range" /></span>{/if}{#if t.link}<span class="mxm lnk" title={LINK_TEXT[t.link]}><Icon n={LINK_ICON[t.link]} /></span>{/if}{#if t.matricks}<span class="mxm" title="Keeps MAtricks and fades"><Icon n="matricks" /></span>{/if}{/if}</span>
        <span class="l">{#if t.locked}<span class="pad" title="Locked"><Icon n="lock" /></span>{/if}{t.label}{#if t.running} <span class="dot" style="display:inline-block" title="Running"></span>{/if}{#if t.modes && t.label}<i class="md">{t.modes.mode}{t.modes.data}</i>{/if}</span>
        {#if t.label}{#each (t.cols ?? []).slice(0, listCols) as v}<span class="c">{v}</span>{/each}{/if}
      </button>
    {/each}
    {#if listBottom}<div aria-hidden="true" class="lpad" style="--n:{listBottom}"></div>{/if}
  </div>
{/snippet}

{#if bare && head?.list}
  {@render list(head)}
{:else if bare}
  {@render grid()}
{:else}
<section class="win" {style} aria-label={title}>
  <div class="wt"><b>{title}</b><span>{info}</span></div>
  <div class="wb" use:scrollbar>{@render grid()}</div>
</section>
{/if}

<style>
  .grid { display: grid; gap: 2px; padding: 3px; }
  .grid .tile { height: 54px; position: relative; }
  /* One object per screen grid cell: rows divide the window height exactly. */
  /* MA3 structure: every cell (title, stored, empty) fills its screen grid cell edge to edge,
     with a 2 px line between cells and no padding inside the window. */
  .grid.cells { gap: 2px; padding: 0; --rh: calc((100cqh - (var(--rows) - 1) * 2px) / var(--rows)); grid-auto-rows: var(--rh); }
  .grid.cells .tile { height: auto; scroll-snap-align: start; border-radius: 0; }
  .grid.cells .tile:not(.emp):not(.sel):not(.run):not(.title) { background: #363636; border-color: #363636; color: var(--bright); }
  .grid.cells .tile.run { background: #1b261d; }
  .grid.cells .tile.emp { background: #141414; border-color: #141414; opacity: 1; }
  .grid.cells .tile.emp .n { color: #4d4d4d; }
  /* MA3: a preset that holds nothing for the selection is greyed out. */
  .tile.nofit, .lrow.nofit { opacity: .35; }
  /* Names wrap onto a second line (MA3 pool objects do), breaking long words only when they must. */
  .grid.cells .tile:not(.title) .l { white-space: normal; overflow-wrap: anywhere; line-height: 1.15;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  /* The title is the pool's first cell, in the pool's colour, pinned while the pool scrolls. */
  .tile.title { position: sticky; top: 0; z-index: 1; border: 0;
    background: var(--pool-c, #2b5278); padding: 6px 6px 5px 8px; cursor: grab; touch-action: none; }
  .title .n { font-family: inherit; font-size: 12px; line-height: 1; color: rgba(255, 255, 255, .7); display: flex; justify-content: space-between; }
  .title .n i { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .7); }
  /* The name is as large as its cell allows (13 px at most), so long names shrink instead of being cut. */
  .title .l { color: #fff; font-weight: 700; letter-spacing: -.2px; text-overflow: clip;
    font-size: clamp(7px, calc((100cqw / var(--cols) - 17px) / (var(--ch) * .57)), 13px); }
  /* A tile with a picture (preset tiles): the name sits over the disc like MA3, wrapping only at spaces.
     The tile is its own size container so a small cell moves the name under the disc. */
  .tile:has(> :global(.pic)) { container-type: size; }
  .tile:has(> :global(.pic)) .n { position: relative; }
  .grid.cells .tile:not(.title):has(> :global(.pic)) .l { position: relative; text-align: center; font-weight: 600; color: #fff;
    text-shadow: 0 0 2px #000, 0 0 2px #000, 0 0 3px #000; align-self: stretch; margin: auto 0;
    font-size: clamp(9px, 20cqh, 13px); line-height: 1.05; overflow-wrap: normal; word-break: normal; overflow: hidden; }
  @container (height < 56px) {
    .grid.cells .tile:not(.title):has(> :global(.pic)) .l { margin: auto -3px 0; -webkit-line-clamp: 1; line-clamp: 1; white-space: nowrap; text-overflow: ellipsis; display: block; font-size: 9.5px; }
  }
  /* List display: the title block keeps its cell; rows are half a grid cell, columns: number (one cell), name, extras. */
  .plist { --ch-h: calc(100cqh / var(--rows)); --cw: calc(100cqw / var(--cols)); --rh: calc(var(--ch-h) / 2); }
  .plist .lhead { position: sticky; top: 0; z-index: 2; display: grid; grid-template-columns: var(--gtc); height: var(--ch-h);
    background: #000; border-bottom: 1px solid #2a2a2a; }
  .plist .lhead { position: sticky; }
  .plist .lhead .title { height: var(--ch-h); }
  /* Search: the top half of the header, right of the title block; the column labels stay in the bottom half. */
  .srch { position: absolute; top: 4px; left: calc(var(--cw) + 6px); right: 6px; height: calc(var(--ch-h) / 2 - 4px); min-height: 20px;
    display: flex; align-items: center; gap: 6px; padding: 0 6px; background: #161616; border: 1px solid #2c2c2c; border-radius: 3px; cursor: text; }
  .srch:focus-within, .srch.on { border-color: #5a5a5a; background: #1c1c1c; }
  .srch input { flex: 1; min-width: 0; height: 100%; background: none; border: 0; outline: 0; color: var(--bright, #eee); font: inherit; font-size: 12px; padding: 0; }
  .srch input::placeholder { color: #5e5e5e; }
  .srch .hits { font: 10px var(--mono); color: var(--dim); }
  .srch .x { background: none; border: 0; color: #9a9a9a; font-size: 11px; padding: 0 2px; height: 100%; }
  .plist .none { margin: 10px 12px; color: var(--dim); font-size: 12px; }
  .plist .lab { align-self: end; padding: 0 8px 4px; font-size: 11px; color: var(--dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lrow { display: grid; grid-template-columns: var(--gtc); align-items: center; width: 100%; height: var(--rh); min-height: 22px;
    padding: 0; border: 0; border-bottom: 1px solid #1c1c1c; background: #141414; color: var(--bright, #eee); text-align: left; font: inherit; }
  .lrow:not(.emp) { background: #262626; }
  /* Stands in for n list rows that are not drawn (same height as .lrow). */
  .lpad { height: calc(max(var(--rh), 22px) * var(--n)); }
  .lrow:active { filter: brightness(1.4); }
  .lrow > span { min-width: 0; padding: 0 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lrow .l { font-size: 12px; display: flex; gap: 6px; align-items: baseline; }
  .lrow .c { font-size: 11px; color: #a8a8a8; font-variant-numeric: tabular-nums; }
  .lrow .no { display: flex; align-items: center; gap: 6px; height: 100%; }
  .lrow .n { font: 10px var(--mono); color: var(--dim); min-width: 2.4em; }
  .lrow.emp .n { color: #4d4d4d; }
  .lrow .lpic { position: relative; width: calc(var(--rh) - 6px); height: calc(var(--rh) - 6px); flex: none; overflow: hidden; line-height: 0; }
  .lrow .lpic :global(svg) { width: 100%; height: 100%; }
  .lrow .sw { width: 10px; height: 10px; border-radius: 2px; flex: none; }
  .lrow .phz { color: var(--phaser); font-size: 12px; }
  .lrow .md { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .5); }
  .lrow.sel { background: var(--sel-bg); color: var(--sel); }
  .lrow.sel .c { color: var(--sel); }
  .lrow.run { background: #1b261d; color: var(--run); }
  .lrow.run .c { color: var(--run); }
  .lrow.ood { position: relative; }
  .lrow.ood::after { content: '!'; position: absolute; right: 0; top: 0; bottom: 0; width: 14px; background: #e0a030; color: #111;
    font: 700 10px/1 var(--mono, monospace); display: grid; place-items: center; }
  /* One cell wide: number + name only, the title block is the whole header. */
  .plist.narrow .lhead { display: block; }
  .plist.narrow .lrow .lpic, .plist.narrow .lrow .sw { display: none; }
  .plist.narrow .lrow .no { padding-right: 0; }
  /* One cell high: the title block stays on the left, the rows scroll beside it. */
  .plist.side .lhead { float: left; width: var(--cw); height: 100cqh; border: 0; display: block; }
  .plist.side .lhead .title { height: 100cqh; width: 100%; }
  .plist.side .lrow { width: calc(100% - var(--cw)); margin-left: var(--cw); }
  /* List rows: at the right end of the name column, whatever the name's length. */
  .lrow .l > .pad { order: 1; margin: 0 14px 0 auto; }
  /* Pool action Flash / Temp: holding the tile plays it, so it doesn't scroll the pool. */
  .held:not(.emp) { touch-action: none; }
  /* Pool action None: greyed out, as on MA3. */
  .inert:not(.emp) { opacity: .5; }
  .mxm { --acc: currentColor; color: #d8d8d8; font-size: 11px; line-height: 1; filter: drop-shadow(0 0 1px #000) drop-shadow(0 0 1px #000); }
  .lnk { font-size: 14px; color: #fff; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--run); }
  /* The padlock stands in the top right corner of the tile, in every pool. */
  .pad { font-size: 9px; color: #d8d8d8; filter: drop-shadow(0 0 1px #000) drop-shadow(0 0 1px #000); }
  .ph { position: absolute; top: 2px; right: 4px; color: var(--phaser); font-size: 12px; line-height: 1; display: flex; gap: 3px; align-items: center; }
  .ph i { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .45); letter-spacing: .5px; }
  .ph i b { font-weight: 400; color: rgba(255, 255, 255, .85); }
  /* MA3 appearance: the look fills the tile, number and name sit on it. Selected / running keep
     their colour as an inset outline and text, so the look stays visible. */
  .grid.cells .tile.lk { background: #363636; }
  .tile.lk > .n, .tile.lk > .l, .tile.lk > .ph { position: relative; }
  .tile.lk > .l { color: #fff; text-shadow: 0 0 2px #000, 0 0 3px #000; font-weight: 600; }
  .tile.lk > .n { color: rgba(255, 255, 255, .8); text-shadow: 0 0 2px #000; }
  .tile.lk.dk > .l, .tile.lk.dk > .n { color: #111; text-shadow: 0 0 2px rgba(255, 255, 255, .6); }
  .grid.cells .tile.lk.sel { box-shadow: inset 0 0 0 2px var(--sel); background: #363636; }
  .grid.cells .tile.lk.sel > .l, .grid.cells .tile.lk.sel > .n { color: var(--sel); text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .grid.cells .tile.lk.run { box-shadow: inset 0 0 0 2px var(--run); background: #363636; }
  .grid.cells .tile.lk.run > .l, .grid.cells .tile.lk.run > .n { color: var(--run); text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .lrow .lpic.lk { border-radius: 2px; background: #363636; }
  /* A sequence with cues left out of date by a group or preset change. */
  .tile.ood::after { content: '!'; position: absolute; right: 0; bottom: 0; width: 0; height: 0;
    border-style: solid; border-width: 0 0 16px 16px; border-color: transparent transparent #e0a030 transparent;
    font: 700 9px/1 var(--mono, monospace); color: #111; text-indent: -7px; line-height: 26px; }
</style>
