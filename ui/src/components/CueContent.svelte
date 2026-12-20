<script lang="ts">
  // MA3 Content sheet as a panel of the Sequence sheet (Moriz 20 Dec: a
  // Lines / Content toggle, not its own window): what ONE cue does to every
  // fixture. Rows = fixtures, columns = attributes under their feature
  // group. Bright = stored in this cue, dim = tracked from an earlier cue,
  // "Rel" = released here. Show Tracked off = only what the cue stores.
  // Read-only for now (data from track_sheet); tap a value to see the cue,
  // line and preset it comes from, Show line jumps to that line.
  import { engine } from '../lib/engine.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { groupOf, orderAttributes, SHORT } from '../lib/attributes';
  import { cmpFid, parseFid } from '../lib/fixtureId';

  interface TrackCue {
    number: number;
    own: Record<string, Record<string, number>>;
    tracked: Record<string, Record<string, number>>;
    released: Record<string, string[]>;
    /** Per value: [line index in its cue, preset id of that line]. */
    lines?: Record<string, Record<string, [number, number | null]>>;
    source?: Record<string, Record<string, number>>;
  }
  let { sequence, number, tracked = true, onshowline }: { sequence: number; number: number | null; tracked?: boolean;
    /** "Show line": the line that set the picked value (cue number, line index). */
    onshowline?: (cue: number, line: number) => void } = $props();
  import { presetAddress } from '../lib/types';
  let picked = $state<{ f: string; a: string } | null>(null);
  $effect(() => { void number; picked = null; });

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
      <tr class="g"><th class="fx" rowspan="2">Fixture</th>{#each groups as g, i (i)}<th colspan={g.span}>{g.name}</th>{/each}</tr>
      <tr>{#each cols as a (a)}<th class="m">{SHORT[a] ?? a}</th>{/each}</tr>
    </thead>
    <tbody>
      {#each rows as f (f)}
        <tr>
          <td class="fx"><span class="id">{f}</span> <span class="nm">{name(f)}</span></td>
          {#each cols as a (a)}{@const c = cell(f, a)}<td class="m v {c.t}" class:pre={c.p} class:pk={picked?.f === f && picked?.a === a}
            onclick={() => (picked = c.t && c.t !== 'rel' ? { f, a } : null)}>{c.v}</td>{/each}
        </tr>
      {:else}
        <tr><td class="dim" colspan={cols.length + 1}>{tc ? 'This cue stores nothing.' : 'No cue.'}</td></tr>
      {/each}
    </tbody>
  </table>
</div>
{#if picked && from}
  <div class="from">
    <b>{picked.f} {name(picked.f)} · {SHORT[picked.a] ?? picked.a}</b>
    <span>{from.own ? 'stored in' : 'tracked from'} cue {from.cueNo}, line {from.line + 1}{#if from.preset} · <span class="pn">{from.preset}</span>{/if}</span>
    <span style="flex:1"></span>
    {#if onshowline}<button type="button" class="sl" onclick={() => onshowline?.(from.cueNo, from.line)}>Show line</button>{/if}
  </div>
{/if}

<style>
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  table { border-collapse: collapse; width: max-content; min-width: 100%; }
  th { color: var(--dim); font-weight: 400; text-align: left; padding: 0 10px; height: 26px; white-space: nowrap; position: sticky; top: 0; background: #1c1c1c; }
  tr.g th { border-bottom: 1px solid #2c2c2c; }
  thead tr + tr th { top: 26px; }
  th.m { text-align: right; }
  td { padding: 0 10px; height: var(--row, 30px); white-space: nowrap; border-bottom: 1px solid #242424; }
  .fx { position: sticky; left: 0; background: #181818; z-index: 1; min-width: 150px; }
  th.fx { z-index: 2; background: #1c1c1c; }
  .id { color: var(--dim); font-variant-numeric: tabular-nums; display: inline-block; min-width: 28px; }
  .nm { color: #d8d8d8; }
  td.v { text-align: right; min-width: 48px; font-variant-numeric: tabular-nums; }
  .own { color: #f4f4f4; font-weight: 600; }
  .trk { color: #6a6a6a; }
  .rel { color: #e0a050; }
  td.v { cursor: pointer; }
  td.v.pre.own { color: #5fd7f0; }
  td.v.pre.trk { color: #2f7280; }
  td.pk { box-shadow: inset 0 0 0 2px var(--sel); }
  .from { flex: none; display: flex; align-items: center; gap: 12px; padding: 6px 10px; border-top: 1px solid #3a3a3a; background: #1f1f1f; color: #cfcfcf; white-space: nowrap; }
  .from b { color: #f0f0f0; }
  .pn { color: #5fd7f0; }
  .sl { height: 30px; padding: 0 14px; border: 1px solid #4a4a4a; background: #262626; color: #e8e8e8; border-radius: 2px; }
</style>
