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
  // Big rigs (1000 units) used to draw every row: 25 000 cells re-checked
  // on each 25 Hz snapshot cost a third of a core and 60-150 ms stalls. Past
  // VIRTUAL rows only the rows in view (plus a margin) are drawn; spacer rows
  // keep the scroll height. Rows are all one height (one line, nowrap).
  const VIRTUAL = 150, MARGIN = 15;
  let tbody: HTMLElement | undefined = $state();
  let span = $state({ a: 0, b: VIRTUAL });
  const ROW_H = 31; // CSS px, see tr[data-sel] below
  const virtual = $derived(rows.length > VIRTUAL);
  const shown = $derived(virtual ? rows.slice(span.a, span.b) : rows);
  function scrollBox(): HTMLElement | null {
    for (let p = tbody?.parentElement ?? null; p; p = p.parentElement) {
      const o = getComputedStyle(p).overflowY;
      if (o === 'auto' || o === 'scroll') return p;
    }
    return null;
  }
  function measure() {
    const sc = scrollBox();
    const tr = tbody?.querySelector<HTMLElement>('tr[data-sel]');
    if (!sc || !tbody || !tr) return;
    // Every row is ROW_H CSS px (style below); window zoom scales client px.
    const px = tr.getBoundingClientRect().height;
    if (!px) return;
    const box = sc.getBoundingClientRect(), top = tbody.getBoundingClientRect().top;
    const first = Math.max(0, Math.floor((box.top - top) / px));
    const n = Math.ceil(box.height / px);
    // Only move the drawn span when the view gets near its edge.
    if (first >= span.a + 2 && first + n <= span.b - 2 && span.b - span.a <= n + 4 * MARGIN) return;
    const a = Math.max(0, first - MARGIN), b = Math.min(rows.length, first + n + MARGIN);
    if (a !== span.a || b !== span.b) span = { a, b };
  }
  $effect(() => {
    if (!virtual || !tbody) return;
    const sc = scrollBox();
    if (!sc) return;
    let raf = 0;
    const on = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; measure(); }); };
    sc.addEventListener('scroll', on, { passive: true });
    const ro = new ResizeObserver(on);
    ro.observe(sc);
    on();
    return () => { sc.removeEventListener('scroll', on); ro.disconnect(); cancelAnimationFrame(raf); };
  });
  // Rows added or removed (patch change): re-measure.
  $effect(() => { if (virtual) { void rows.length; queueMicrotask(measure); } });
  const padTop = $derived(virtual ? span.a * ROW_H : 0);
  const padBottom = $derived(virtual ? Math.max(0, rows.length - span.b) * ROW_H : 0);
  const nCols = $derived(2 + (tmOn ? 2 : 0) + (phOn ? 3 : 0) + columns.length);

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
  <tbody use:listSelect={sheetSel} bind:this={tbody}>
    {#if padTop}<tr class="pad" aria-hidden="true"><td colspan={nCols} style="height:{padTop}px"></td></tr>{/if}
    {#each shown as r (r.id)}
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
    {#if padBottom}<tr class="pad" aria-hidden="true"><td colspan={nCols} style="height:{padBottom}px"></td></tr>{/if}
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
  tr.pad td { padding: 0; border: 0; }
  /* One fixed height so rows out of view can be stood in for by spacers (rows were 30.1 or 30.6 px by content). */
  tr[data-sel] { height: 31px; }
</style>
