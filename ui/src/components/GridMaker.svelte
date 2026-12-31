<script lang="ts">
  // Grid of elements pop-up (Layout ▾ › Grid of elements…, board I): rows of
  // Label + What (one pool's objects, picked in two steps, pool tiles add while
  // the field is armed) + Tap (element action), a ⋮ menu per row, Look, Place
  // and a live preview. Nothing is pre-built: Start from only fills in rows.
  import { clearCloses } from '../lib/popups.svelte';
  import { onDestroy } from 'svelte';
  import { ui } from '../lib/ui.svelte';
  import { PRESET_POOLS } from '../lib/types';
  import { buildGrid, emptyRecipe, rowIds, thruIds, whatText, wordsObj, type GridRecipe, type GridRow, type GridShape, type GridWhat, type PoolLists } from '../lib/grids';
  import { sizeOf, type ElemAction, type ElemObjKind, type Layout } from '../lib/layouts';
  import Dropdown from './Dropdown.svelte';
  import AppearanceField from './AppearanceField.svelte';
  import Icon from './Icon.svelte';

  export type Place = 'below' | 'tap' | 'replace';
  let { layout, start, editing = false, lists, poolCol, swatch, actions, intoChoices, groups, sequences, onmake, onclose }: {
    layout: Layout;
    /** The recipe to edit (Edit grid) or a new empty one. */
    start: GridRecipe;
    editing?: boolean;
    lists: PoolLists;
    poolCol: Record<ElemObjKind, string>;
    /** Colour the preview draws an object in (colour presets), if any. */
    swatch: (kind: ElemObjKind, id: number | string) => string | undefined;
    /** Tap choices for a kind (the element editor's Action list). */
    actions: (kind: ElemObjKind) => { a: ElemAction; label: string }[];
    /** Copy into targets for a row. */
    intoChoices: (w: GridWhat) => { id: number | string; name: string }[];
    groups: { id: number; name: string }[];
    sequences: { id: number; name: string }[];
    onmake: (r: GridRecipe, place: Place) => void;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let r = $state<GridRecipe>(structuredClone($state.snapshot(start)) as GridRecipe);
  // svelte-ignore state_referenced_locally
  let place = $state<Place>(editing ? 'replace' : 'below');
  let from = $state<string>('');

  // ---- sources (What step 1)
  type Src = { key: string; label: string; w: Pick<GridWhat, 'kind' | 'pool' | 'seq'>; more?: boolean };
  const SRC: Src[] = $derived([
    { key: 'group', label: 'Groups', w: { kind: 'group' } },
    ...PRESET_POOLS.map((p) => ({ key: `preset${p.pool}`, label: `${p.name} presets`, w: { kind: 'preset' as const, pool: p.pool } })),
    { key: 'cue', label: 'Cues of a sequence…', w: { kind: 'cue' }, more: true },
    { key: 'sequence', label: 'Sequences', w: { kind: 'sequence' } },
    { key: 'matricks', label: 'MAtricks', w: { kind: 'matricks' } },
    { key: 'macro', label: 'Macros', w: { kind: 'macro' } },
    { key: 'view', label: 'Views', w: { kind: 'view' } },
  ]);
  const poolName = (w: Pick<GridWhat, 'kind' | 'pool' | 'seq'>) =>
    w.kind === 'preset' ? `${PRESET_POOLS.find((p) => p.pool === w.pool)?.name ?? 'Preset'} presets`
    : w.kind === 'cue' ? `Cues of S ${w.seq} ${sequences.find((s) => s.id === w.seq)?.name ?? ''}`.trim()
    : { group: 'Groups', sequence: 'Sequences', matricks: 'MAtricks', macro: 'Macros', view: 'Views' }[w.kind as string] ?? w.kind;
  const SHORT: Record<ElemObjKind, string> = { group: 'G', preset: 'P', sequence: 'S', cue: 'Q', macro: 'M', view: 'V', matricks: 'MX' };
  const hasWhat = (row: GridRow) => row.what.kind !== 'cue' || row.what.seq !== undefined;
  const newRow = (): GridRow => ({ what: { kind: 'group', ids: [] } });

  // ---- Start from (fills in rows, nothing else)
  const otherGrids = $derived((layout.grids ?? []).filter((g) => g.id !== r.id));
  function startFrom(k: string) {
    from = k;
    if (k === 'empty') r.rows = [newRow()];
    else if (k === 'groups') {
      const pool = PRESET_POOLS.find((p) => p.kind === 'color' && lists({ kind: 'preset', pool: p.pool }).length) ?? PRESET_POOLS.find((p) => lists({ kind: 'preset', pool: p.pool }).length) ?? PRESET_POOLS[3];
      r.rows = groups.map((g) => ({ label: g.name, what: { kind: 'preset', pool: pool.pool, all: true, ids: [] }, onGroup: g.id }));
      r.shape = 'round';
    } else if (k === 'cues') {
      const s = sequences[0];
      r.rows = [{ label: s?.name ?? '', what: { kind: 'cue', seq: s?.id, all: true, ids: [] } }];
      r.shape = 'rect';
    } else {
      const g = otherGrids.find((x) => `grid${x.id}` === k);
      if (g) { const c = structuredClone($state.snapshot(g)) as GridRecipe; r = { ...c, id: r.id, x: r.x, y: r.y }; }
    }
  }
  $effect(() => { if (!r.rows.length && !editing) startFrom('empty'); });

  // ---- What dropdown (step 1 pool, step 2 ticks) + armed pool taps
  let what = $state<{ row: number; at: DOMRect; step: 1 | 2 | 'seq' } | null>(null);
  let filter = $state('');
  function openWhat(i: number, el: HTMLElement) {
    if (what?.row === i) return closeWhat();
    filter = '';
    what = { row: i, at: el.getBoundingClientRect(), step: hasWhat(r.rows[i]) && (r.rows[i].what.all || r.rows[i].what.ids.length) ? 2 : 1 };
    ui.pick = { label: 'What: tap pool objects to add them', take: (words) => takeWords(words) };
    ui.echo = { text: 'Tap objects in any pool window to add them to the row, or tick them in the list', error: false };
  }
  function closeWhat() { if (what) ui.echo = { text: '', error: false }; what = null; if (ui.pick) ui.pick = null; }
  onDestroy(closeWhat);
  function takeWords(words: string): boolean {
    if (!what) return false;
    const o = wordsObj(words);
    if (!o) return false;
    const row = r.rows[what.row];
    const w = row.what;
    const same = w.kind === o.kind && (o.kind !== 'preset' || w.pool === o.pool) && (o.kind !== 'cue' || w.seq === o.seq);
    if (!same) row.what = { kind: o.kind, pool: o.pool, seq: o.seq, ids: [o.id] };
    else toggle(o.id);
    what.step = 2;
    return true;
  }
  function pickSrc(s: Src) {
    if (!what) return;
    if (s.more) { what.step = 'seq'; return; }
    r.rows[what.row].what = { ...s.w, all: true, ids: [] };
    what.step = 2;
  }
  function pickSeq(id: number) {
    if (!what) return;
    r.rows[what.row].what = { kind: 'cue', seq: id, all: true, ids: [] };
    what.step = 2;
  }
  const wRow = $derived(what ? r.rows[what.row] : null);
  const offered = $derived(wRow ? lists(wRow.what) : []);
  const ticked = $derived(wRow ? rowIds(wRow.what, lists).map(String) : []);
  const shown = $derived.by(() => {
    const f = filter.trim();
    if (!f || thruIds(f, offered.map((o) => o.id))) return offered;
    return offered.filter((o) => String(o.id).startsWith(f) || o.name.toLowerCase().includes(f.toLowerCase()));
  });
  function toggle(id: number | string) {
    if (!wRow) return;
    const now = rowIds(wRow.what, lists);
    const on = now.some((x) => String(x) === String(id));
    wRow.what = { ...wRow.what, all: false, ids: on ? now.filter((x) => String(x) !== String(id)) : [...now, id] };
  }
  function typed() {
    if (!wRow) return;
    const ids = thruIds(filter, offered.map((o) => o.id));
    if (ids) { wRow.what = { ...wRow.what, all: false, ids }; filter = ''; }
    else if (shown.length) toggle(shown[0].id);
  }

  // ---- Tap dropdown
  let tap = $state<{ row: number; at: DOMRect; into: boolean } | null>(null);
  const tapRow = $derived(tap ? r.rows[tap.row] : null);
  const tapLabel = (row: GridRow) => {
    const a = row.action ?? 'default';
    const l = actions(row.what.kind).find((x) => x.a === a)?.label ?? a;
    if (a === 'into') return row.into ? `Copy into… ${SHORT[row.what.kind]} ${row.into}` : 'Copy into… (pick target)';
    if (row.what.kind === 'preset' && a === 'default' && row.onGroup !== undefined) return `Call on G ${row.onGroup} ${groups.find((g) => g.id === row.onGroup)?.name ?? ''}`;
    return l;
  };
  const tapChoices = $derived.by(() => {
    if (!tapRow || !tap) return [];
    if (tap.into) return intoChoices(tapRow.what).map((o) => ({ words: String(o.id), no: String(o.id), name: o.name, on: tapRow.into === String(o.id) }));
    const k = tapRow.what.kind;
    const base = actions(k).map((x) => ({ words: x.a, no: '', name: x.label, on: (tapRow.action ?? 'default') === x.a && (k !== 'preset' || x.a !== 'default' || tapRow.onGroup === undefined) }));
    return k === 'preset' ? [...base, ...groups.map((g) => ({ words: `g${g.id}`, no: '', name: `Call on group ${g.id} ${g.name}`, on: (tapRow.action ?? 'default') === 'default' && tapRow.onGroup === g.id }))] : base;
  });
  function pickTap(w: string | null) {
    if (!tapRow || !tap || w == null) { tap = null; return; }
    if (tap.into) { tapRow.into = w; tap = null; return; }
    if (w.startsWith('g')) { tapRow.action = undefined; tapRow.onGroup = Number(w.slice(1)); tap = null; return; }
    tapRow.action = w === 'default' ? undefined : (w as ElemAction);
    tapRow.onGroup = undefined;
    if (w === 'into') { tap = { ...tap, into: true }; return; }
    tapRow.into = undefined;
    tap = null;
  }

  // ---- ⋮ row menu
  let menu = $state<{ row: number; at: DOMRect } | null>(null);
  const mRow = $derived(menu ? r.rows[menu.row] : null);
  function moveRow(d: number) {
    if (!menu) return;
    const i = menu.row, j = i + d;
    if (j < 0 || j >= r.rows.length) return;
    const rows = [...r.rows];
    [rows[i], rows[j]] = [rows[j], rows[i]];
    r.rows = rows;
    menu = null;
  }
  function dupRow() { if (!menu) return; const rows = [...r.rows]; rows.splice(menu.row + 1, 0, structuredClone($state.snapshot(r.rows[menu.row])) as GridRow); r.rows = rows; menu = null; }
  function delRow() { if (!menu) return; r.rows = r.rows.filter((_, k) => k !== menu!.row); menu = null; }

  // ---- preview
  const ready = $derived({ ...r, x: 0, y: 0, rows: r.rows.filter(hasWhat) });
  const prev = $derived(buildGrid({ id: 0, name: '', items: [] }, ready, lists));
  const pb = $derived.by(() => {
    if (!prev.length) return { w: 8, h: 3 };
    return { w: Math.max(6, ...prev.map((i) => i.x + sizeOf(i).w / 2)) + 0.2, h: Math.max(2, ...prev.map((i) => i.y + sizeOf(i).h / 2)) + 0.2 };
  });
  const count = $derived(prev.filter((i) => i.obj).length);
  const short = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);
  const objName = (kind: ElemObjKind, id: number | string) => lists({ kind, pool: kind === 'preset' ? Number(String(id).split('.')[0]) : undefined, seq: kind === 'cue' ? Number(String(id).split('.')[0]) : undefined }).find((o) => String(o.id) === String(id))?.name ?? '';

  function make() {
    const rows = r.rows.filter((row) => hasWhat(row) && rowIds(row.what, lists).length);
    if (!rows.length) { ui.echo = { text: 'Give a row some objects first', error: true }; return; }
    closeWhat();
    onmake({ ...$state.snapshot(r) as GridRecipe, rows: (structuredClone($state.snapshot(r.rows)) as GridRow[]).filter((row) => hasWhat(row) && rowIds(row.what, lists).length) }, place);
  }
  // The maker itself stays: only ✕ / Cancel may lose its rows.
  clearCloses(() => !!what, closeWhat);
  clearCloses(() => !!menu, () => (menu = null), true);
