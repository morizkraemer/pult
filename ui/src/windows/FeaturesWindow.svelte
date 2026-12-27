<script lang="ts">
  // MA3 sMArt: a pool filled by the fixture files. Its tiles are the channel
  // sets (gobos, colours, shutter, prism) of one attribute of the selection;
  // a tap puts the value in the programmer. The bottom row picks the
  // attribute. Follows the encoder bar, or stays on one feature group.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { focus } from '../lib/focus.svelte';
  import { SHORT } from '../lib/attributes';
  import { channelOf, rangeAt } from '../lib/channels';
  import { expandUnits, unitDefault } from '../lib/fixtureId';
  import { featureGroup, featureSets, groupAttributes } from '../lib/features';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Picture } from '../lib/presetPicture';
  import type { Tile } from '../lib/types';
  import { scrollbar } from '../lib/scrollbar';
  import Pool from '../components/Pool.svelte';
  import PresetPicture from '../components/PresetPicture.svelte';
  import PickDropdown, { type PickSpec } from '../components/PickDropdown.svelte';

  let { id, settings = {}, head }: { id: string; settings?: WindowSettings; head: PoolHead } = $props();

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const sel = $derived(snap?.state.programmer.selection ?? []);
  const group = $derived(featureGroup(settings.group, ui.featureGroup));
  const attrs = $derived(show ? groupAttributes(show, sel, group) : []);
  const setsOf = (a: string) => (show ? featureSets(show, sel, a) : []);

  // The attribute picked here, or on the encoder bar (its focused encoder), whichever was last.
  let picked = $state('');
  $effect(() => { const f = focus.cur?.id; if (f?.startsWith('enc:')) picked = f.slice(4); });
  const attr = $derived(attrs.includes(picked) ? picked : attrs.find((a) => setsOf(a).length) ?? attrs[0]);
  const sets = $derived(attr ? setsOf(attr) : []);

  /** The channel set each selected fixture is in now. */
  function nowIn(a: string): Set<string> {
    const out = new Set<string>();
    if (show) for (const u of expandUnits(show, sel, a)) {
      const k = String(u), v = snap?.selection?.live?.[k]?.[a] ?? snap?.state.programmer.values[k]?.[a] ?? unitDefault(show, u, a);
      const r = v === undefined ? undefined : rangeAt(channelOf(show, u, a), v);
      if (r) out.add(r.name);
    }
    return out;
  }
  const lit = $derived(attr ? nowIn(attr) : new Set<string>());
  const nowText = (a: string) => { const n = [...nowIn(a)]; return n.length > 1 ? 'mixed' : n[0] ?? ''; };

  const tiles = $derived<Tile[]>(sets.map((s, i) => ({ id: i + 1, label: s.name, state: lit.has(s.name) ? 'sel' : '' })));
  const pic = (t: Tile): Picture | undefined => {
    const r = sets[t.id - 1]?.range;
    return r?.image ? { kind: 'gobo', src: r.image, tint: '#ffffff' } as Picture : r?.color ? { kind: 'color', bands: [r.color] } as Picture : undefined;
  };
  function tap(n: number) {
    const r = sets[n - 1]?.range;
    if (r && attr) engine.fire({ cmd: 'set_attribute', attribute: attr, value: (r.from + r.to) / 2 });
  }

  // The attribute row is the window's last grid row; a one-row window has none (it follows the encoder bar).
  const bar = $derived(head.h > 1 && attrs.length > 0);
  // As many keys as there is room for (two cells hold three); more attributes: one key that opens the list.
  const fits = $derived(attrs.length <= Math.max(1, Math.floor(head.w * 1.5)));
  let dd = $state<{ make: () => PickSpec; at: DOMRect } | null>(null);
  const spec = (): PickSpec => ({ title: group.name, numbers: false,
    choices: attrs.map((a) => ({ words: a, no: '', name: SHORT[a] ?? a, on: a === attr, note: setsOf(a).length ? nowText(a) : 'no channel sets' })),
    onpick: (w) => { if (w) picked = w; } });
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));
  const why = $derived(!sel.length ? 'Select fixtures' : !attrs.length ? `No ${group.name} in this selection` : !sets.length ? `${SHORT[attr] ?? attr} has no channel sets: turn its encoder` : '');
</script>

{#snippet picture(t: Tile)}{@const p = pic(t)}{#if p}<PresetPicture pic={p} uid="{id}-f{t.id}" />{/if}{/snippet}

<div class="feat" style="--h:{head.h}">
  <div class="wb pool body" use:scrollbar>
    <Pool title="Features" bare fixed showEmpty={false} {tiles} {columns} onTap={tap} picture={picture}
      head={{ ...head, h: bar ? head.h - 1 : head.h, title: 'Features', mark: head.h === 1 && attr ? SHORT[attr] ?? attr : group.name }} />
    {#if why}<p class="why" style="left:calc({100 / head.w}% + 10px)">{why}</p>{/if}
  </div>
  {#if bar}
    <div class="attrs">
      {#if fits}
        {#each attrs as a (a)}
          <button type="button" class:on={a === attr} class:none={!setsOf(a).length} onclick={() => (picked = a)}><b>{SHORT[a] ?? a}</b>{#if nowText(a)}<span>{nowText(a)}</span>{/if}</button>
        {/each}
      {:else}
        <button type="button" class="on" onclick={(e) => (dd = { make: spec, at: e.currentTarget.getBoundingClientRect() })}><b>{SHORT[attr] ?? attr} ▾</b><span>{nowText(attr)}</span></button>
      {/if}
    </div>
  {/if}
</div>
{#if dd}<PickDropdown spec={dd.make} at={dd.at} onclose={() => (dd = null)} />{/if}

<style>
  .feat { height: 100%; display: flex; flex-direction: column; }
  .body { flex: 1; min-height: 0; position: relative; container-type: size; overflow: hidden auto; scroll-snap-type: y proximity; }
  .attrs { flex: none; height: calc((100% - (var(--h) - 1) * 2px) / var(--h)); margin-top: 2px; display: flex; gap: 2px; }
  .attrs button { flex: 1 1 0; min-width: 0; border: 0; border-top: 2px solid #3a3a3a; border-radius: 0; background: #1f1f1f; color: #c8c8c8; padding: 0 4px;
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; }
  .attrs b { font-size: 12px; font-weight: 600; }
  .attrs b, .attrs span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .attrs span { font-size: 10px; color: #8c8c8c; }
  .attrs .on { border-top-color: var(--sel); background: #2c2c2c; color: #fff; }
  .attrs .none:not(.on) { color: #6a6a6a; }
  .why { position: absolute; right: 8px; top: 8px; margin: 0; font-size: 12px; color: var(--dim); }
</style>
