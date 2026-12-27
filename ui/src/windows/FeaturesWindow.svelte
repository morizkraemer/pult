<script lang="ts">
  // MA3 sMArt: a pool filled by the fixture files. Its tiles are the channel
  // sets (gobos, colours, shutter, prism) of the selection; a tap puts the
  // value in the programmer. Unlike MA3 every attribute of the feature group
  // shows at once, one category each (Moriz, 27 Dec); only when they don't
  // fit, tabs in the first row jump to a category.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { focus } from '../lib/focus.svelte';
  import { FEATURE_GROUPS, SHORT } from '../lib/attributes';
  import { channelOf, rangeAt } from '../lib/channels';
  import { expandUnits, unitDefault } from '../lib/fixtureId';
  import { featureGroup, featureLayout, featureSections, type FeatureSection } from '../lib/features';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { ChannelRange } from '../lib/types';
  import { scrollbar } from '../lib/scrollbar';
  import PresetPicture from '../components/PresetPicture.svelte';
  import PickDropdown, { type PickSpec } from '../components/PickDropdown.svelte';
  import Icon from '../components/Icon.svelte';

  let { id, settings = {}, head }: { id: string; settings?: WindowSettings; head: PoolHead } = $props();

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const sel = $derived(snap?.state.programmer.selection ?? []);
  const every = $derived(settings.group === 'all');
  const group = $derived(featureGroup(settings.group, ui.featureGroup));
  const all = $derived<FeatureSection[]>(!show ? [] : every ? FEATURE_GROUPS.flatMap((g) => featureSections(show, sel, g)) : featureSections(show, sel, group));

  // The category picked here or on the encoder bar (its focused encoder), whichever was last.
  let picked = $state('');
  const single = $derived(head.h === 1);
  // One row high: no room for categories, only the picked one.
  const one = $derived(all.find((s) => s.attr === picked) ?? all[0]);
  const sections = $derived(single ? (one ? [one] : []) : all);
  const lay = $derived(featureLayout(sections.map((s) => s.sets.length), head.w, head.h));
  const name = (a: string) => SHORT[a] ?? a;

  /** The channel sets the selected fixtures are in now. */
  function nowIn(a: string): Set<string> {
    const out = new Set<string>();
    if (show) for (const u of expandUnits(show, sel, a)) {
      const k = String(u), v = snap?.selection?.live?.[k]?.[a] ?? snap?.state.programmer.values[k]?.[a] ?? unitDefault(show, u, a);
      const r = v === undefined ? undefined : rangeAt(channelOf(show, u, a), v);
      if (r) out.add(r.name);
    }
    return out;
  }
  const now = $derived(new Map(sections.map((s) => [s.attr, nowIn(s.attr)])));
  const nowText = (a: string) => { const n = now.get(a); return !n?.size ? '' : n.size > 1 ? 'mixed' : [...n][0]; };
  const tap = (attribute: string, r: ChannelRange) => engine.fire({ cmd: 'set_channel_set', attribute, name: r.name });

  /** Grid cell of tile i of category k. */
  function cell(k: number, i: number): string {
    const per = head.w - 1;
    if (single) return `grid-area:${Math.floor(i / per) + 1}/${(i % per) + 2}`;
    const top = lay.at[k].row + 1;
    return lay.side ? `grid-area:${top + Math.floor(i / per)}/${(i % per) + 2}` : `grid-area:${top + Math.floor((i + 1) / head.w)}/${((i + 1) % head.w) + 1}`;
  }
  /** A category's name: its rows of the first column, under the title for the first one. */
  function label(k: number): string {
    const { row, rows } = lay.at[k];
    return !lay.side ? `grid-area:${row + 1}/1` : row === 0 ? `grid-area:2/1/span ${rows - 1}/2` : `grid-area:${row + 1}/1/span ${rows}/2`;
  }

  // ---- tabs: jump to a category; the lit one is the tapped one while it shows, else the top one.
  let box = $state<HTMLElement>();
  let top = $state(0);
  const pitch = () => (box ? (box.clientHeight + 2) / head.h : 1);
  const measure = () => { if (box) top = box.scrollTop / pitch(); };
  const visible = (k: number) => !!lay.at[k] && lay.at[k].row + lay.at[k].rows > top + 1.01 && lay.at[k].row < top + head.h - 0.01;
  const current = $derived.by(() => {
    const p = sections.findIndex((s) => s.attr === picked);
    return p >= 0 && visible(p) ? p : Math.max(0, sections.findIndex((_, k) => visible(k)));
  });
  function go(a: string) {
    picked = a;
    const k = sections.findIndex((s) => s.attr === a);
    if (k >= 0 && lay.tabs) box?.scrollTo({ top: (lay.at[k].row - 1) * pitch() });
  }
  let last = '';
  $effect(() => {
    const f = focus.cur?.id ?? '';
    if (f === last) return;
    last = f;
    if (f.startsWith('enc:')) go(f.slice(4));
  });

  // As many tabs as there is room for (two cells hold three); else one key that opens the list.
  const tabsFit = $derived(sections.length <= Math.floor((head.w - 1) * 1.5));
  let dd = $state<DOMRect | null>(null);
  const spec = (): PickSpec => ({ title: every ? 'Features' : group.name, numbers: false,
    choices: sections.map((s, k) => ({ words: s.attr, no: '', name: name(s.attr), on: k === current, note: nowText(s.attr) })),
    onpick: (w) => { if (w) go(w); } });
  const mark = $derived(single && one ? name(one.attr) : every ? 'All' : group.name);
  const why = $derived(!sel.length ? 'Select fixtures' : !all.length ? `Nothing to pick in ${every ? 'this selection' : group.name}: turn the encoders` : '');
