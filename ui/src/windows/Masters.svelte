<script lang="ts">
  // Every master in the show: grand master, rate master, the MA3 speed
  // masters (3.1-3.16) in use, and group masters. Speed masters live in the
  // masters pool, so one without an executor still has its strip here (a
  // sequence or phaser links it); "+ Speed master" assigns the next free
  // number to a free slot.
  import { engine } from '../lib/engine.svelte';
  import { bpmSources } from '../lib/bpmSource.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { execName, masterInfo, SPEED_MASTERS, speedLevel, speedMasterExecs, speedMasterOf, speedMasterText } from '../lib/executors';
  import { phaserPresets } from '../lib/phaser';
  import type { Assignment, Executor } from '../lib/types';
  import Fader from '../components/Fader.svelte';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  type Strip = { key: string; order: number; e?: Executor; speed?: number };
  // Speed masters a sequence or a phaser links to (with or without an executor).
  const linked = $derived.by(() => {
    const out = new Set<number>();
    for (const s of show?.sequences ?? []) {
      if (s.speed_master) out.add(s.speed_master);
      if (s.rate_master) out.add(s.rate_master);
    }
    if (show) for (const p of phaserPresets(show)) if (p.content.speed_master) out.add(p.content.speed_master);
    return out;
  });
  const strips = $derived.by<Strip[]>(() => {
    const out: Strip[] = [];
    const speeds = new Set(linked);
    for (const e of show?.executors ?? []) {
      const sm = speedMasterOf(e.assignment);
      if (sm != null) { speeds.add(sm); continue; }
      if (e.assignment === 'grand_master') out.push({ key: `e${e.id}`, order: 0, e });
      else if (e.assignment === 'rate_master') out.push({ key: `e${e.id}`, order: 1, e });
      else if (typeof e.assignment === 'object' && 'group_master' in e.assignment) out.push({ key: `e${e.id}`, order: 3, e });
    }
    for (const n of speeds) out.push({ key: `s${n}`, order: 2 + n / 100, speed: n, e: speedMasterExecs(show, n)[0] });
    return out.sort((a, b) => a.order - b.order || (a.e && b.e ? a.e.page - b.e.page || a.e.slot - b.e.slot : 0));
  });
  function level(s: Strip) {
    if (s.speed != null) return speedLevel(snap, s.speed);
    const e = s.e!;
    if (e.assignment === 'grand_master') return snap?.state.grand_master ?? 1;
    return snap?.state.faders[String(e.id)] ?? (e.assignment === 'rate_master' ? 0.5 : 1);
  }
  function set(s: Strip, v: number) {
    if (s.speed != null) engine.fire({ cmd: 'speed_level', master: s.speed, value: v });
    else if (s.e!.assignment === 'grand_master') engine.fire({ cmd: 'grand_master', value: v });
    else engine.fire({ cmd: 'fader', executor: s.e!.id, value: v });
  }
  let err = $state('');
  // Put a new master on the first free slot of page 1 from slot 11 up.
  function add(assignment: Assignment) {
    if (!show) return;
    let slot = 11;
    while (show.executors.some((e) => e.page === 1 && e.slot === slot)) slot++;
    err = '';
    engine.send({ cmd: 'edit', op: 'assign', page: 1, slot, assignment }).catch((x) => (err = (x as Error).message));
  }
  // Next speed master with no executor and no links, else the first without an executor.
  const nextSpeed = $derived.by(() => {
    const all = Array.from({ length: SPEED_MASTERS }, (_, i) => i + 1);
    const free = (n: number) => !speedMasterExecs(show, n).length;
    return all.find((n) => free(n) && !linked.has(n)) ?? all.find(free) ?? null;
  });
  // Small window (board 15C): strips share the width, the add buttons fold into "+".
  let rawW = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const narrow = $derived(W > 0 && W < 300);
  // Strips share the width between 56 and 92 px; their faders slim at 84 px (layout px, so the same on every screen).
  const stripW = $derived(Math.min(92, Math.max(56, (W - 6 - 2 * (strips.length - 1)) / Math.max(1, strips.length))));
  const faderNarrow = $derived(W > 0 && stripW - 2 <= 84);
  let adding = $state(false);
  const hasRate = $derived((show?.executors ?? []).some((e) => e.assignment === 'rate_master'));
  const nameOf = (s: Strip) => (s.speed != null ? `Speed 3.${s.speed}` : show && s.e ? execName(show, s.e) : '');
