<script lang="ts">
  // MAgic points of a preset: first row = first fixture, last row = last
  // fixture. A point is another preset (white values, linked) or own values
  // (yellow). Below: what a row of fixtures gets, with the preset's MAtricks.
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import { FEATURE_GROUPS, SHORT } from '../lib/attributes';
  import { followed } from '../lib/presetMatricks';
  import { presetPicture } from '../lib/presetPicture';
  import { beam, css, isMagic, magicOf, mainAttr, oneSet, partsOf, pointValues, setMagic, spreadOver, type Parts, type Point, type Src } from '../lib/presetMagic';
  import { presetAddress, presetNumber, type AttributeValues, type Matricks, type Preset, type PresetKind } from '../lib/types';
  import { scrollbar } from '../lib/scrollbar';
  import Icon from './Icon.svelte';
  import PickDropdown, { type PickSpec } from './PickDropdown.svelte';
  import PresetPicture from './PresetPicture.svelte';

  let { p, m }: { p: Preset; m: Matricks } = $props();
  const show = $derived(engine.show!);
  const points = $derived(magicOf(show, p)?.points ?? []);
  const vals = $derived(points.map((q) => pointValues(show, q)));
  const set = (list: Point[]) => setMagic(p, { on: true, points: list });
  const swap = (i: number, q: Point) => set(points.map((x, k) => (k === i ? q : x)));

  const every = FEATURE_GROUPS.flatMap((g) => g.attributes);
  const attrs = $derived.by(() => {
    const used = every.filter((a) => vals.some((v) => v[a] !== undefined));
    return used.length ? used : (FEATURE_GROUPS.find((g) => g.kind === p.kind)?.attributes.slice(0, 2) ?? ['Dimmer']);
  });
  const place = (i: number) => (i === 0 ? 'First' : i === points.length - 1 ? 'Last' : `${Math.round((i * 100) / (points.length - 1))} %`);
  const src = (q: Point | Src) => ('preset' in q ? show.presets.find((x) => x.id === q.preset) : undefined);
  const pct = (v: number) => String(Math.round(v * 1000) / 10);
  const edit = (i: number, a: string, el: Element) => calc.open({ title: a, context: `Point ${i + 1}`, value: vals[i][a] === undefined ? null : +pct(vals[i][a]), min: 0, max: 100, unit: '%', anchor: el.getBoundingClientRect(),
    apply: (v) => swap(i, { values: { ...vals[i], [a]: v / 100 } }) });

  let pick = $state<{ at: DOMRect; i: number | null } | null>(null);
  const spec = (i: number | null): PickSpec => {
    const q = i === null ? undefined : points[i];
    const from: AttributeValues = i === null ? (vals.length ? { ...vals[vals.length - 1] } : Object.fromEntries(attrs.map((a) => [a, 0.5]))) : { ...vals[i] };
    return { title: i === null ? 'Add point' : `Point ${i + 1}`, none: true, noneLabel: 'Own values', noneOn: !!q && 'values' in q, tiles: true,
      choices: show.presets.filter((x) => x.kind === p.kind && x.id !== p.id && !isMagic(show, x) && !followed(show, x)).sort((a, b) => presetNumber(a) - presetNumber(b))
        .map((x) => ({ words: String(x.id), no: presetAddress(x), name: x.name, on: !!q && 'preset' in q && q.preset === x.id, pic: presetPicture(show, x) })),
      onpick: (w) => { const n: Point = w === null ? { values: from } : { preset: Number(w) }; if (i === null) set([...points, n]); else swap(i, n); } };
  };

  // All pool: a column per feature group, each point picks a preset of that pool.
  const all = $derived(p.kind === 'all');
  const parts = $derived(all ? points.map((q) => partsOf(show, q)) : []);
  const groups = $derived(FEATURE_GROUPS.filter((f) => parts.some((x) => x[f.kind])));
  const setPart = (i: number, k: PresetKind, s: Src | null) => { const x: Parts = { ...parts[i] }; if (s) x[k] = s; else delete x[k]; swap(i, { parts: x }); };
  let cell = $state<{ at: DOMRect; i: number; k: PresetKind } | null>(null);
  const start = (k: PresetKind): AttributeValues => Object.fromEntries((k === 'color' ? ['ColorR', 'ColorG', 'ColorB'] : FEATURE_GROUPS.find((f) => f.kind === k)!.attributes.slice(0, k === 'position' ? 2 : 1)).map((a) => [a, 0.5]));
  const cellSpec = (i: number, k: PresetKind): PickSpec => {
    const q = parts[i]?.[k], name = FEATURE_GROUPS.find((f) => f.kind === k)!.name;
    return { title: `${name}, point ${i + 1}`, none: true, noneLabel: 'Own values', noneOn: !!q && 'values' in q, tiles: true, actions: q ? [{ label: 'Leave empty', run: () => { cell = null; setPart(i, k, null); } }] : [],
      choices: show.presets.filter((x) => x.kind === k && !isMagic(show, x) && Object.keys(oneSet(x)).length).sort((a, b) => presetNumber(a) - presetNumber(b))
        .map((x) => ({ words: String(x.id), no: presetAddress(x), name: x.name, on: !!q && 'preset' in q && q.preset === x.id, pic: presetPicture(show, x) })),
      onpick: (w) => setPart(i, k, w === null ? { values: q ? pointValues(show, q) : start(k) } : { preset: Number(w) }) };
  };
  let more = $state<DOMRect | null>(null);
  const moreSpec = (): PickSpec => ({ title: 'Add to the range', numbers: false, choices: FEATURE_GROUPS.filter((f) => !groups.includes(f)).map((f) => ({ words: f.kind, no: '', name: f.name, on: false })),
    onpick: (w) => { const k = w as PresetKind; if (!w) return; set((points.length ? parts : [{}, {}] as Parts[]).map((x) => ({ parts: { ...x, [k]: { values: start(k) } } }))); } });
  const addAll = () => set([...points, { parts: { ...(parts[parts.length - 1] ?? { dimmer: { values: { Dimmer: 1 } } }) } }]);

  const H = 49;
  let g = $state<{ i: number; y: number; dy: number } | null>(null);
  function drop() {
    if (!g) return;
    const to = Math.max(0, Math.min(points.length - 1, g.i + Math.round(g.dy / H))), list = [...points];
    if (to !== g.i) { list.splice(to, 0, ...list.splice(g.i, 1)); set(list); }
    g = null;
  }

  let n = $state(12);
  const out = $derived(vals.length ? spreadOver(vals, m, n) : []);
  const main = $derived(mainAttr(vals));
  // Position draws a beam (in its colour and brightness, for All presets).
  const swings = $derived(mainAttr(vals.map((v) => Object.fromEntries(Object.entries(v).filter(([a]) => a === 'Pan' || a === 'Tilt')))));