</script>

<div class="wb pool feat" class:tabbed={lay.tabs} bind:this={box} onscroll={measure} use:scrollbar style="--w:{head.w};--h:{head.h}">
  <div class="g">
    <button type="button" class="tile title" aria-label="Features: tap for settings, drag to move" onpointerdown={head.move}>
      <span class="n"><Icon n="menu" /><i>{mark}</i></span><span class="l">Features</span>
    </button>
    {#if why && head.w > 1}<p class="why">{why}</p>{/if}
    {#if lay.tabs && head.w > 1}
      <div class="tabs">
        {#if tabsFit}
          {#each sections as s, k (s.attr)}<button type="button" class:on={k === current} onclick={() => go(s.attr)}><b>{name(s.attr)}</b></button>{/each}
        {:else}
          <button type="button" class="on" onclick={(e) => (dd = e.currentTarget.getBoundingClientRect())}><b>{name(sections[current].attr)} <Icon n="down" /></b></button>
        {/if}
      </div>
    {/if}
    {#each sections as s, k (s.attr)}
      {#if !single}<div class="cat" style={label(k)}><span class="in"><b>{name(s.attr)}</b><span>{nowText(s.attr)}</span></span></div>{/if}
      {#each s.sets as r, i (r.name)}
        <button type="button" class="tile f" class:sel={now.get(s.attr)?.has(r.name)} style={cell(k, i)} title={r.name} onclick={() => tap(s.attr, r)}>
          {#if r.image || r.color}<PresetPicture pic={r.image ? { kind: 'gobo', src: r.image, tint: '#ffffff' } : { kind: 'color', bands: [r.color!] }} uid="{id}-{k}-{i}" />{/if}
          <span class="n">{i + 1}</span><span class="l">{r.name}</span>
        </button>
      {/each}
    {/each}
  </div>
</div>
{#if dd}<PickDropdown {spec} at={dd} onclose={() => (dd = null)} />{/if}

<style>
  .feat { height: 100%; position: relative; container-type: size; overflow: hidden auto; scroll-snap-type: y proximity; }
  .g { display: grid; gap: 2px; --rh: calc((100cqh - (var(--h) - 1) * 2px) / var(--h));
    grid-template-columns: repeat(var(--w), minmax(0, 1fr)); grid-auto-rows: var(--rh); }
  .tabbed { scroll-padding-top: calc(100cqh / var(--h)); }
  .g .tile { border-radius: 0; scroll-snap-align: start; position: relative; }
  .title { grid-area: 1 / 1; border: 0; background: var(--pool-c); padding: 6px 6px 5px 8px; cursor: grab; touch-action: none; }
  .g .title { position: sticky; top: 0; z-index: 3; }
  .title .n { font-family: inherit; font-size: 12px; line-height: 1; color: rgba(255, 255, 255, .7); display: flex; justify-content: space-between; }
  .title .n i { font: 9px var(--mono); }
  .title .l { color: #fff; font-weight: 700; letter-spacing: -.2px; font-size: clamp(7px, calc((100cqw / var(--w) - 17px) / 4.6), 13px); text-overflow: clip; }
  .tabs { grid-area: 1 / 2 / 2 / -1; position: sticky; top: 0; z-index: 3; display: flex; gap: 2px; background: #000; }
  .tabs button { flex: 1 1 0; min-width: 0; border: 0; border-bottom: 3px solid #333; border-radius: 0; background: #1f1f1f; color: #c8c8c8; padding: 0 4px; }
  .tabs b { display: block; font-size: 12px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tabs .on { border-bottom-color: var(--sel); background: #2c2c2c; color: #fff; }
  .cat { background: #1c2925; min-width: 0; }
  .cat .in { display: flex; flex-direction: column; gap: 2px; padding: 6px 4px 0 8px; position: sticky; top: calc(100cqh / var(--h)); }
  .cat b { font-size: 12px; font-weight: 600; color: #fff; }
  .cat span span { font-size: 10px; color: #a3b5ae; }
  .cat b, .cat span span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .f:not(.sel) { background: #363636; border-color: #363636; color: var(--bright); }
  .f .l { white-space: normal; overflow-wrap: anywhere; line-height: 1.15; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  /* With a picture: as preset tiles, the name over the disc, under it in a small cell. */
  .f:has(> :global(.pic)) { container-type: size; }
  .f:has(> :global(.pic)) .n { position: relative; }
  .f:has(> :global(.pic)) .l { position: relative; align-self: stretch; margin: auto 0; text-align: center; font-weight: 600; color: #fff;
    text-shadow: 0 0 2px #000, 0 0 2px #000, 0 0 3px #000; font-size: clamp(9px, 20cqh, 13px); line-height: 1.05; }
  @container (height < 56px) {
    .f:has(> :global(.pic)) .l { margin: auto -3px 0; white-space: nowrap; display: block; font-size: 9.5px; }
  }
  .why { grid-area: 1 / 2 / 2 / -1; margin: 0; padding: 8px 10px; font-size: 12px; color: var(--dim); }
</style>
