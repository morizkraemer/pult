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
  import AppearancePick from './AppearancePick.svelte';
  import Look from './Look.svelte';
  import Dropdown from './Dropdown.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import { findLook } from '../lib/appearance';

  // cols: 4 in the pop-up and wide Executor settings, 2 when narrow.
  let { id, cols = 4 }: { id: number; cols?: number } = $props();
  const span = (n: number) => Math.min(n, cols);

  const seq = $derived(engine.show?.sequences.find((s) => s.id === id) ?? null);
  const run = async (c: Record<string, unknown>) => {
    try { await engine.send({ cmd: 'edit', ...c } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  const upd = (f: Record<string, unknown>) => seq && run({ op: 'update_sequence', id: seq.id, ...f });

  const num = (v: number) => String(Math.round(v * 100) / 100);
  const PRIOS: Priority[] = ['lowest', 'low', 'normal', 'high', 'highest'];
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
  const RESTARTS = ['first', 'current', 'next'] as const;
  const RESTART_TEXT = { first: 'First cue', current: 'Current cue', next: 'Next cue' };
  const nextPrio = (s: Sequence) => PRIOS[(PRIOS.indexOf(s.priority ?? 'normal') + 1) % PRIOS.length];

  let naming = $state(false);
  let pick = $state<'speed' | 'rate' | 'look' | 'excl' | null>(null);
  // Exclusive groups 1-16 (Pult): a Go on one sequence turns the others in its group off.
  const XG = Array.from({ length: 16 }, (_, i) => i + 1);
  const members = (n: number) => (engine.show?.sequences ?? []).filter((x) => x.exclusive_group === n && x.id !== id);
  const xgText = $derived(!seq?.exclusive_group ? 'None' : `Group ${seq.exclusive_group}${members(seq.exclusive_group).length ? ` · with ${members(seq.exclusive_group).map((x) => x.name || `Seq ${x.id}`).join(', ')}` : ''}`);
  const look = $derived(findLook(engine.show, seq?.appearance));
  const setLook = (n: number | null) => seq && run({ op: 'set_appearance', targets: [{ kind: 'sequence', id: seq.id }], appearance: n });
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };
  const offFade = (at: Element) => seq && calc.open({ title: `Sequence ${seq.id} Off fade`, kind: 'time', value: seq.off_fade, min: 0, unit: 's',
    anchor: at.getBoundingClientRect(), apply: (v) => upd({ off_fade: v }) });

  // Lit tiles (Moriz, 13 Dec): the function name is the big text; an on/off
  // setting turns green when on, a value setting shows its value under the name.
  // A cycling tile (tap = next value) also has `opts`: hold or right-click opens them as a list.
  type Opt = { id: string; label: string };
  type Tile = { k: string; v?: string; on?: boolean; tap: (el: Element) => void; opts?: Opt[]; cur?: string; set?: (id: string) => void };
  let list = $state<{ t: Tile; at: DOMRect } | null>(null);
  let holdAt: DOMRect | null = null;
  const groups = $derived<{ name: string; span: number; tiles: Tile[] }[]>(seq ? [
    { name: 'Playback', span: 4, tiles: [
      { k: 'Tracking', on: seq.tracking, tap: () => upd({ tracking: !seq.tracking }) },
      { k: 'Wrap around', on: seq.wrap, tap: () => upd({ wrap: !seq.wrap }) },
      { k: 'Priority', v: cap(seq.priority ?? 'normal'), tap: () => upd({ priority: nextPrio(seq) }),
        opts: PRIOS.map((p) => ({ id: p, label: cap(p) })), cur: seq.priority ?? 'normal', set: (p) => upd({ priority: p }) },
      { k: 'Move in black (MIB)', on: !!seq.mib, tap: () => upd({ mib: !seq.mib }) },
    ] },
    { name: 'Off and restart', span: 4, tiles: [
      { k: 'Off fade', v: `${num(seq.off_fade)} s`, tap: (el) => offFade(el) },
      { k: 'Off when overridden', on: !!seq.off_when_overridden, tap: () => upd({ off_when_overridden: !seq.off_when_overridden }) },
      // MA3 OffCue trigger: Follow turns the sequence off after its last cue (Wrap around goes off).
      { k: 'Off after last cue', on: seq.off_trigger?.kind === 'follow' || seq.off_trigger?.kind === 'wait', tap: () => upd({ off_trigger: seq.off_trigger && seq.off_trigger.kind !== 'go' ? { kind: 'go' } : { kind: 'follow' } }) },
      // MA3 Restart Mode: where Go / Flash / Temp start after Off (a loaded cue wins).
      { k: 'Restart', v: RESTART_TEXT[seq.restart ?? 'first'], tap: () => upd({ restart: RESTARTS[(RESTARTS.indexOf(seq.restart ?? 'first') + 1) % RESTARTS.length] }),
        opts: RESTARTS.map((r) => ({ id: r, label: RESTART_TEXT[r] })), cur: seq.restart ?? 'first', set: (r) => upd({ restart: r }) },
    ] },
    { name: 'Fader', span: 2, tiles: [
      { k: 'Auto start', on: seq.auto_start, tap: () => upd({ auto_start: !seq.auto_start }) },
      { k: 'Off at zero', on: seq.auto_stop, tap: () => upd({ auto_stop: !seq.auto_stop }) },
    ] },
    // MA3 Sequence Settings: Speed Master (phasers) and Rate Master (cue times).
    { name: 'Masters', span: 2, tiles: [
      { k: 'Speed master', v: seq.speed_master ? `3.${seq.speed_master} · ${speedMasterText(engine.snap, seq.speed_master)}` : 'None · own Speed fader', tap: () => (pick = pick === 'speed' ? null : 'speed') },
      { k: 'Rate master', v: seq.rate_master ? `3.${seq.rate_master} · ${speedMasterText(engine.snap, seq.rate_master)}` : 'None · own Rate fader', tap: () => (pick = pick === 'rate' ? null : 'rate') },
    ] },
  ] : []);
</script>

<div class="ss">
  {#if !seq}
    <div class="dim pad">No sequence {id}.</div>
  {:else}
    <div class="sgrid" style="grid-template-columns:repeat({cols},minmax(0,1fr))">
      <div class="grp" style="grid-column:span {span(4)}"><div class="sh">Sequence</div>
        <div class="tiles" style="grid-template-columns:repeat({span(4)},minmax(0,1fr))">
          {#if naming}
            <label class="st val wide sel"><span class="big">Name</span>
              <input use:focus value={seq.name} onkeydown={(e) => { if (e.key === 'Enter') { naming = false; upd({ name: e.currentTarget.value }); } if (e.key === 'Escape') naming = false; }}
                onblur={(e) => { if (naming) { naming = false; upd({ name: e.currentTarget.value }); } }} /></label>
          {:else}
            <button type="button" class="st val wide" onclick={() => (naming = true)}><span class="big">Name</span><span class="sv">{seq.name}</span><span class="ch">›</span></button>
          {/if}
          <!-- MA3 Sequence Settings > Appearance: shown on the pool tile and the executor. -->
          <button type="button" class="st val lkb" class:sel={pick === 'look'} onclick={() => (pick = pick === 'look' ? null : 'look')}>
            {#if look}<span class="lkw"><Look {look} inset={2} /></span>{/if}<span class="big">Appearance</span><span class="sv">{look ? `${look.id} ${look.name}` : 'None'}</span><span class="ch">›</span></button>
          <button type="button" class="st val" class:sel={pick === 'excl'} onclick={() => (pick = pick === 'excl' ? null : 'excl')}><span class="big">Exclusive group</span><span class="sv">{xgText}</span><span class="ch">›</span></button>
        </div>
      </div>
      {#each groups as g (g.name)}
        <div class="grp" style="grid-column:span {span(g.span)}"><div class="sh">{g.name}</div>
          <div class="tiles" style="grid-template-columns:repeat({span(g.span)},minmax(0,1fr))">
            {#each g.tiles as t (t.k)}
              <button type="button" class="st" class:tg={t.v === undefined} class:val={t.v !== undefined} class:on={!!t.on} class:sel={(t.k === 'Speed master' && pick === 'speed') || (t.k === 'Rate master' && pick === 'rate')}
                aria-pressed={t.v === undefined ? !!t.on : undefined} onclick={(e) => t.tap(e.currentTarget)}
                use:holdAction={t.opts ? () => holdAt && (list = { t, at: holdAt }) : null}
                onpointerdown={(e) => { if (t.opts) holdAt = e.currentTarget.getBoundingClientRect(); }}>
                <span class="big">{t.k}</span>{#if t.v !== undefined}<span class="sv">{t.v}</span><span class="ch">›</span>{/if}</button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
    {#if pick === 'look'}
      <div class="mp"><AppearancePick value={seq.appearance} onPick={(n) => { setLook(n); pick = null; }} /></div>
    {:else if pick === 'excl'}
      <div class="mp xg">
        <button type="button" class="st tg" class:on={!seq.exclusive_group} onclick={() => { upd({ exclusive_group: 0 }); pick = null; }}><span class="big">None</span></button>
        {#each XG as n}
          {@const m = members(n)}
          <button type="button" class="st val" class:sel={seq.exclusive_group === n} onclick={() => { upd({ exclusive_group: n }); pick = null; }}>
            <span class="big">Group {n}</span><span class="sv">{m.length ? m.map((x) => x.name || `Seq ${x.id}`).join(', ') : 'empty'}</span></button>
        {/each}
      </div>
    {:else if pick}
      {@const which = pick}
      <div class="mp"><SpeedMasterPick value={which === 'speed' ? seq.speed_master : seq.rate_master} none={which === 'speed' ? 'own Speed fader' : 'own Rate fader'}
        onPick={(n) => { upd(which === 'speed' ? { speed_master: n ?? 0 } : { rate_master: n ?? 0 }); pick = null; }} /></div>
    {/if}
  {/if}
  {#if list}
    {@const L = list}
    <Dropdown at={L.at} title={L.t.k} numbers={false} focus={false}
      choices={(L.t.opts ?? []).map((o) => ({ words: o.id, no: '', name: o.label, on: o.id === L.t.cur }))}
      onpick={(w) => { if (w != null) L.t.set?.(w); list = null; }} onclose={() => (list = null)} />
  {/if}
</div>

<style>
  .ss { padding: 0 12px 12px; }
  .pad { padding: 8px; font-size: 11px; }
  .sgrid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); column-gap: 10px; }
  .sh { padding: 12px 0 5px; font-size: 12px; font-weight: 600; color: #cfcfcf; }
  .tiles { display: grid; gap: 3px; }
  .st { position: relative; height: 66px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); text-align: left; padding: 8px 10px;
    display: flex; flex-direction: column; justify-content: space-between; font: inherit; border-radius: 0; }
  .st .big { font-size: 16px; font-weight: 600; color: var(--bright); line-height: 1.2; }
  .st.tg { justify-content: center; }
  .st.tg .big { color: #cfcfcf; }
  .st.tg.on { background: #1d3322; border-color: #3d6e45; }
  .st.tg.on .big { color: #d9f5dc; }
  .st .sv { font-size: 13px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding-right: 14px; }
  .st .ch { position: absolute; right: 9px; bottom: 8px; color: var(--dim); font-size: 15px; }
  .st.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .wide { grid-column: span 2; }
  .st input { width: 100%; height: 26px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .mp { margin-top: 8px; }
  .xg { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: 3px; }
  .xg .st { height: 56px; }
  .xg .big { font-size: 14px; }
  .lkw { position: absolute; right: 26px; top: 8px; width: 46px; height: 32px; overflow: hidden; }
  .lkw :global(.look) { background-color: #363636; }
</style>
