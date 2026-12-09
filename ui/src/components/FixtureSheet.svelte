<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import { channelOf, valueText } from '../lib/channels';
  import { ui } from '../lib/ui.svelte';
  import { attributes as phaserAttributes, linePhaser } from '../lib/phaser';
  import { attrBpm, phaserOf, stepBar, stepsText, unitPhase, unitStepValues } from '../lib/steps';
  import { isCell, mainOf, unitAttributes, unitDefault, withCells } from '../lib/fixtureId';
  import type { FixtureId } from '../lib/types';
  import { listSelect, rangeOf, type ListSelectOptions } from '../lib/listSelect';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const selection = $derived(new Set<FixtureId>(snap?.state.programmer.selection ?? []));
  const pr = $derived(snap?.state.programmer);
  const prog = $derived(show && pr ? programmerAttributes(show, pr.lines, pr.values) : new Map());
  const inactive = $derived(show && pr ? programmerAttributes(show, pr.inactive_lines ?? [], pr.inactive_values ?? {}) : new Map());
  // Next / Prev stepping (MAtricks): only part of the selection is active.
  const active = $derived(new Set<FixtureId>(snap?.selection?.active ?? pr?.selection ?? []));

  // One row per unit, MA3 style: the fixture, then its cells (301.1 …)
  // indented under it. A fixture with cells but no channels of its own still
  // gets a row, to select the whole fixture.
  const rows = $derived.by(() => {
    if (!show) return [];
    const out: { id: FixtureId; name: string; cell: boolean; attrs: Set<string> }[] = [];
    for (const f of [...show.fixtures].sort((a, b) => a.id - b.id)) {
      for (const id of withCells(show, f.id)) {
        const cell = isCell(id);
        out.push({ id, name: cell ? `${f.name} ${String(id).split('.')[1]}` : f.name, cell, attrs: new Set(unitAttributes(show, id)) });
      }
    }
    return out;
  });
  const columns = $derived(orderAttributes(rows.flatMap((r) => [...r.attrs])));
  // A cell counts as selected when it or its fixture is.
  const isSel = (id: FixtureId) => selection.has(id) || (isCell(id) && selection.has(mainOf(id)));
  const isOff = (id: FixtureId) => !active.has(id) && !(isCell(id) && active.has(mainOf(id)));
  // Shared list gestures (lib/listSelect): tap toggles a fixture (MA3), a
  // drag adds every row it passes in drag order, Shift adds the range from
  // the last tapped row.
  const byKey = $derived(new Map(rows.map((r) => [String(r.id), r.id])));
  const ids = (keys: string[]) => keys.map((k) => byKey.get(k)).filter((x): x is FixtureId => x !== undefined);
  let anchor: string | null = null;
  const sheetSel: ListSelectOptions = {
    order: () => rows.map((r) => String(r.id)),
    tap: (k, m) => {
      if (m.range && anchor) engine.fire({ cmd: 'select', fixtures: ids(rangeOf(rows.map((r) => String(r.id)), anchor, k)), mode: 'add' });
      else engine.fire({ cmd: 'select', fixtures: ids([k]), mode: 'toggle' });
      anchor = k;
    },
    drag: (_range, added) => { if (added.length) engine.fire({ cmd: 'select', fixtures: ids(added), mode: 'add' }); anchor = added.at(-1) ?? anchor; },
  };
  // MA3 shows programmer steps in the sheet: for the feature group's first
  // attribute that a programmer phaser moves, each fixture's values per step
  // (the current step lit in the header), its speed and its phase, purple.
  const stepAttr = $derived.by(() => {
    if (!show || !pr) return null;
    for (const a of ui.featureGroup.attributes) {
      if (pr.lines.some((l) => { const p = linePhaser(show, l); return !!p && phaserAttributes(p).includes(a); })) return a;
    }
    return null;
  });
  const phOn = $derived(!!stepAttr);
  const sb = $derived(stepBar(pr, snap?.selection?.phaser_steps));
  // Worked out once per programmer change, not per cell and frame: the
  // snapshot comes 25 times a second and the sheet can hold many units.
  type PhRow = { steps: string; speed: string; phase: string };
  let phCache: { key: string; map: Map<string, PhRow> } = { key: '', map: new Map() };
  const phMap = $derived.by(() => {
    if (!show || !stepAttr || !pr) return new Map<string, PhRow>();
    const key = JSON.stringify([pr.lines, pr.phaser_step, pr.all_steps, stepAttr, show.fixtures.length]);
    if (key === phCache.key) return phCache.map;
    const map = new Map<string, PhRow>();
    for (const r of rows) {
      if (!r.attrs.has(stepAttr)) continue;
      const hit = phaserOf(show, pr, r.id, stepAttr);
      if (!hit) continue;
      const ch = channelOf(show, r.id, stepAttr);
      map.set(String(r.id), {
        steps: stepsText(unitStepValues(show, pr, r.id, stepAttr), (v) => valueText(ch, v)),
        speed: `${+attrBpm(hit.p, stepAttr).toFixed(1)}`,
        phase: `${Math.round(unitPhase(hit.p, hit.line, r.id, hit.index, hit.count, stepAttr))}°`,
      });
    }
    phCache = { key, map };
    return map;
  });
  const phRow = (id: FixtureId) => phMap.get(String(id));
  const phAttrs = $derived(new Set(stepAttr ? [stepAttr] : []));
  // Fade / Delay layers: each fixture's own fade and delay (programmer).
  const tmOn = $derived(ui.encoderLayer === 'fade' || ui.encoderLayer === 'delay');
  const timing = $derived(pr?.timing ?? {});
  const sec = (v: number | undefined) => (v === undefined ? '' : `${+v.toFixed(2)}`);
  function cls(r: (typeof rows)[number], a: string) {
    const id = r.id;
    if (!r.attrs.has(a)) return '';
    if (phAttrs.has(a) && phRow(id)) return 'phc';
    if (prog.get(id)?.has(a)) return 'pg';
    if (inactive.get(id)?.has(a)) return 'pgi';
    const v = engine.seen?.[String(id)]?.[a];
    return v !== undefined && v > 0 ? 'pb' : 'dim';
  }