</script>

<div class="pm">
  <div class="list" use:scrollbar>
    <table class:all>
      <thead>{#if all}<tr><th class="w">Place</th>{#each groups as f (f.kind)}<th class="f">{f.name}</th>{/each}<th class="p2" colspan="2"><button type="button" onclick={(e) => (more = e.currentTarget.getBoundingClientRect())}>+ Type</button></th></tr>{:else}<tr><th class="w">Place</th><th class="f">Point</th>{#each attrs as a (a)}<th>{SHORT[a] ?? a}</th>{/each}<th class="k"></th><th class="k"></th></tr>{/if}</thead>
      <tbody>
        {#each points as q, i (i)}
          {@const s = src(q)}{@const pic = s && presetPicture(show, s)}{@const c = css(vals[i])}
          <tr class:drag={g?.i === i} style={g?.i === i ? `transform:translateY(${g.dy}px)` : ''}>
            <td class="w">{place(i)}</td>
            {#if all}{#each groups as f (f.kind)}
              {@const t = parts[i][f.kind]}{@const s = t && src(t)}{@const pic = s && presetPicture(show, s)}{@const tv = t ? pointValues(show, t) : {}}{@const c = css(tv)}
              <td class="f"><button type="button" class:blank={!t} title={t ? undefined : 'Runs from the point before to the point after'} onclick={(e) => (cell = { at: e.currentTarget.getBoundingClientRect(), i, k: f.kind })}>
                {#if pic}<span class="pp"><PresetPicture {pic} uid="mg{i}{f.kind}" fill /></span>{:else if c}<span class="pp sw" style="background:{c}"></span>{/if}
                <span class="nm" class:own={t && !s}>{s ? s.name : t ? Object.values(tv).map((x) => Math.round(x * 100)).join(' ') : 'runs through'}</span></button></td>
            {/each}{:else}
            <td class="f"><button type="button" onclick={(e) => (pick = { at: e.currentTarget.getBoundingClientRect(), i })}>
              {#if pic}<span class="pp"><PresetPicture {pic} uid="mg{i}" fill /></span>{:else if c}<span class="pp sw" style="background:{c}"></span>{/if}
              <span class="nm" class:own={!s}>{#if s}<b>{presetAddress(s)}</b>{s.name}{:else}Own values{/if}</span><Icon n="down" size={12} /></button></td>
            {#each attrs as a (a)}<td class="v"><button type="button" class:own={!s} aria-label="Point {i + 1} {a}" onclick={(e) => edit(i, a, e.currentTarget)}>{vals[i][a] === undefined ? '' : pct(vals[i][a])}</button></td>{/each}{/if}
            <td class="k"><button type="button" aria-label="Remove point {i + 1}" onclick={() => set(points.filter((_, k) => k !== i))}><Icon n="close" size={14} /></button></td>
            <td class="k"><button type="button" class="gr" aria-label="Move point {i + 1}" onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); g = { i, y: e.clientY, dy: 0 }; }}
              onpointermove={(e) => { if (g) g = { ...g, dy: e.clientY - g.y }; }} onpointerup={drop} onpointercancel={() => (g = null)}><Icon n="menu" /></button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <button type="button" class="add" onclick={(e) => (all ? addAll() : (pick = { at: e.currentTarget.getBoundingClientRect(), i: null }))}>+ Add point</button>
  </div>
  <h3 class="ph"><i>Preview</i>{#each [4, 8, 12, 24] as k (k)}<button type="button" class:on={n === k} aria-pressed={n === k} onclick={() => (n = k)}>{k}</button>{/each}<i class="r">fixtures</i></h3>
  <div class="prev" class:many={n > 12}>
    {#each out as v, i (i)}
      {@const c = css(v)}{@const a = swings ?? main}{@const lit = v.Dimmer ?? 1}
      <div class="fx">
        <span class="box" style={c && !swings && v.Dimmer === undefined ? `background:${c}` : ''}>
          {#if swings}{@const [x, y] = beam(v[swings], 62)}<svg viewBox="0 0 100 74" preserveAspectRatio="xMidYMid meet" aria-hidden="true"><path d="M50 8L{50 + x} {8 + y}" style={c ? `stroke:${c}` : ''} opacity={0.12 + 0.88 * lit} /><circle cx="50" cy="8" r="7" /></svg>
          {:else if v.Dimmer !== undefined}<i style="height:{v.Dimmer * 100}%;{c ? `background:${c}` : ''}"></i>{:else if !c && main}<i style="height:{v[main] * 100}%"></i>{/if}</span>
        <span class="no">{i + 1}</span>{#if a && (all ? v.Dimmer !== undefined : !c)}<span class="val">{Math.round(v[all ? 'Dimmer' : a] * 100)}</span>{/if}
      </div>
    {:else}<p>Add two or more points.</p>{/each}
  </div>
</div>
{#if cell}<PickDropdown at={cell.at} spec={() => (cell ? cellSpec(cell.i, cell.k) : moreSpec())} onclose={() => (cell = null)} />{/if}
{#if more}<PickDropdown at={more} spec={moreSpec} onclose={() => (more = null)} />{/if}
{#if pick}<PickDropdown at={pick.at} spec={() => spec(pick?.i ?? null)} onclose={() => (pick = null)} />{/if}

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
