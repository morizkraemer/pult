<script lang="ts">
  // Sequence settings of one sequence, MA3's Settings pop-up: opened from
  // the Sequence sheet's title bar (Settings) or with `Edit Sequence n`.
  // They used to sit in the Cue sheet right under the cue settings, where a
  // tap meant for the cue could change the whole sequence.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { calc } from '../lib/calc.svelte';
  import { speedMasterText } from '../lib/executors';
  import type { Priority, Sequence } from '../lib/types';
  import SpeedMasterPick from './SpeedMasterPick.svelte';

  let { id }: { id: number } = $props();

  const seq = $derived(engine.show?.sequences.find((s) => s.id === id) ?? null);
  const run = async (c: Record<string, unknown>) => {
    try { await engine.send({ cmd: 'edit', ...c } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  const upd = (f: Record<string, unknown>) => seq && run({ op: 'update_sequence', id: seq.id, ...f });

  const num = (v: number) => String(Math.round(v * 100) / 100);
  const PRIOS: Priority[] = ['lowest', 'low', 'normal', 'high', 'highest'];
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
  const nextPrio = (s: Sequence) => PRIOS[(PRIOS.indexOf(s.priority ?? 'normal') + 1) % PRIOS.length];

  let naming = $state(false);
  let pick = $state<'speed' | 'rate' | null>(null);
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };
  const offFade = (at: Element) => seq && calc.open({ title: `Sequence ${seq.id} Off fade`, kind: 'time', value: seq.off_fade, min: 0, unit: 's',
    anchor: at.getBoundingClientRect(), apply: (v) => upd({ off_fade: v }) });

  type Tile = { k: string; v: string; on?: boolean; tap: (el: Element) => void };
  const groups = $derived<{ name: string; tiles: Tile[] }[]>(seq ? [
    { name: 'Playback', tiles: [
      { k: 'TRACKING', v: seq.tracking ? 'On' : 'Off', on: seq.tracking, tap: () => upd({ tracking: !seq.tracking }) },
      { k: 'WRAP AROUND', v: seq.wrap ? 'Yes' : 'No', on: seq.wrap, tap: () => upd({ wrap: !seq.wrap }) },
      { k: 'PRIORITY', v: cap(seq.priority ?? 'normal'), tap: () => upd({ priority: nextPrio(seq) }) },
      { k: 'MIB', v: seq.mib ? 'On' : 'Off', on: !!seq.mib, tap: () => upd({ mib: !seq.mib }) },
      { k: 'AUTO START', v: seq.auto_start ? 'Yes' : 'No', on: seq.auto_start, tap: () => upd({ auto_start: !seq.auto_start }) },
      { k: 'OFF AT ZERO', v: seq.auto_stop ? 'Yes' : 'No', on: seq.auto_stop, tap: () => upd({ auto_stop: !seq.auto_stop }) },
      { k: 'OFF FADE', v: `${num(seq.off_fade)} s`, tap: (el) => offFade(el) },
      { k: 'OFF WHEN OVERR.', v: seq.off_when_overridden ? 'On' : 'Off', on: !!seq.off_when_overridden, tap: () => upd({ off_when_overridden: !seq.off_when_overridden }) },
    ] },
    // MA3 Sequence Settings: Speed Master (phasers) and Rate Master (cue times).
    { name: 'Masters', tiles: [
      { k: 'SPEED MASTER', v: seq.speed_master ? `Speed 3.${seq.speed_master} · ${speedMasterText(engine.snap, seq.speed_master)}` : 'None · own Speed fader', on: pick === 'speed', tap: () => (pick = pick === 'speed' ? null : 'speed') },
      { k: 'RATE MASTER', v: seq.rate_master ? `Speed 3.${seq.rate_master} · ${speedMasterText(engine.snap, seq.rate_master)}` : 'None · own Rate fader', on: pick === 'rate', tap: () => (pick = pick === 'rate' ? null : 'rate') },
    ] },
  ] : []);
</script>

<div class="ss">
  {#if !seq}
    <div class="dim pad">No sequence {id}.</div>
  {:else}
    <div class="grid4">
      {#if naming}
        <label class="tile sel wide"><span class="n">NAME</span>
          <input use:focus value={seq.name} onkeydown={(e) => { if (e.key === 'Enter') { naming = false; upd({ name: e.currentTarget.value }); } if (e.key === 'Escape') naming = false; }}
            onblur={(e) => { if (naming) { naming = false; upd({ name: e.currentTarget.value }); } }} /></label>
      {:else}
        <button type="button" class="tile wide" onclick={() => (naming = true)}><span class="n">NAME</span><span class="l">{seq.name}</span></button>
      {/if}
    </div>
    {#each groups as g (g.name)}
      <div class="sub"><b>{g.name}</b></div>
      <div class="grid4">
        {#each g.tiles as t (t.k)}
          <button type="button" class="tile" class:on={t.on} onclick={(e) => t.tap(e.currentTarget)}><span class="n">{t.k}</span><span class="l">{t.v}</span></button>
        {/each}
      </div>
    {/each}
    {#if pick}
      {@const which = pick}
      <SpeedMasterPick value={which === 'speed' ? seq.speed_master : seq.rate_master} none={which === 'speed' ? 'own Speed fader' : 'own Rate fader'}
        onPick={(n) => { upd(which === 'speed' ? { speed_master: n ?? 0 } : { rate_master: n ?? 0 }); pick = null; }} />
    {/if}
    <div class="dim pad">Executor settings (Assign) show these too, with the executor's own keys and fader.</div>
  {/if}
</div>

<style>
  .ss { padding: 4px; }
  .pad { padding: 8px; font-size: 11px; }
  .sub { padding: 8px 4px 2px; font-size: 11px; color: #cfcfcf; }
  .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 2px; padding: 2px; }
  .grid4 .tile { height: 52px; }
  .wide { grid-column: span 2; }
  .tile.on .l { color: var(--run); }
  .tile input { width: 100%; height: 24px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
</style>
