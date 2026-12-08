<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import { channelOf, valueText } from '../lib/channels';
  import { ui } from '../lib/ui.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { isCell, mainOf, unitAttributes, unitDefault, withCells } from '../lib/fixtureId';
  import type { FixtureId } from '../lib/types';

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
  const tap = (id: FixtureId) => engine.fire({ cmd: 'select', fixtures: [id], mode: 'toggle' });
  // Phaser layer (MA3 shows phaser data in the sheet): which fixtures run the
  // edited phaser, their phase, and the selected step's value, in purple.
  const phOn = $derived(ui.encoderLayer === 'phaser' && !!pe.phaser);
  const phases = $derived(phOn ? pe.phases : new Map<FixtureId, number>());
  const phAttrs = $derived(new Set(phOn ? pe.attrs : []));
  const stepText = $derived.by(() => {
    if (!phOn) return '';
    const s = pe.selStep, v = pe.stepValues;
    return s === null ? v.map((x) => pe.pct(x)).join(' ') : pe.pct(v[s]);
  });
  // Fade / Delay layers: each fixture's own fade and delay (programmer).
  const tmOn = $derived(ui.encoderLayer === 'fade' || ui.encoderLayer === 'delay');
  const timing = $derived(pr?.timing ?? {});
  const sec = (v: number | undefined) => (v === undefined ? '' : `${+v.toFixed(2)}`);
  function cls(r: (typeof rows)[number], a: string) {
    const id = r.id;
    if (!r.attrs.has(a)) return '';
    if (phases.has(id) && phAttrs.has(a)) return 'phc';
    if (prog.get(id)?.has(a)) return 'pg';
    if (inactive.get(id)?.has(a)) return 'pgi';
    const v = engine.seen?.[String(id)]?.[a];
    return v !== undefined && v > 0 ? 'pb' : 'dim';
  }
</script>

<!-- Fixed column widths: live values (a running phaser) must never reflow the table. -->
<table class="m" style="min-width:{56 + 150 + (tmOn ? 128 : 0) + (phOn ? 200 : 0) + columns.length * 72}px">
  <colgroup><col style="width:56px" /><col style="width:150px" />{#if tmOn}<col style="width:64px" /><col style="width:64px" />{/if}{#if phOn}<col style="width:56px" /><col style="width:60px" /><col style="width:84px" />{/if}{#each columns as a (a)}<col style="width:72px" />{/each}</colgroup>
  <thead><tr><th>FID</th><th class="sans">Name</th>{#if tmOn}<th class="pg">Fade</th><th class="pg">Delay</th>{/if}{#if phOn}<th class="phc">Phaser</th><th class="phc">Phase</th><th class="phc">{SHORT[pe.attr] ?? pe.attr} {pe.selStep === null ? 'All' : `${pe.selStep + 1}/${pe.phaser?.steps.length}`}</th>{/if}{#each columns as a}<th>{SHORT[a] ?? a}</th>{/each}</tr></thead>
  <tbody>
    {#each rows as r (r.id)}
      {@const sel = isSel(r.id)}
      {@const off = sel && isOff(r.id)}
      <tr class={sel && !off ? 'hl' : ''} class:cell={r.cell} onclick={() => tap(r.id)}>
        <td class={sel ? (off ? 'yl-dim' : 'yl') : 'dim'}>{r.id}</td>
        <td class="sans {sel ? (off ? 'yl-dim' : 'yl') : ''}">{r.name}</td>
        {#if tmOn}
          {@const tm = timing[String(r.id)] ?? (r.cell ? timing[String(mainOf(r.id))] : undefined)}
          <td class="pg">{sec(tm?.fade)}</td><td class="pg">{sec(tm?.delay)}</td>
        {/if}
        {#if phOn}
          {@const ph = phases.get(r.id)}
          {#if ph !== undefined}<td class="phc">{pe.label}</td><td class="phc">{Math.round(ph)}°</td><td class="phc">{stepText}</td>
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
</style>
