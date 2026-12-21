<script lang="ts">
  // MA3 Content sheet as the Content tab of the Sequence sheet's Values panel
  // (Moriz 20 Dec): what ONE cue does to every fixture. Rows = fixtures,
  // columns = attributes under their feature group. Bright = stored in this
  // cue, dim = tracked from an earlier cue, "Rel" = released here, cyan =
  // a preset (its name). Show Tracked off = only what the cue stores.
  // Tap a value to see where it comes from (cue, line, preset; Show line
  // jumps there); Ctrl/Cmd-tap adds values, Shift-tap a block. Tap a selected
  // value again: the calculator (MA3), whose value, preset, Release, Remove,
  // Block or Extract goes back into the cue's lines (engine track_edit: a
  // plain value is written into the line that holds it). Cue Only keeps the
  // next cue as it was. The selected line of Lines marks the values it sets.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { groupOf, orderAttributes, SHORT } from '../lib/attributes';
  import { cmpFid, parseFid } from '../lib/fixtureId';
  import { calc, type CalcKey } from '../lib/calc.svelte';
  import { fixedHas } from '../lib/presetSteps';
  import { presetAddress } from '../lib/types';
  import { cueNum } from '../lib/execDisplay';

  interface TrackCue {
    number: number;
    own: Record<string, Record<string, number>>;
    tracked: Record<string, Record<string, number>>;
    released: Record<string, string[]>;
    /** Per value: [line index in the cue that set it, preset id of that line]. */
    lines?: Record<string, Record<string, [number, number | null]>>;
    /** For each tracked value, the number of the cue that stored it. */
    source?: Record<string, Record<string, number>>;
  }
  let { sequence, number, tracking = false, tracked = $bindable(true), cueOnly = $bindable(false), line = null, onshowline }: {
    sequence: number; number: number | null; tracking?: boolean; tracked?: boolean; cueOnly?: boolean;
    /** The line selected in Lines: its values get a mark. */
    line?: number | null;
    /** "Show line": the line that set the picked value (cue number, line index). */
    onshowline?: (cue: number, line: number) => void } = $props();
  type Pick = { f: string; a: string };
  let sel = $state<Pick[]>([]);
  let anchor: Pick | null = null;
  let shown = '';
  $effect(() => { const k = `${sequence}:${number}`; if (k !== shown) { shown = k; sel = []; anchor = null; } });
  const picked = $derived(sel.length === 1 ? sel[0] : null);
  const isSel = (f: string, a: string) => sel.some((x) => x.f === f && x.a === a);

  const show = $derived(engine.show);
  let sheet = $state<TrackCue[]>([]);
  $effect(() => {
    const id = sequence;
    void show;
    engine.send({ cmd: 'track_sheet', sequence: id }).then((d) => (sheet = d as TrackCue[])).catch(() => (sheet = []));
  });
  const tc = $derived(sheet.find((c) => c.number === number) ?? null);

  const cols = $derived.by(() => {
    const s = new Set<string>();
    if (tc) for (const part of tracked ? [tc.own, tc.tracked] : [tc.own]) for (const v of Object.values(part)) for (const a of Object.keys(v)) s.add(a);
    if (tc) for (const a of Object.values(tc.released).flat()) s.add(a);
    return orderAttributes(s);
  });
  // Feature group header cells: one per run of attributes in the same group.
  const groups = $derived.by(() => {
    const out: { name: string; span: number }[] = [];
    for (const a of cols) {
      const g = groupOf(a).name;
      if (out.length && out[out.length - 1].name === g) out[out.length - 1].span++;
      else out.push({ name: g, span: 1 });
    }
    return out;
  });
  // First attribute of each feature group -> the group's name.
  const first = $derived(new Map(groups.map((g, i) => [cols[groups.slice(0, i).reduce((n, x) => n + x.span, 0)], g.name])));
  const rows = $derived.by(() => {
    if (!tc) return [];
    const s = new Set<string>([...Object.keys(tc.own), ...Object.keys(tc.released), ...(tracked ? Object.keys(tc.tracked) : [])]);
    return [...s].sort((a, b) => cmpFid(parseFid(a) ?? a, parseFid(b) ?? b));
  });
  const name = (f: string) => {
    const main = Number(String(f).split('.')[0]);
    return show?.fixtures.find((x) => x.id === main)?.name ?? '';
  };
  const presetName = (id: number | null | undefined) => {
    const p = id != null ? show?.presets.find((x) => x.id === id) : undefined;
    return p ? p.name || presetAddress(p) : null;
  };
  function cell(f: string, a: string): { t: string; v: string; p: boolean } {
    if (!tc) return { t: '', v: '', p: false };
    const pn = presetName(tc.lines?.[f]?.[a]?.[1]);
    const o = tc.own[f]?.[a];
    if (o !== undefined) return { t: 'own', v: pn ?? String(Math.round(o * 100)), p: !!pn };
    if (tc.released[f]?.includes(a)) return { t: 'rel', v: 'Rel', p: false };
    const t = tracked ? tc.tracked[f]?.[a] : undefined;
    if (t !== undefined) return { t: 'trk', v: pn ?? String(Math.round(t * 100)), p: !!pn };
    return { t: '', v: '', p: false };
  }
  // Tap = only this value; Ctrl/Cmd = add or take away; Shift = the block
  // from the last tap; tap a selected value again = calculator.
  function tap(e: MouseEvent, f: string, a: string) {
    const k = { f, a };
    if (e.metaKey || e.ctrlKey) { sel = isSel(f, a) ? sel.filter((x) => !(x.f === f && x.a === a)) : [...sel, k]; anchor = k; return; }
    if (e.shiftKey && anchor) {
      const r = [rows.indexOf(anchor.f), rows.indexOf(f)].sort((x, y) => x - y);
      const c = [cols.indexOf(anchor.a), cols.indexOf(a)].sort((x, y) => x - y);
      sel = rows.slice(r[0], r[1] + 1).flatMap((ff) => cols.slice(c[0], c[1] + 1).map((aa) => ({ f: ff, a: aa })));
      return;
    }
    if (isSel(f, a)) { openCalc(e.currentTarget as Element); return; }
    sel = [k]; anchor = k;
  }

  // ---- edits: track_edit per attribute (the fixtures of the selection), one Oops.
  type Value = number | 'release' | 'remove' | 'block' | 'extract' | { preset: number };
  async function put(v: Value) {
    if (number === null || !sel.length) return;
    const byAttr = new Map<string, string[]>();
    for (const x of sel) byAttr.set(x.a, [...(byAttr.get(x.a) ?? []), x.f]);
    const edits = [...byAttr].map(([a, fs]) => ({ op: 'track_edit', sequence, cues: [number], attributes: [a],
      fixtures: fs.map((f) => parseFid(f) ?? f), value: v, ...(cueOnly && tracking ? { cue_only: true } : {}) }));
    try {
      if (edits.length === 1) await engine.send({ cmd: 'edit', ...edits[0] } as never);
      else await engine.send({ cmd: 'edit_batch', edits } as never);
    } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  function openCalc(at: Element) {
    if (!tc || !show || number === null) return;
    const kinds = sel.map((x) => cell(x.f, x.a).t);
    const first = sel[0];
    const own = tc.own[first.f]?.[first.a] ?? tc.tracked[first.f]?.[first.a];
    const attrs = [...new Set(sel.map((x) => x.a))];
    const linked = sel.some((x) => tc!.own[x.f]?.[x.a] !== undefined && tc!.lines?.[x.f]?.[x.a]?.[1] != null);
    const specials: CalcKey[] = [
      { label: 'Full', sub: '100 %', run: () => void put(1) },
      { label: 'Zero', sub: '0 %', run: () => void put(0) },
      { label: 'Release', sub: 'back to default', run: () => void put('release') },
      ...(kinds.some((t) => t === 'own' || t === 'rel') ? [{ label: 'Remove', sub: 'tracks in again', run: () => void put('remove') }] : []),
      ...(kinds.some((t) => t === 'trk') ? [{ label: 'Block', sub: 'store what tracks', run: () => void put('block') }] : []),
      ...(linked ? [{ label: 'Extract', sub: 'preset → values', run: () => void put('extract') }] : []),
    ];
    const presets: CalcKey[] = show.presets.filter((p) => attrs.every((a) => fixedHas(p, a)))
      .map((p) => ({ label: p.name || `Preset ${presetAddress(p)}`, sub: presetAddress(p), run: () => void put({ preset: p.id }) }));
    const nf = new Set(sel.map((x) => x.f)).size;
    calc.open({
      title: attrs.length === 1 ? (SHORT[attrs[0]] ?? attrs[0]) : `${attrs.length} attributes`,
      layer: `Cue ${cueNum(number)}${cueOnly && tracking ? ' · Cue only' : ''}`,
      context: sel.length === 1 ? `${first.f} ${name(first.f)}` : `${nf} fixture${nf === 1 ? '' : 's'} · ${sel.length} values`,
      value: sel.length === 1 && own !== undefined ? Math.round(own * 1000) / 10 : null, min: 0, max: 100, unit: '%',
      specials, presets, anchor: at.getBoundingClientRect(),
      apply: (x) => void put(x / 100),
    });
  }
  // Values the selected line of Lines sets in this cue.
  const fromLine = (f: string, a: string) => line !== null && tc?.own[f]?.[a] !== undefined && tc?.lines?.[f]?.[a]?.[0] === line;

  // Where the picked value comes from: cue, line, preset.
  const from = $derived.by(() => {
    if (!tc || !picked) return null;
    const { f, a } = picked;
    const own = tc.own[f]?.[a] !== undefined;
    const ln = tc.lines?.[f]?.[a];
    if (!ln) return null;
    const cueNo = own ? tc.number : tc.source?.[f]?.[a] ?? tc.number;
    const p = ln[1] != null ? show?.presets.find((x) => x.id === ln[1]) : undefined;
    return { own, cueNo, line: ln[0], preset: p ? `Preset ${presetAddress(p)} ${p.name}` : null };
  });
</script>

<div class="scroll" use:scrollbar>
  <table>
    <thead>
      <!-- One header row, as high as the cue list's: the feature group sits
           small over the first attribute of its group, a line starts each group. -->
      <tr><th class="fx">Fixture</th>{#each cols as a (a)}<th class:gs={first.has(a)}><small>{first.get(a) ?? ''}</small>{SHORT[a] ?? a}</th>{/each}</tr>
    </thead>
    <tbody>
      {#each rows as f (f)}
        <tr>
          <td class="fx"><span class="id">{f}</span> <span class="nm">{name(f)}</span></td>
          {#each cols as a (a)}{@const c = cell(f, a)}<td class="m v {c.t}" class:gs={first.has(a)} class:pre={c.p} class:pk={isSel(f, a)} class:ln={fromLine(f, a)}
            title={c.p ? c.v : undefined} onclick={(e) => tap(e, f, a)}>{c.v}</td>{/each}
        </tr>
      {:else}
        <tr><td class="dim" colspan={cols.length + 1}>{tc ? 'This cue stores nothing.' : 'No cue.'}</td></tr>
      {/each}
    </tbody>
  </table>
</div>
<!-- Bottom bar: where the picked value comes from on the left; Edit, Show
     line and the Content toggles (lit green = on) on the right. -->
<div class="from">
  <span class="info">
    {#if sel.length > 1}<b>{sel.length} values</b> <span class="dim">tap one of them again to edit them together</span>
    {:else if picked && from}<b>{picked.f} {name(picked.f)} · {SHORT[picked.a] ?? picked.a}</b> {from.own ? 'stored in' : 'tracked from'} cue {from.cueNo}, line {from.line + 1}{#if from.preset} · <span class="pn">{from.preset}</span>{/if}
    {:else if picked}<b>{picked.f} {name(picked.f)} · {SHORT[picked.a] ?? picked.a}</b> <span class="dim">{cell(picked.f, picked.a).t === 'rel' ? 'released here' : 'empty · tap again to set a value'}</span>
    {:else}<span class="dim">Tap a value to see where it comes from; tap it again to edit.</span>{/if}
  </span>
  {#if sel.length}<button type="button" class="sl" onclick={(e) => openCalc(e.currentTarget)}>Edit</button>{/if}
  {#if picked && from && onshowline}<button type="button" class="sl" onclick={() => onshowline?.(from.cueNo, from.line)}>Show line</button>{/if}
  <span class="gap"></span>
  {#if tracking}<button type="button" class="sl lit" class:on={cueOnly} aria-pressed={cueOnly} title="Edits keep the next cue as it was (MA3 Cue Only)" onclick={() => (cueOnly = !cueOnly)}>Cue only</button>{/if}
  <button type="button" class="sl lit" class:on={tracked} aria-pressed={tracked} title="Also show what tracks in from earlier cues" onclick={() => (tracked = !tracked)}>Tracked</button>
</div>

<style>
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  /* Columns pack to the left instead of stretching over the panel. */
  table { border-collapse: collapse; width: max-content; }
  th { color: var(--dim); font-weight: 400; text-align: left; padding: 0 10px; height: 30px; white-space: nowrap; position: sticky; top: 0; background: #171717;
    border-bottom: 1px solid var(--line); vertical-align: bottom; padding-bottom: 5px; line-height: 1.1; }
  th small { display: block; font-size: 9px; color: #b8b8b8; text-transform: uppercase; letter-spacing: .04em; min-height: 10px; }
  /* A line where each feature group starts. */
  .gs { border-left: 1px solid #333; }
  td { padding: 0 10px; height: var(--row, 30px); white-space: nowrap; border-bottom: 1px solid #242424; }
  .fx { position: sticky; left: 0; background: #181818; z-index: 1; min-width: 150px; }
  th.fx { z-index: 2; background: #1c1c1c; }
  .id { color: var(--dim); font-variant-numeric: tabular-nums; display: inline-block; min-width: 28px; }
  .nm { color: #d8d8d8; }
  /* Columns as wide as their values (preset names), at least 64 px, at most 220 px. */
  td.v { min-width: 64px; max-width: 220px; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
  .own { color: #f4f4f4; font-weight: 600; }
  .trk { color: #6a6a6a; }
  .rel { color: #e0a050; }
  td.v { cursor: pointer; }
  td.v.pre.own { color: #5fd7f0; }
  td.v.pre.trk { color: #2f7280; }
  td.pk { box-shadow: inset 0 0 0 2px var(--sel); }
  /* Set by the line selected in Lines. */
  td.ln { background: #1d2a2e; }
  .dim { color: var(--dim); }
  .from { flex: none; display: flex; align-items: center; gap: 2px; padding: 4px; min-width: 0; border-top: 1px solid #3a3a3a; background: #1f1f1f; color: #cfcfcf; white-space: nowrap; }
  .from b { color: #f0f0f0; }
  .pn { color: #5fd7f0; }
  .info { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; padding: 0 6px; }
  .gap { width: 10px; flex: none; }
  .sl { flex: none; height: 34px; min-width: 84px; padding: 0 12px; border: 1px solid #3a3a3a; background: #222; color: #e8e8e8; border-radius: 2px; font-size: 12px; }
  /* Toggles: lit green when on (Moriz: lit tiles, not switches). */
  .sl.lit { color: #bdbdbd; }
  .sl.lit.on { background: #16201a; color: var(--run); border-color: var(--run-line); }
</style>
