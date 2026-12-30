<script lang="ts">
  // The points of a range preset (MA3 MAgic): first row = first fixture, last row = last
  // fixture. A point is another preset (white values, linked) or own values
  // (yellow). Below: what a row of fixtures gets, with the preset's MAtricks.
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import { FEATURE_GROUPS, SHORT } from '../lib/attributes';
  import { presetPicture } from '../lib/presetPicture';
  import { beam, canLink, css, emptyPoint, mainAttr, partValues, pointValues, rangeUnit, setPart, spreadOver, unitValues } from '../lib/presetRange';
  import { presetAddress, presetNumber, type AttributeValues, type Matricks, type Preset, type PresetKind, type PresetRange, type RangePoint } from '../lib/types';
  import { scrollbar } from '../lib/scrollbar';
  import Icon from './Icon.svelte';
  import PickDropdown, { type PickSpec } from './PickDropdown.svelte';
  import PresetPicture from './PresetPicture.svelte';

  let { p, m, put }: { p: Preset; m: Matricks; put: (r: PresetRange) => void } = $props();
  const show = $derived(engine.show!);
  const points = $derived(p.range?.points ?? []);
  const vals = $derived(points.map(pointValues));
  const set = (list: RangePoint[]) => put({ on: true, points: $state.snapshot(list) as RangePoint[] });
  const put1 = (i: number, k: PresetKind, to: number | AttributeValues | null) => set(points.map((q, j) => (j === i ? setPart(q, k, to) : q)));
  const from = (q: RangePoint, k: PresetKind) => { const id = q.from?.[k]; return id === undefined ? undefined : show.presets.find((x) => x.id === id); };

  const every = FEATURE_GROUPS.flatMap((g) => g.attributes);
  const attrs = $derived.by(() => {
    const used = every.filter((a) => vals.some((v) => v[a] !== undefined));
    return used.length ? used : (FEATURE_GROUPS.find((g) => g.kind === p.kind)?.attributes.slice(0, 2) ?? ['Dimmer']);
  });
  const place = (i: number) => (i === 0 ? 'First' : i === points.length - 1 ? 'Last' : `${Math.round((i * 100) / (points.length - 1))} %`);
  const pct = (v: number) => String(Math.round(v * 1000) / 10);
  const edit = (i: number, k: PresetKind, a: string, now: AttributeValues, at: DOMRect) => calc.open({ title: a, context: `Point ${i + 1}`, value: now[a] === undefined ? null : +pct(now[a]), min: 0, max: 100, unit: '%', anchor: at,
    apply: (v) => put1(i, k, { ...now, [a]: v / 100 }) });

  // All pool: a column per feature group, each cell a preset of that pool, own values, or empty (runs through).
  const all = $derived(p.kind === 'all');
  const groups1 = $derived(FEATURE_GROUPS.filter((f) => f.kind === p.kind));
  const groups = $derived(FEATURE_GROUPS.filter((f) => points.some((q) => partValues(q, f.kind))));
  const start = (k: PresetKind): AttributeValues => Object.fromEntries((k === 'color' ? ['ColorR', 'ColorG', 'ColorB'] : FEATURE_GROUPS.find((f) => f.kind === k)!.attributes.slice(0, k === 'position' ? 2 : 1)).map((a) => [a, 0.5]));

  // One list for every cell: `i` null = a new point.
  let cell = $state<{ at: DOMRect; i: number | null; k: PresetKind } | null>(null);
  const pick = (e: MouseEvent & { currentTarget: Element }, i: number | null, k: PresetKind) => (cell = { at: e.currentTarget.getBoundingClientRect(), i, k });
  const spec = (i: number | null, k: PresetKind, at: DOMRect): PickSpec => {
    const q = i === null ? undefined : points[i], now = q && partValues(q, k), on = q?.from?.[k], name = FEATURE_GROUPS.find((f) => f.kind === k)?.name;
    const to = (v: number | AttributeValues) => (i === null ? set([...points, setPart(emptyPoint(), k, v)]) : put1(i, k, v));
    return { title: i === null ? 'Add point' : all ? `${name}, point ${i + 1}` : `Point ${i + 1}`, none: true, noneLabel: 'Own values', noneOn: !!now && on === undefined, tiles: true,
      actions: all && now && i !== null ? [...(on === undefined ? Object.keys(now).map((a) => ({ label: `Change ${a} (${pct(now[a])})`, run: () => edit(i, k, a, now, at) })) : []), { label: 'Leave empty', run: () => put1(i, k, null) }] : [],
      choices: show.presets.filter((x) => x.kind === k && x.id !== p.id && canLink(x)).sort((a, b) => presetNumber(a) - presetNumber(b))
        .map((x) => ({ words: String(x.id), no: presetAddress(x), name: x.name, on: on === x.id, pic: presetPicture(show, x) })),
      onpick: (w) => to(w !== null ? Number(w) : now && Object.keys(now).length ? now : points.length && i === null && Object.keys(vals[points.length - 1]).length ? { ...vals[points.length - 1] } : start(k)) };
  };
  let more = $state<DOMRect | null>(null);
  const moreSpec = (): PickSpec => ({ title: 'Add to the range', numbers: false, choices: FEATURE_GROUPS.filter((f) => !groups.includes(f)).map((f) => ({ words: f.kind, no: '', name: f.name, on: false })),
    onpick: (w) => { if (!w) return; const k = w as PresetKind; set((points.length ? points : [emptyPoint(), emptyPoint()]).map((q) => setPart(q, k, start(k)))); } });
  const addAll = () => set([...points, points.length ? points[points.length - 1] : setPart(emptyPoint(), 'dimmer', { Dimmer: 1 })]);

  const H = 49;
  let g = $state<{ i: number; y: number; dy: number } | null>(null);
  function drop() {
    if (!g) return;
    const to = Math.max(0, Math.min(points.length - 1, g.i + Math.round(g.dy / H))), list = [...points];
    if (to !== g.i) { list.splice(to, 0, ...list.splice(g.i, 1)); set(list); }
    g = null;
  }

  let n = $state(12);
  // Drawn for one fixture, so wheel slots show their colour.
  const unit = $derived(rangeUnit(show, points));
  const seen = $derived(points.map((q) => unitValues(show, q, unit)));
  const out = $derived(seen.length ? spreadOver(seen, m, n) : []);
  const main = $derived(mainAttr(seen));
  // Position draws a beam (in its colour and brightness, for All presets).
  const swings = $derived(mainAttr(seen.map((v) => Object.fromEntries(Object.entries(v).filter(([a]) => a === 'Pan' || a === 'Tilt')))));
