<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  import { cellsContext, layoutPx } from '../lib/winSize';
  // MA3 Tracking sheet: where each value of a sequence comes from. Rows are
  // fixture attributes (the current feature group, or all), columns are
  // cues. Bright = the cue sets it, dim = tracked from an earlier cue,
  // "Rel" = released here. The running cue's column is green.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { WindowSettings } from '../lib/layout';
  import type { AttributeValues } from '../lib/types';
  import { groupOf, orderAttributes, SHORT } from '../lib/attributes';
  import { cmpFid, parseFid } from '../lib/fixtureId';
  import { cueNum } from '../lib/execDisplay';

  interface TrackCue {
    number: number;
    own: Record<string, AttributeValues>;
    tracked: Record<string, AttributeValues>;
    released: Record<string, string[]>;
  }

  let { settings = {} }: { settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  // Fixed sequence from the settings, else MA3's selected sequence (link "Selected").
  const seqId = $derived(typeof settings.sequence === 'number' ? settings.sequence : ui.selectedSequence);
  const seq = $derived(show?.sequences.find((s) => s.id === seqId) ?? null);
  // The selected cue of this sequence (shared; tap a cue number to select it).
  const selCue = $derived(seqId != null ? ui.selectedCue[seqId] ?? null : null);
  const pb = $derived(snap?.playbacks.find((p) => p.sequence === seqId) ?? null);

  let sheet = $state<TrackCue[]>([]);
  let error = $state('');
  // Fetch again whenever the show (or the sequence shown) changes.
  $effect(() => {
    const id = seqId;
    void show;
    if (id == null) { sheet = []; return; }
    engine.send({ cmd: 'track_sheet', sequence: id })
      .then((d) => { sheet = d as TrackCue[]; error = ''; })
      .catch((e) => { sheet = []; error = (e as Error).message; });
  });

  const all = $derived(settings.attributes === 'all');
  type Row = { fixture: string; attr: string };
  const rows = $derived.by(() => {
    const keys = new Map<string, Set<string>>();
    for (const c of sheet) {
      for (const part of [c.own, c.tracked]) for (const [f, v] of Object.entries(part)) for (const a of Object.keys(v)) {
        if (!keys.has(f)) keys.set(f, new Set());
        keys.get(f)!.add(a);
      }
      for (const [f, attrs] of Object.entries(c.released)) for (const a of attrs) {
        if (!keys.has(f)) keys.set(f, new Set());
        keys.get(f)!.add(a);
      }
    }
    const out: Row[] = [];
    const fixtures = [...keys.keys()].sort((a, b) => cmpFid(parseFid(a) ?? a, parseFid(b) ?? b));
    for (const f of fixtures) {
      for (const a of orderAttributes(keys.get(f)!)) {
        if (all || groupOf(a).kind === ui.featureGroup.kind) out.push({ fixture: f, attr: a });
      }
    }
    return out;
  });
  const name = (f: string) => {
    const id = parseFid(f);
    const main = typeof id === 'number' ? id : Number(String(f).split('.')[0]);
    return show?.fixtures.find((x) => x.id === main)?.name ?? '';
  };
  // Small window (board 15C): one header line, no legend, FID only, no Attr
  // column when one feature group shows (the header names it), and the
  // current cue scrolled into view.
  let rawW = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const small = $derived(W > 0 && W < 470);
  let scroller = $state<HTMLDivElement>();
  $effect(() => {
    void pb?.cue_index; void small;
    const th = scroller?.querySelector('th.curh') as HTMLElement | null;
    if (!th || !scroller) return;
    const left = scroller.querySelector('th.fx') as HTMLElement | null;
    const fixed = (left?.offsetWidth ?? 0) + ((scroller.querySelector('th.at') as HTMLElement | null)?.offsetWidth ?? 0);
    if (th.offsetLeft < scroller.scrollLeft + fixed || th.offsetLeft + th.offsetWidth > scroller.scrollLeft + scroller.clientWidth)
      scroller.scrollLeft = Math.max(0, th.offsetLeft - fixed - 4);
  });
  const showAttr = $derived(!small || all);
  type Cell = { t: 'own' | 'trk' | 'rel' | ''; v: string };
  function cell(c: TrackCue, r: Row): Cell {
    const o = c.own[r.fixture]?.[r.attr];
    if (o !== undefined) return { t: 'own', v: String(Math.round(o * 100)) };
    if (c.released[r.fixture]?.includes(r.attr)) return { t: 'rel', v: 'Rel' };
    const t = c.tracked[r.fixture]?.[r.attr];
    if (t !== undefined) return { t: 'trk', v: String(Math.round(t * 100)) };
    return { t: '', v: '' };
  }
</script>

<div class="root" class:small bind:clientWidth={rawW}>
<div class="head dim">
  <span class="ht">{#if seq}{seq.id} {seq.name} · {seq.tracking ? 'tracking' : 'no tracking: every cue stands alone'} · {all ? 'all attributes' : ui.featureGroup.name}{:else}no sequence{/if}</span>
  {#if !small}<span style="flex:1"></span><span class="own">■</span> set here <span class="trk">■</span> tracked <span class="rel">Rel</span> released{/if}
</div>
{#if error}<div class="dim pad err">{error}</div>{/if}
{#if seq && show}
  <div class="scroll" use:scrollbar bind:this={scroller}>
    <table>
      <thead>
        <tr><th class="fx">{small ? 'FID' : 'Fixture'}</th>{#if showAttr}<th class="at">Attr</th>{/if}
          {#each sheet as c, i (c.number)}<th class="m cue" class:curh={pb?.cue_index === i} class:selh={selCue === c.number} title="Select cue {cueNum(c.number)}"
            onclick={() => seq && (ui.selectedCue[seq.id] = c.number)}>{cueNum(c.number)}</th>{/each}</tr>
      </thead>
      <tbody>
        {#each rows as r (r.fixture + r.attr)}
          <tr>
            <td class="fx"><span class="m">{r.fixture}</span>{#if !small} <span class="dim">{name(r.fixture)}</span>{/if}</td>
            {#if showAttr}<td class="at dim">{SHORT[r.attr] ?? r.attr}</td>{/if}
            {#each sheet as c, i (c.number)}
              {@const x = cell(c, r)}
              <td class="m v {x.t}" class:curc={pb?.cue_index === i} class:selc={selCue === c.number}>{x.v}</td>
            {/each}
          </tr>
        {:else}
          <tr><td colspan={(showAttr ? 2 : 1) + sheet.length} class="dim">{sheet.length ? `No ${ui.featureGroup.name} values in this sequence.` : 'No cues.'}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
</div>

<style>
  .root { height: 100%; }
  .ht { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small th.m, .small td.v { min-width: 44px; }
  .head { white-space: nowrap; display: flex; gap: 6px; align-items: center; padding: 3px 6px; font-size: 11px; border-bottom: 1px solid var(--line); }
  .pad { padding: 6px; }
  .scroll { overflow: auto; height: calc(100% - 22px); }
  table { border-collapse: collapse; }
  th, td { padding: 2px 6px; white-space: nowrap; }
  th.m, td.v { text-align: right; min-width: 36px; }
  .fx { position: sticky; left: 0; background: var(--bg, #111); }
  .own { color: #f0f0f0; font-weight: 600; }
  .trk { color: #6f6f6f; }
  .rel { color: #e0a050; }
  .curh { color: var(--run); }
  .curc { background: #16201a; }
  /* The selected cue (shared with the Sequence sheet). */
  th.cue { cursor: pointer; }
  .selh { color: var(--sel); box-shadow: inset 0 -2px var(--sel); }
  .selc { background: #221e0f; }
</style>
