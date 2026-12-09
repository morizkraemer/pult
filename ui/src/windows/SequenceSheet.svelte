<script lang="ts">
  // The cues of one sequence: the selected executor's (MA3 link "Selected"),
  // else the first running one; or a fixed sequence from the window settings.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { listSelect, tapSel, type ListSelectOptions } from '../lib/listSelect';
  import { presetAddress, type CueLine, type Show } from '../lib/types';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const seqId = $derived.by(() => {
    if (typeof settings.sequence === 'number') return settings.sequence;
    const e = show?.executors.find((x) => x.id === ui.selectedExecutor);
    if (e && typeof e.assignment === 'object' && 'sequence' in e.assignment) return e.assignment.sequence;
    return snap?.playbacks[0]?.sequence ?? show?.sequences[0]?.id ?? null;
  });
  const seq = $derived(show?.sequences.find((s) => s.id === seqId) ?? null);
  const pb = $derived(snap?.playbacks.find((p) => p.sequence === seqId) ?? null);
  const nextIndex = $derived(pb ? (pb.cue_index + 1 < (seq?.cues.length ?? 0) ? pb.cue_index + 1 : seq?.wrap ? 0 : -1) : 0);

  function target(show: Show, l: CueLine) {
    if ('group' in l.target) { const id = l.target.group; return `Group ${id} ${show.groups.find((g) => g.id === id)?.name ?? ''}`; }
    const f = l.target.fixtures;
    return f.length === 1 ? `Fixture ${f[0]}` : `Fixtures ${f.slice(0, 4).join(', ')}${f.length > 4 ? ' …' : ''}`;
  }
  function content(show: Show, l: CueLine) {
    const c = l.content;
    // Pool address (4.3), as typed and shown on the tiles, not the internal id.
    if ('preset' in c) { const id = c.preset; const p = show.presets.find((x) => x.id === id); return p ? `Preset ${presetAddress(p)} ${p.name}` : `Preset ${id}`; }
    if ('phaser' in c) return `Phaser ${c.phaser.name}`;
    if ('release' in c) return c.release.length ? `Release ${c.release.join(' · ')}` : 'Release (all)';
    return Object.entries(c.values).map(([a, v]) => `${a} ${Math.round(v * 100)}`).join(' · ');
  }
  /** Line time; individual per-fixture times show as their range ("0…3"). */
  const tm = (l: CueLine, k: 'fade' | 'delay') => {
    if (l[k] !== undefined) return String(l[k]);
    const v = Object.values(l.timing ?? {}).map((t) => t[k]).filter((x): x is number => x !== undefined);
    if (!v.length) return '';
    const lo = Math.min(...v), hi = Math.max(...v);
    return lo === hi ? String(lo) : `${lo}…${hi}`;
  };
  const trig = (t: { kind: string; seconds?: number }) => (t.kind === 'wait' ? `Wait ${t.seconds}` : t.kind === 'follow' ? 'Follow' : 'Go');
  // Small window (board 15C): Cue, Name, Fade; one header line.
  let W = $state(0);
  const small = $derived(W > 0 && W < 470);
  const goto = (i: number) => seqId != null && engine.fire({ cmd: 'goto', sequence: seqId, cue: i });
  // Shared list gestures (lib/listSelect). A tap only selects (it used to
  // fire Goto, live, on any stray tap); tap the selected cue again to go there.
  let picked = $state<string[]>([]);
  let anchor: string | null = null;
  const rowSel: ListSelectOptions = {
    order: () => seq?.cues.map((c) => String(c.number)) ?? [],
    tap: (k, m) => {
      const r = tapSel(rowSel.order(), { keys: picked, anchor }, k, m);
      if (r.edit) { const i = seq?.cues.findIndex((c) => String(c.number) === k) ?? -1; if (i >= 0) goto(i); return; }
      picked = r.sel.keys; anchor = r.sel.anchor;
    },
    drag: (range, _a, start) => { picked = range; anchor = start; },
  };
</script>

<div class="root" class:small bind:clientWidth={W}>
<div class="head dim">{seq ? `${seq.id} ${seq.name} · ${seq.tracking ? 'tracking' : 'no tracking'}${seq.wrap ? ' · wraps' : ''} · tap a cue twice to go there` : 'no sequence'}</div>
{#if seq && show}
  <table>
    <thead><tr><th>Cue</th><th>Name</th><th class="x">Trig</th><th>Fade</th><th class="x">Delay</th><th class="x">Content</th></tr></thead>
    <tbody use:listSelect={rowSel}>
      {#each seq.cues as c, i}
        <tr class={pb?.cue_index === i ? 'cur' : ''} class:hl={picked.includes(String(c.number))} data-sel={String(c.number)}>
          <td class="m">{c.number}</td><td>{c.name}</td><td class="x">{trig(c.trigger)}</td><td class="m">{c.fade}</td><td class="m x">{c.delay}</td>
          <td class="dim x">{c.lines.length} line{c.lines.length === 1 ? '' : 's'}{i === nextIndex ? ' · next' : ''}</td>
        </tr>
        {#if pb?.cue_index === i || (!pb && i === 0)}
          {#each c.lines as l}
            <tr class="ln"><td></td><td colspan={small ? 1 : 2} class="tg">{small ? content(show, l) : target(show, l)}</td><td class="m">{tm(l, 'fade')}</td><td class="m x">{tm(l, 'delay')}</td><td class="x">{content(show, l)}</td></tr>
          {/each}
        {/if}
      {/each}
    </tbody>
  </table>
{/if}
</div>

<style>
  .head { padding: 3px 6px; font-size: 11px; border-bottom: 1px solid var(--line); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .small .x { display: none; }
  .small .tg { max-width: 200px; overflow: hidden; text-overflow: ellipsis; }
  tr { cursor: pointer; }
</style>