</script>

<div class="pm">
  <div class="list" use:scrollbar>
    <table class:all>
      <thead>{#if all}<tr><th class="w">Place</th>{#each groups as f (f.kind)}<th class="f">{f.name}</th>{/each}<th class="p2" colspan="2"><button type="button" onclick={(e) => (more = e.currentTarget.getBoundingClientRect())}>+ Type</button></th></tr>{:else}<tr><th class="w">Place</th><th class="f">Point</th>{#each attrs as a (a)}<th>{SHORT[a] ?? a}</th>{/each}<th class="k"></th><th class="k"></th></tr>{/if}</thead>
      <tbody>
        {#each points as q, i (i)}
          <tr class:drag={g?.i === i} style={g?.i === i ? `transform:translateY(${g.dy}px)` : ''}>
            <td class="w">{place(i)}</td>
            {#each all ? groups : groups1 as f (f.kind)}
              {@const v = partValues(q, f.kind)}{@const s = from(q, f.kind)}{@const pic = s && presetPicture(show, s)}{@const c = v && css(v, show, unit)}
              <td class="f"><button type="button" class:blank={!v} title={v ? undefined : 'Runs from the point before to the point after'} onclick={(e) => pick(e, i, f.kind)}>
                {#if pic}<span class="pp"><PresetPicture {pic} uid="rg{i}{f.kind}" fill /></span>{:else if c}<span class="pp sw" style="background:{c}"></span>{/if}
                <span class="nm" class:own={v && !s}>{#if s}{#if !all}<b>{presetAddress(s)}</b>{/if}{s.name}{:else if !v}runs through{:else if all}{Object.values(v).map((x) => Math.round(x * 100)).join(' ')}{:else}Own values{/if}</span>{#if !all}<Icon n="down" size={12} />{/if}</button></td>
              {#if !all}{#each attrs as a (a)}<td class="v"><button type="button" class:own={!s} aria-label="Point {i + 1} {a}" onclick={(e) => edit(i, p.kind, a, v ?? {}, e.currentTarget.getBoundingClientRect())}>{v?.[a] === undefined ? '' : pct(v[a])}</button></td>{/each}{/if}
            {/each}
            <td class="k"><button type="button" aria-label="Remove point {i + 1}" onclick={() => set(points.filter((_, k) => k !== i))}><Icon n="close" size={14} /></button></td>
            <td class="k"><button type="button" class="gr" aria-label="Move point {i + 1}" onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); g = { i, y: e.clientY, dy: 0 }; }}
              onpointermove={(e) => { if (g) g = { ...g, dy: e.clientY - g.y }; }} onpointerup={drop} onpointercancel={() => (g = null)}><Icon n="menu" /></button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <button type="button" class="add" onclick={(e) => (all ? addAll() : pick(e, null, p.kind))}>+ Add point</button>
  </div>
  <h3 class="ph"><i>Preview</i>{#each [4, 8, 12, 24] as k (k)}<button type="button" class:on={n === k} aria-pressed={n === k} onclick={() => (n = k)}>{k}</button>{/each}<i class="r">fixtures</i></h3>
  <div class="prev" class:many={n > 12}>
    {#each out as v, i (i)}
      {@const c = css(v, show, unit)}{@const a = swings ?? main}{@const lit = v.Dimmer ?? 1}
      <div class="fx">
        <span class="box" style={c && !swings && v.Dimmer === undefined ? `background:${c}` : ''}>
          {#if swings}{@const [x, y] = beam(v[swings], 62)}<svg viewBox="0 0 100 74" preserveAspectRatio="xMidYMid meet" aria-hidden="true"><path d="M50 8L{50 + x} {8 + y}" style={c ? `stroke:${c}` : ''} opacity={0.12 + 0.88 * lit} /><circle cx="50" cy="8" r="7" /></svg>
          {:else if v.Dimmer !== undefined}<i style="height:{v.Dimmer * 100}%;{c ? `background:${c}` : ''}"></i>{:else if !c && main}<i style="height:{v[main] * 100}%"></i>{/if}</span>
        <span class="no">{i + 1}</span>{#if a && (all ? v.Dimmer !== undefined : !c)}<span class="val">{Math.round(v[all ? 'Dimmer' : a] * 100)}</span>{/if}
      </div>
    {:else}<p>Add two or more points.</p>{/each}
  </div>
</div>
{#if cell}<PickDropdown at={cell.at} spec={() => (cell ? spec(cell.i, cell.k, cell.at) : moreSpec())} onclose={() => (cell = null)} />{/if}
{#if more}<PickDropdown at={more} spec={moreSpec} onclose={() => (more = null)} />{/if}

<style>
  .pm { container-type: size; flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .list { flex: 1; min-height: 0; overflow: auto; background: #101010; }
  table { width: 100%; border-collapse: separate; border-spacing: 0; font-size: 14px; }
  th { position: sticky; top: 0; z-index: 2; height: 38px; background: #1a1a1a; color: #b8b8b8; font-size: 12px; font-weight: 600; text-align: right; padding: 0 12px; white-space: nowrap; }
  td { height: 48px; background: #232323; border-bottom: 1px solid #101010; padding: 0; }
  tr.drag { position: relative; z-index: 3; } tr.drag td { background: #333; }
  .w { width: 62px; padding: 0 0 0 14px; text-align: left; font-size: 13px; color: #c4c4c4; }
  .f { text-align: left; } th.f { padding-left: 12px; }
  td button { width: 100%; height: 48px; border: 0; border-radius: 0; background: none; color: var(--bright); font: inherit; }
  .f button { display: flex; align-items: center; gap: 10px; padding: 0 12px; text-align: left; background: #2b2b2b; font-size: 15px; font-weight: 600; }
  .f .nm { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; } .f b { font: 12px var(--mono); color: #b0b0b0; margin-right: 8px; }
  .own { color: var(--sel); }
  .pp { position: relative; flex: none; width: 34px; height: 34px; } .sw { border-radius: 50%; }
  .v { width: 74px; border-left: 1px solid #101010; } .v button { font: 600 15px var(--mono); text-align: right; padding: 0 12px; } .v button.own { color: var(--sel); }
  .k { width: 46px; border-left: 1px solid #101010; } .k button { display: grid; place-items: center; padding: 0; color: #c4c4c4; } .gr { touch-action: none; cursor: grab; }
  h3 { margin: 0; flex: none; height: 51px; display: flex; align-items: center; gap: 2px; background: #1e1e1e; border-top: 3px solid #55407a; font-size: 15px; font-weight: 700; color: #fff; }
  h3 i { flex: 1 1 0; font-style: normal; padding: 0 14px; } h3 .r { font-size: 12px; font-weight: 400; color: #b0b0b0; padding: 0 8px; }
  h3 button { align-self: stretch; min-width: 56px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 14px; font-weight: 600; }
  h3 .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .prev { flex: none; height: 96px; display: flex; gap: 3px; padding: 6px 12px; background: #101010; }
  .prev.many { gap: 1px; }
  .fx { flex: 1 1 0; min-width: 0; display: flex; flex-direction: column; align-items: center; gap: 3px; font: 11px/1.2 var(--mono); }
  .box { position: relative; flex: 1; min-height: 0; width: 100%; background: #242424; overflow: hidden; display: flex; align-items: flex-end; }
  .box i { width: 100%; background: #f2f2f2; } .box svg { width: 100%; height: 100%; }
  .box path { stroke: var(--phaser); stroke-width: 6; stroke-linecap: round; fill: none; } .box circle { fill: #d8d8d8; }
  .add { width: 100%; height: 48px; border: 0; border-radius: 0; background: #1c1c1c; color: #fff; font: inherit; font-size: 14px; font-weight: 600; text-align: left; padding: 0 14px; }
  .no { color: #a8a8a8; } .val { color: #fff; } .many .val { font-size: 10px; }
  p { margin: auto; color: #a8a8a8; }
  .all .f { min-width: 118px; } .all .f button { border-left: 1px solid #101010; gap: 8px; padding: 0 10px; font-size: 14px; } .all .blank { color: #8f8f8f; font-weight: 400; background: #1c1c1c; }
  .p2 { padding: 0; } .p2 button { width: 100%; height: 38px; border: 0; border-radius: 0; background: #2a2a2a; color: #fff; font: 600 13px inherit; font-family: inherit; }
  /* Short pop-up: a thin strip without its line, then only the points. */
  @container (height < 350px) { .ph { display: none; } .prev { height: 52px; padding: 6px 12px; } .no, .val { display: none; } }
  @container (height < 220px) { .prev { display: none; } }
</style>