</script>

{#snippet chip(label: string, on: boolean, fn: () => void)}
  <button type="button" class="c" class:on aria-pressed={on} onclick={fn}>{label}</button>
{/snippet}

<!-- A stray tap must not lose the rows: only ✕ / Cancel close. While What is armed, pool windows around stay tappable. -->
<div class="gveil" class:thru={!!what}></div>
<div class="gp" role="dialog" aria-label="Grid of elements">
  <div class="ph"><b>{editing ? `Edit grid ${r.id}` : 'Grid of elements'}</b><span class="dim">into Layout {layout.id}{layout.name && layout.name !== `Layout ${layout.id}` ? ` · ${layout.name}` : ''}</span><span style="flex:1"></span><button type="button" class="c" aria-label="Close" onclick={onclose}><Icon n="close" /></button></div>
  <div class="tabs">
    <span class="dim lbl">Start from</span>
    {@render chip('Empty', from === 'empty', () => startFrom('empty'))}
    {@render chip('Groups × a pool', from === 'groups', () => startFrom('groups'))}
    {@render chip('Cues of a sequence', from === 'cues', () => startFrom('cues'))}
    {#each otherGrids as g (g.id)}{@render chip(`Copy of grid ${g.id}`, from === `grid${g.id}`, () => startFrom(`grid${g.id}`))}{/each}
  </div>
  <div class="body">
    <div class="left">
      <div class="sec">Rows <span class="dim">· each row: what, and what a tap does</span></div>
      <div class="hr"><span>Label</span><span>What</span><span>Tap</span><span></span></div>
      {#each r.rows as row, i (i)}
        {@const ids = hasWhat(row) ? rowIds(row.what, lists) : []}
        <div class="rr">
          <input class="lb2" placeholder="—" bind:value={row.label} aria-label="Row {i + 1} label" />
          <button type="button" class="dd" class:armed={what?.row === i} style="--pc:{poolCol[row.what.kind]}" onclick={(e) => openWhat(i, e.currentTarget)}>
            <span>{hasWhat(row) && (row.what.all || row.what.ids.length) ? whatText(row.what, poolName(row.what), ids) : 'Pick…'}</span><b><Icon n="down" /></b>
          </button>
          <button type="button" class="dd" style="--pc:{poolCol[row.what.kind]}" disabled={!hasWhat(row)} onclick={(e) => { closeWhat(); tap = { row: i, at: e.currentTarget.getBoundingClientRect(), into: false }; }}>
            <span>{tapLabel(row)}</span><b><Icon n="down" /></b>
          </button>
          <button type="button" class="c x" class:on={menu?.row === i} aria-label="Row {i + 1} menu" onclick={(e) => { closeWhat(); menu = { row: i, at: e.currentTarget.getBoundingClientRect() }; }}><Icon n="moreV" /></button>
        </div>
      {/each}
      <div class="rr"><button type="button" class="c add" onclick={() => (r.rows = [...r.rows, newRow()])}>+ Add row</button></div>
      <div class="sec">Look</div>
      <div class="r"><span class="k">Shape</span><div class="o">
        {#each [['rect', 'Rectangle'], ['square', 'Square'], ['round', 'Round']] as [s, l] (s)}{@render chip(l, r.shape === s, () => (r.shape = s as GridShape))}{/each}
        <span class="dim note2">per row in <Icon n="moreV" /></span></div></div>
      <div class="r"><span class="k">Size</span><div class="o">{#each ['s', 'm', 'l'] as t (t)}{@render chip(t.toUpperCase(), r.tile === t, () => (r.tile = t as 's' | 'm' | 'l'))}{/each}</div></div>
      <div class="r"><span class="k">Show</span><div class="o">
        {@render chip('Row labels', r.labels, () => (r.labels = !r.labels))}
        {@render chip('Function label', r.action, () => (r.action = !r.action))}
        {@render chip('Colour edge', r.edge, () => (r.edge = !r.edge))}</div></div>
      <div class="r"><span class="k">Place</span><div class="o">
        {@render chip('Below the rest', place === 'below', () => (place = 'below'))}
        {@render chip('Where I tap', place === 'tap', () => (place = 'tap'))}
        {#if editing}{@render chip(`Replace grid ${r.id}`, place === 'replace', () => (place = 'replace'))}{/if}</div></div>
    </div>
    <div class="right">
      <div class="sec">Preview <span class="dim">· {count} elements</span></div>
      <svg class="pv" viewBox="-0.2 -0.2 {pb.w + 0.2} {pb.h + 0.2}" style="aspect-ratio:{(pb.w + 0.2) / (pb.h + 0.2)}">
        {#each prev as it (it.e)}
          {@const s = sizeOf(it)}
          {#if it.obj}
            {@const col = swatch(it.obj.kind, it.obj.id)}
            {#if it.shape === 'round'}
              <circle cx={it.x} cy={it.y} r={s.w / 2 - 0.04} fill={col ?? '#1c1c1c'} stroke="#3a3a3a" stroke-width="0.03" />
            {:else}
              <rect x={it.x - s.w / 2} y={it.y - s.h / 2} width={s.w} height={s.h} rx="0.06" fill={col ?? '#1c1c1c'} stroke="#3a3a3a" stroke-width="0.03" />
              {#if r.edge}<rect x={it.x - s.w / 2} y={it.y - s.h / 2} width="0.08" height={s.h} fill={poolCol[it.obj.kind]} />{/if}
            {/if}
            {#if !col}<text x={it.x} y={it.y + 0.1} class="pn" text-anchor="middle">{short(objName(it.obj.kind, it.obj.id) || `${SHORT[it.obj.kind]} ${it.obj.id}`, Math.max(3, Math.floor(s.w * 4.5)))}</text>{/if}
          {:else}
            <text x={it.x - s.w / 2} y={it.y + 0.12} class="pl">{short(it.text ?? '', 10)}</text>
          {/if}
        {/each}
      </svg>
      <div class="note">Every row is ordinary elements: change one later in Setup like any other. The grid remembers this recipe: pick one of its elements, then Layout <Icon n="down" /> › Edit grid, or Update grid to add objects stored since (rows set to all of a pool).</div>
      <div style="flex:1"></div>
      <div class="foot"><button type="button" class="c" onclick={onclose}>Cancel</button><button type="button" class="c on big" onclick={make}>{editing ? 'Update grid' : 'Make grid'}</button></div>
    </div>
  </div>
</div>

{#if what && wRow}
  {@const left = Math.max(4, Math.min(innerWidth - 384, what.at.left))}
  {@const below = innerHeight - what.at.bottom > 300}
  <div class="wd" style="left:{left}px;{below ? `top:${what.at.bottom + 2}px` : `bottom:${innerHeight - what.at.top + 2}px`}" role="dialog" aria-label="What">
    {#if what.step === 1}
      <div class="hd"><b>What</b><span style="flex:1"></span><span class="dim">pick a pool</span></div>
      <div class="ls">
        {#each SRC as s (s.key)}
          {@const n = s.more ? null : lists(s.w).length}
          <button type="button" class="opt" style="--pc:{poolCol[s.w.kind]}" class:cur={wRow.what.kind === s.w.kind && (s.w.kind !== 'preset' || wRow.what.pool === s.w.pool)} disabled={n === 0} onclick={() => pickSrc(s)}><span>{s.label}</span><span class="ct">{n ?? '›'}</span></button>
        {/each}
      </div>
    {:else if what.step === 'seq'}
      <div class="hd"><button type="button" class="bk" onclick={() => what && (what.step = 1)}><Icon n="left" />Cues of a sequence</button></div>
      <div class="ls">
        {#each sequences as s (s.id)}<button type="button" class="opt" style="--pc:{poolCol.sequence}" onclick={() => pickSeq(s.id)}><span>{s.id} {s.name}</span><span class="ct">{lists({ kind: 'cue', seq: s.id }).length}</span></button>{:else}<div class="dim none">No sequences stored yet.</div>{/each}
      </div>
    {:else}
      <div class="hd"><button type="button" class="bk" onclick={() => what && (what.step = 1)}><Icon n="left" />{poolName(wRow.what)}</button>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={filter} placeholder="filter, or 4.1 Thru 4.8" autofocus onkeydown={(e) => { if (e.key === 'Enter') typed(); else if (e.key === 'Escape') closeWhat(); }} /></div>
      <div class="ls">
        {#each shown as o (o.id)}
          {@const k = ticked.indexOf(String(o.id))}
          <button type="button" class="opt tk3" style="--pc:{poolCol[wRow.what.kind]}" aria-pressed={k >= 0} onclick={() => toggle(o.id)}>
            <span class="tk" class:on={k >= 0}>{k >= 0 ? '✓' : ''}</span><span class="n">{o.id}</span>
            <span class="nm">{#if swatch(wRow.what.kind, o.id)}<i class="sw" style="background:{swatch(wRow.what.kind, o.id)}"></i>{/if}{o.name || '—'}</span>
            <span class="ct">{k >= 0 ? k + 1 : ''}</span>
          </button>
        {:else}<div class="dim none">{offered.length ? 'nothing matches' : 'nothing stored yet'}</div>{/each}
      </div>
      <div class="ft">
        <button type="button" class:on={!!wRow.what.all} title="Every object of the pool, also ones stored later (Update grid)" onclick={() => wRow && (wRow.what = { ...wRow.what, all: true, ids: [] })}>All</button>
        <button type="button" onclick={() => wRow && (wRow.what = { ...wRow.what, all: false, ids: [] })}>None</button>
        <span class="grow">{wRow.what.all ? 'all, also later ones' : `${ticked.length} ticked · order = tick order`}</span>
        <button type="button" class="on" onclick={closeWhat}>Done</button>
      </div>
      <div class="ft armedline">● Armed: tap objects in any pool window to add them</div>
    {/if}
  </div>
{/if}

{#if tap && tapRow}
  <Dropdown at={tap.at} title={tap.into ? 'Copy into' : 'Tap'} numbers={tap.into} choices={tapChoices} onpick={pickTap} onclose={() => (tap = null)} />
{/if}

{#if menu && mRow}
  {@const left = Math.max(4, Math.min(innerWidth - 324, menu.at.right - 320))}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="wveil" onpointerdown={() => (menu = null)}></div>
  <div class="wd rm" style="left:{left}px;top:{Math.min(menu.at.bottom + 2, innerHeight - 440)}px" role="dialog" aria-label="Row menu">
    <div class="hd"><b>Row {menu.row + 1}{mRow.label ? ` · ${mRow.label}` : ''}</b></div>
    <div class="hd sub">Look for this row</div>
    <div class="mi"><span>Shape</span><div class="o">
      {@render chip('Same', !mRow.shape, () => mRow && (mRow.shape = undefined))}
      {#each [['rect', 'Rect'], ['square', 'Square'], ['round', 'Round']] as [s, l] (s)}{@render chip(l, mRow.shape === s, () => mRow && (mRow.shape = s as GridShape))}{/each}</div></div>
    <div class="mi"><span>Size</span><div class="o">
      {@render chip('Same', !mRow.tile, () => mRow && (mRow.tile = undefined))}
      {#each ['s', 'm', 'l'] as t (t)}{@render chip(t.toUpperCase(), mRow.tile === t, () => mRow && (mRow.tile = t as 's' | 'm' | 'l'))}{/each}</div></div>
    <div class="mi"><span>Appearance</span><AppearanceField value={mRow.appearance} noneLabel="Object's own" onPick={(n) => mRow && (mRow.appearance = n ?? undefined)} /></div>
    <div class="mi"><span>When lit</span><AppearanceField value={mRow.litAppearance} noneLabel="Same" title="Appearance when lit" onPick={(n) => mRow && (mRow.litAppearance = n ?? undefined)} /></div>
    <div class="mi"><span>Row</span><div class="o">
      <button type="button" class="c" disabled={menu.row === 0} title="Move up" aria-label="Move up" onclick={() => moveRow(-1)}><Icon n="up" /></button>
      <button type="button" class="c" disabled={menu.row === r.rows.length - 1} title="Move down" aria-label="Move down" onclick={() => moveRow(1)}><Icon n="down" /></button>
      <button type="button" class="c" title="Duplicate row" aria-label="Duplicate row" onclick={dupRow}><Icon n="duplicate" /></button>
      <button type="button" class="c red" title="Delete row" aria-label="Delete row" onclick={delRow}><Icon n="trash" /></button>
    </div></div>
  </div>
{/if}

<style>
  .gveil { position: fixed; inset: 0; background: #0009; z-index: 50; }
  .gp { position: fixed; z-index: 51; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(1140px, calc(100vw - 16px)); height: min(720px, calc(100vh - 16px));
    background: var(--win); border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; display: flex; flex-direction: column; color: var(--bright); }
  .ph { display: flex; gap: 10px; align-items: center; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--line); }
  .ph b { font-size: 15px; }
  .tabs { display: flex; flex-wrap: wrap; gap: 3px; align-items: center; padding: 6px 12px; border-bottom: 1px solid var(--line); }
  .tabs .lbl { margin-right: 8px; }
  .body { flex: 1; display: flex; min-height: 0; }
  .left { flex: 1.35; overflow: auto; border-right: 1px solid var(--line); }
  .right { flex: 1; display: flex; flex-direction: column; padding: 0 12px 12px; min-width: 0; }
  .sec { padding: 12px 12px 4px; font-size: 11px; letter-spacing: .08em; text-transform: uppercase; color: var(--dim); }
  .sec .dim { text-transform: none; letter-spacing: 0; }
  .hr, .rr { display: grid; grid-template-columns: 90px 1fr 1fr 44px; gap: 4px; padding: 0 12px; }
  .hr { font-size: 11px; color: var(--dim); }
  .rr { align-items: center; padding: 3px 12px; border-bottom: 1px solid #222; min-height: 46px; }
  .rr .add { grid-column: 2; color: #9a9a9a; }
  .lb2 { height: 38px; min-width: 0; padding: 0 8px; background: #1b1b1b; border: 1px solid #3a3a3a; color: var(--bright); font: inherit; font-weight: 600; }
  .r { display: flex; align-items: center; gap: 10px; min-height: 46px; padding: 3px 12px; border-bottom: 1px solid #222; }
  .k { width: 90px; flex: none; }
  .o { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
  .note2 { font-size: 12px; margin-left: 6px; }
  .c { height: 38px; padding: 0 12px; background: #262626; border: 1px solid #3a3a3a; color: #d6d6d6; font: inherit; }
  .c.on { background: var(--sel-bg); border-color: #8a7530; color: #f2d266; }
  .c.big { padding: 0 26px; }
  .dd { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 10px; background: #1b1b1b; border: 1px solid #3a3a3a; border-left: 3px solid var(--pc); min-width: 0; color: var(--bright); font: inherit; text-align: left; }
  .dd span { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dd b { color: var(--dim); font-weight: 400; }
  .dd:disabled { opacity: .5; }
  .armed { outline: 2px solid var(--sel); outline-offset: 1px; }
  .pv { width: 100%; max-height: 52%; background: #0b0b0b; border: 1px solid var(--line); }
  .pv .pn { font: 600 0.26px system-ui; fill: #cfcfcf; }
  .pv .pl { font: 700 0.3px system-ui; fill: #bdbdbd; }
  .note { color: #9a9a9a; font-size: 12px; padding: 8px 2px; line-height: 1.4; }
  .foot { display: flex; justify-content: flex-end; gap: 6px; }
  .gveil.thru { pointer-events: none; background: #0005; }
  .wveil { position: fixed; inset: 0; z-index: 60; }
  .wd { position: fixed; z-index: 61; width: 380px; background: var(--win); border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; display: flex; flex-direction: column; color: var(--bright); }
  .wd.rm { width: 320px; }
  .wd .hd { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border-bottom: 1px solid var(--line); font-size: 12px; }
  .wd .hd.sub { color: var(--dim); text-transform: uppercase; letter-spacing: .06em; font-size: 11px; }
  .wd .hd input { flex: 1; min-width: 0; height: 30px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .bk { background: none; border: 0; color: var(--bright); font: 600 12px system-ui; padding: 0 4px; height: 30px; white-space: nowrap; }
  .ls { max-height: min(420px, 50vh); overflow-y: auto; }
  .opt { display: grid; grid-template-columns: 1fr auto; gap: 8px; align-items: center; width: 100%; height: 36px; padding: 0 8px; background: none; border: 0; border-left: 3px solid var(--pc, transparent);
    border-bottom: 1px solid #1e1e1e; color: var(--bright); font: inherit; text-align: left; }
  .opt:disabled { opacity: .4; }
  .opt.cur { background: var(--sel-bg); color: #f2d266; }
  .c.red { color: #e07070; } .c:disabled { opacity: .4; }
  .tk3 { grid-template-columns: 24px 6ch 1fr auto; }
  .n, .ct { color: var(--dim); font-size: 12px; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tk { width: 18px; height: 18px; border: 1px solid #666; display: grid; place-items: center; font-size: 13px; color: #111; }
  .tk.on { background: var(--sel); border-color: var(--sel); }
  .sw { width: 14px; height: 14px; border-radius: 50%; display: inline-block; vertical-align: -2px; margin-right: 8px; }
  .ft { display: flex; gap: 6px; align-items: center; padding: 6px 8px; border-top: 1px solid var(--line); font-size: 12px; color: #9a9a9a; }
  .ft button { height: 32px; padding: 0 12px; background: #262626; border: 1px solid #3a3a3a; color: #d6d6d6; font: inherit; }
  .ft button.on { background: var(--sel-bg); border-color: #8a7530; color: #f2d266; }
  .ft .grow { flex: 1; padding-left: 4px; }
  .armedline { border-top: none; color: var(--sel); }
  .mi { display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-bottom: 1px solid #1e1e1e; }
  .mi > span { width: 82px; flex: none; }
  .mi .c { height: 32px; padding: 0 8px; }
  .none { padding: 8px; }
</style>