</script>

<!-- Fixed column widths: live values (a running phaser) must never reflow the table. -->
<table class="m" style="min-width:{56 + 150 + (tmOn ? 128 : 0) + (phOn ? 228 : 0) + columns.length * 72}px">
  <colgroup><col style="width:56px" /><col style="width:150px" />{#if tmOn}<col style="width:64px" /><col style="width:64px" />{/if}{#if phOn}<col style="width:120px" /><col style="width:52px" /><col style="width:56px" />{/if}{#each columns as a (a)}<col style="width:72px" />{/each}</colgroup>
  <thead><tr><th>FID</th><th class="sans">Name</th>{#if tmOn}<th class="pg">Fade</th><th class="pg">Delay</th>{/if}{#if phOn}<th class="phc">{SHORT[stepAttr!] ?? stepAttr} steps · {sb.text}</th><th class="phc">BPM</th><th class="phc">Phase</th>{/if}{#each columns as a}<th>{SHORT[a] ?? a}</th>{/each}</tr></thead>
  <tbody use:listSelect={sheetSel}>
    {#each rows as r (r.id)}
      {@const sel = isSel(r.id)}
      {@const off = sel && isOff(r.id)}
      <tr class={sel && !off ? 'hl' : ''} class:cell={r.cell} data-sel={String(r.id)}>
        <td class={sel ? (off ? 'yl-dim' : 'yl') : 'dim'}>{r.id}</td>
        <td class="sans {sel ? (off ? 'yl-dim' : 'yl') : ''}">{r.name}</td>
        {#if tmOn}
          {@const tm = timing[String(r.id)] ?? (r.cell ? timing[String(mainOf(r.id))] : undefined)}
          <td class="pg">{sec(tm?.fade)}</td><td class="pg">{sec(tm?.delay)}</td>
        {/if}
        {#if phOn}
          {@const ph = phRow(r.id)}
          {#if ph}<td class="phc st">{ph.steps}</td><td class="phc">{ph.speed}</td><td class="phc">{ph.phase}</td>
          {:else}<td></td><td></td><td></td>{/if}
        {/if}
        {#each columns as a}
          {@const v = engine.seen?.[String(r.id)]?.[a]}
          <td class={v === undefined && r.attrs.has(a) ? 'df' : cls(r, a)}>{r.attrs.has(a) && show ? valueText(channelOf(show, r.id, a), v ?? unitDefault(show, r.id, a)) : ''}</td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .sans { font-family: system-ui, sans-serif; }
  .df { color: #4a4a4a; }
  .yl-dim { color: #8a7530; }
  tr { cursor: pointer; }
  table { table-layout: fixed; font-variant-numeric: tabular-nums; }
  th { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  td { padding: 7px 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  tr.cell td:nth-child(-n+2) { padding-left: 16px; }
  td.st { background: #1a1622; }
</style>
