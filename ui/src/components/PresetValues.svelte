<script lang="ts">
  // The preset's own values as a sheet: one column per attribute, one row per
  // place they are kept (all fixtures, a fixture type, single fixtures = MA3
  // Universal, Global, Selective). Tap a cell to type its value.
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import { cmpFid, mainOf } from '../lib/fixtureId';
  import { FEATURE_GROUPS, SHORT } from '../lib/attributes';
  import { fixedLevels } from '../lib/presetSteps';
  import { embeddedFrom, linkName } from '../lib/presetLinks';
  import type { AttributeValues, Preset } from '../lib/types';
  import { scrollbar } from '../lib/scrollbar';
  import PickDropdown from './PickDropdown.svelte';

  let { p, put }: { p: Preset; put: (f: Partial<Preset>) => void } = $props();
  const lv = $derived(fixedLevels(p));
  type Row = { id: string; no: string; name: string; at: 'shared' | 'types' | 'fixtures'; key: string; vals: AttributeValues };
  const rows = $derived<Row[]>([
    ...(Object.keys(lv.shared).length || (!Object.keys(lv.types).length && !Object.keys(lv.fixtures).length) ? [{ id: 'u', no: '', name: 'All fixtures', at: 'shared' as const, key: '', vals: lv.shared }] : []),
    ...Object.entries(lv.types).map(([t, vals]) => ({ id: `t${t}`, no: '', name: `All ${engine.show?.fixture_types.find((x) => x.id === t)?.name ?? t}`, at: 'types' as const, key: t, vals })),
    ...Object.entries(lv.fixtures).sort((a, b) => cmpFid(a[0] as never, b[0] as never)).map(([f, vals]) => ({ id: `f${f}`, no: f, name: engine.show?.fixtures.find((x) => x.id === mainOf(f as never))?.name ?? '', at: 'fixtures' as const, key: f, vals })),
  ]);
  const every = FEATURE_GROUPS.flatMap((g) => g.attributes);
  const attrs = $derived(every.filter((a) => rows.some((r) => r.vals[a] !== undefined)));
  const free = $derived((p.kind === 'all' ? every : FEATURE_GROUPS.find((g) => g.kind === p.kind)?.attributes ?? every).filter((a) => !attrs.includes(a)));
  function write(r: Row, a: string, v: number | null) {
    const content = structuredClone($state.snapshot(p.content)) as Preset['content'];
    const map = (i: number) => { const s = content.steps[i]; return r.at === 'shared' ? s.values : ((s[r.at] ??= {})[r.key] ??= {}); };
    const i = Math.max(0, content.steps.findIndex((_, k) => map(k)[a] !== undefined));
    if (v === null) delete map(i)[a]; else map(i)[a] = v;
    put({ content });
  }
  const pct = (v: number) => String(Math.round(v * 1000) / 10);
  const edit = (r: Row, a: string, el: Element) => calc.open({ title: a, context: r.no ? `${r.no} ${r.name}` : r.name, value: r.vals[a] === undefined ? null : +pct(r.vals[a]), min: 0, max: 100, unit: '%', anchor: el.getBoundingClientRect(),
    apply: (v) => write(r, a, v / 100), clear: r.vals[a] === undefined ? undefined : { label: 'Remove', run: () => write(r, a, null) } });
  let add = $state<DOMRect | null>(null);
</script>

<div class="pv" use:scrollbar>
  <table>
    <thead><tr><th class="f">Values for</th>{#each attrs as a (a)}<th>{SHORT[a] ?? a}</th>{/each}<th class="ad">{#if free.length}<button type="button" onclick={(e) => (add = e.currentTarget.getBoundingClientRect())}>+ Attribute</button>{/if}</th></tr></thead>
    <tbody>
      {#each rows as r (r.id)}
        <tr><td class="f">{#if r.no}<b>{r.no}</b>{/if}{r.name}</td>
          {#each attrs as a (a)}{@const src = p.embeds?.length ? embeddedFrom(engine.show!, p, r.at, r.key, a) : undefined}<td class="v"><button type="button" class:em={src} title={src && `Comes from Preset ${linkName(src)}. Type a value to make it this preset's own.`} aria-label="{r.name} {a}" onclick={(e) => edit(r, a, e.currentTarget)}>{#if r.vals[a] !== undefined}<i style="width:{r.vals[a] * 100}%"></i>{pct(r.vals[a])}{#if src}<small>{src.name}</small>{/if}{/if}</button></td>{/each}<td></td></tr>
      {/each}
    </tbody>
  </table>
  {#if !attrs.length}<p>No values yet. Add an attribute, or store into this preset.</p>{/if}
</div>
{#if add}<PickDropdown at={add} onclose={() => (add = null)} spec={{ title: 'Add attribute', numbers: false, choices: free.map((a) => ({ words: a, no: '', name: a, on: false })), onpick: (a) => a && write(rows[0], a, 0.5) }} />{/if}

<style>
  .pv { flex: 1; min-width: 0; min-height: 0; overflow: auto; background: #101010; }
  table { width: 100%; border-collapse: separate; border-spacing: 0; font-size: 14px; }
  th { position: sticky; top: 0; z-index: 1; height: 38px; background: #1a1a1a; color: #b8b8b8; font-size: 12px; font-weight: 600; text-align: right; padding: 0 12px; }
  /* Many attributes (All presets): the values scroll sideways, the names stay. */
  .f { position: sticky; left: 0; z-index: 1; text-align: left; padding: 0 14px; white-space: nowrap; box-shadow: 1px 0 0 #000; } th.f { z-index: 2; }
  td { height: 44px; background: #232323; border-bottom: 1px solid #101010; }
  td b { display: inline-block; min-width: 36px; }
  .v { padding: 0; width: 96px; min-width: 76px; border-left: 1px solid #101010; }
  .v button { position: relative; width: 100%; height: 43px; border: 0; background: #2b2b2b; color: var(--sel); font: 600 15px var(--mono); text-align: right; padding: 0 12px; }
  .v .em { color: #fff; line-height: 1.15; } .v small { display: block; max-width: 110px; margin-left: auto; font: 11px system-ui, sans-serif; color: #b8b8b8; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; } .v .em i { background: #8a8a8a; }
  .v i { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--sel); opacity: .7; }
  .ad { padding: 0; width: 110px; } .ad button { width: 100%; height: 38px; border: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 12px; }
  p { padding: 14px; color: #a8a8a8; }
</style>