</script>

<div class="body" bind:clientWidth={rawW}>
  <div class="strips">
    {#each strips as s (s.key)}
      {@const v = level(s)}
      <div class="strip">
        <div class="lcd">
          <span class="m dim" style="font-size:9px">{s.e ? `${s.e.page}.${s.e.slot}` : 'no exec'}</span>
          <span class="nm">{nameOf(s)}</span>
          <span class="m info">{s.speed != null ? speedMasterText(snap, s.speed) : s.e!.assignment === 'grand_master' ? `${Math.round(v * 100)}%` : masterInfo(s.e!, snap, v)}</span>
          {#if s.speed != null && bpmSources.of(s.speed) === 'link'}<span class="tag">LINK</span>{/if}
        </div>
        {#if s.speed != null}
          <button type="button" class="tile c learn" onclick={() => engine.send({ cmd: 'learn', master: s.speed })}>Learn</button>
          <button type="button" class="tile c lk" class:on={bpmSources.of(s.speed) === 'link'} onclick={() => bpmSources.set(s.speed!, bpmSources.of(s.speed!) === 'link' ? 'manual' : 'link')}>Link</button>
        {:else if s.e!.assignment === 'rate_master'}
          <button type="button" class="tile c learn" onclick={() => set(s, 0.5)}>Normal</button>
        {:else}
          <button type="button" class="tile c learn" onclick={() => set(s, 1)}>Full</button>
        {/if}
        <Fader value={v} onChange={(x) => set(s, x)} onRelease={s.e?.release && s.e.release !== 'stay' ? (double_tap) => engine.fire({ cmd: 'fader_release', executor: s.e!.id, double_tap }) : undefined} label="{nameOf(s)} fader" narrow={W > 0 ? faderNarrow : undefined} />
      </div>
    {/each}
    {#if strips.length === 0}<p class="dim">No masters yet.</p>{/if}
  </div>
  <div class="add">
    {#if narrow}<button type="button" class="tile c" class:sel={adding} aria-expanded={adding} aria-label="Add a master" onclick={() => (adding = !adding)}>+</button>{/if}
    {#if !narrow || adding}
    {#if !hasRate}<button type="button" class="tile c" onclick={() => add('rate_master')}>+ Rate master</button>{/if}
    {#if nextSpeed != null}<button type="button" class="tile c" onclick={() => add({ speed_master: nextSpeed })}>+ Speed 3.{nextSpeed}</button>{/if}
    {/if}
    {#if err}<span class="err">{err}</span>{/if}
  </div>
</div>

<style>
  .body { height: 100%; display: flex; flex-direction: column; padding: 3px; gap: 3px; }
  .strips { flex: 1; min-height: 0; display: flex; gap: 2px; overflow-x: auto; }
  .strip { flex: 1 1 0; min-width: 56px; max-width: 92px; display: flex; flex-direction: column; gap: 2px; }
  .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; overflow: hidden; }
  .nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .info { font-size: 10px; color: var(--sel); white-space: nowrap; }
  .learn { height: 40px; }
  .lk { height: 32px; }
  .lk.on { background: #1d3322; border-color: #3d6e45; color: #d9f5dc; }
  .tag { align-self: flex-start; font-size: 9px; color: #111; background: #7fd07f; padding: 0 3px; border-radius: 2px; margin-top: 2px; }
  .add { display: flex; gap: 2px; align-items: center; }
  .add .tile { height: 32px; padding: 0 10px; flex: 0 1 auto; min-width: 0; }
  p { margin: 8px; }
</style>
