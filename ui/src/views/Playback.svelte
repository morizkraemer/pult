<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { pageExecutors } from '../lib/executors';
  import type { CueLine, Show, Tile } from '../lib/types';
  import Window from '../components/Window.svelte';
  import Pool from '../components/Pool.svelte';
  import ExecutorStrip from '../components/ExecutorStrip.svelte';
  import Fader from '../components/Fader.svelte';
  import ExecutorConfig from '../components/ExecutorConfig.svelte';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const execs = $derived(show ? pageExecutors(show, snap, page, 10) : []);

  // The sequence sheet follows the selected executor, else the first running sequence.
  const seqId = $derived.by(() => {
    const e = show?.executors.find((x) => x.id === ui.selectedExecutor);
    if (e && typeof e.assignment === 'object' && 'sequence' in e.assignment) return e.assignment.sequence;
    return snap?.playbacks[0]?.sequence ?? show?.sequences[0]?.id ?? null;
  });
  const seq = $derived(show?.sequences.find((s) => s.id === seqId) ?? null);
  const pb = $derived(snap?.playbacks.find((p) => p.sequence === seqId) ?? null);
  const nextIndex = $derived(pb ? (pb.cue_index + 1 < (seq?.cues.length ?? 0) ? pb.cue_index + 1 : seq?.wrap ? 0 : -1) : 0);
  const running = $derived(new Set(snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []));
  const seqTiles = $derived<Tile[]>((show?.sequences ?? []).map((s) => ({ id: s.id, label: s.name, state: s.id === seqId ? 'sel' : running.has(s.id) ? 'run' : '' })));

  function target(show: Show, l: CueLine) {
    if ('group' in l.target) { const id = l.target.group; return `Group ${id} ${show.groups.find((g) => g.id === id)?.name ?? ''}`; }
    const f = l.target.fixtures;
    return f.length === 1 ? `Fixture ${f[0]}` : `Fixtures ${f.slice(0, 4).join(', ')}${f.length > 4 ? ' …' : ''}`;
  }
  function content(show: Show, l: CueLine) {
    const c = l.content;
    if ('preset' in c) { const id = c.preset; return `Preset ${id} ${show.presets.find((p) => p.id === id)?.name ?? ''}`; }
    if ('phaser' in c) { const id = c.phaser; return `Phaser ${id} ${show.phasers.find((p) => p.id === id)?.name ?? ''}`; }
    return Object.entries(c.values).map(([a, v]) => `${a} ${Math.round(v * 100)}`).join(' · ');
  }
  const trig = (t: { kind: string; seconds?: number }) => (t.kind === 'wait' ? `Wait ${t.seconds}` : t.kind === 'follow' ? 'Follow' : 'Go');
  const goto = (i: number) => seqId != null && engine.fire({ cmd: 'goto', sequence: seqId, cue: i });
</script>

<div class="playback">
  <div class="row">
    <Window title="Sequence sheet" info={seq ? `${seq.id} ${seq.name} · ${seq.tracking ? 'tracking' : 'no tracking'}${seq.wrap ? ' · wraps' : ''}` : 'no sequence'} style="flex:1">
      {#snippet right()}tap a cue to go there{/snippet}
      {#if seq && show}
        <table>
          <thead><tr><th>Cue</th><th>Name</th><th>Trig</th><th>Fade</th><th>Delay</th><th>Content</th></tr></thead>
          <tbody>
            {#each seq.cues as c, i}
              <tr class={pb?.cue_index === i ? 'cur' : ''} onclick={() => goto(i)}>
                <td class="m">{c.number}</td><td>{c.name}</td><td>{trig(c.trigger)}</td><td class="m">{c.fade}</td><td class="m">{c.delay}</td>
                <td class="dim">{c.lines.length} line{c.lines.length === 1 ? '' : 's'}{i === nextIndex ? ' · next' : ''}</td>
              </tr>
              {#if pb?.cue_index === i || (!pb && i === 0)}
                {#each c.lines as l}
                  <tr class="ln"><td></td><td colspan="2">{target(show, l)}</td><td class="m">{l.fade ?? ''}</td><td class="m">{l.delay ?? ''}</td><td>{content(show, l)}</td></tr>
                {/each}
              {/if}
            {/each}
          </tbody>
        </table>
      {/if}
    </Window>
    <ExecutorConfig />
    <Pool title="Sequences" info="pool" tiles={seqTiles} columns={3} minSlots={12} style="width:300px;flex:none"
      onTap={(id, empty) => ui.object(`Sequence ${id}`, empty ? () => {} : undefined)} />
  </div>
  <section class="win execs" aria-label="Executors">
    <div class="wt"><b>Executors</b><span>Page {page}</span><span style="flex:1"></span><span>tap a label to select; with Store or Assign typed, it completes the command</span></div>
    <div class="strips">
      {#each execs as x (x.slot)}<ExecutorStrip {x} {page} />{/each}
      <div class="gm">
        <button type="button" class="tile c bo" class:on={snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !snap?.state.blackout })}>B.O.</button>
        <div class="lcd"><span class="m dim" style="font-size:9px">MASTER</span><span>Grand</span></div>
        <Fader value={snap?.state.grand_master ?? 1} onChange={(v) => engine.fire({ cmd: 'grand_master', value: v })} label="Grand master" />
      </div>
    </div>
  </section>
</div>

<style>
  .playback { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .row { height: 330px; flex: none; display: flex; gap: 2px; }
  tr { cursor: pointer; }
  .execs { flex: 1; }
  .strips { flex: 1; min-height: 0; display: flex; gap: 2px; padding: 3px; }
  .gm { width: 100px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .gm .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; }
  .bo { height: 46px; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
