<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FEATURE_GROUPS, fixtureAttributes, groupOf, orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import Encoder from './Encoder.svelte';
  import { phaserEdit } from '../lib/phaserEdit.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const selection = $derived(prog?.selection ?? []);
  const selAttrs = $derived(show ? new Set(selection.flatMap((id) => fixtureAttributes(show, id))) : new Set<string>());
  const encoders = $derived(orderAttributes(selAttrs).filter((a) => groupOf(a) === ui.featureGroup));
  // Six encoders at a time; tapping the lit feature group again shows the
  // next six (MA3 steps through a feature's attributes the same way).
  const PER_PAGE = 6;
  let encPage = $state(0);
  const pages = $derived(Math.max(1, Math.ceil(encoders.length / PER_PAGE)));
  const page = $derived(Math.min(encPage, pages - 1));
  function pickGroup(g: (typeof FEATURE_GROUPS)[number]) {
    if (ui.featureGroup === g) encPage = (page + 1) % pages;
    else { ui.featureGroup = g; encPage = 0; }
  }
  const touched = $derived(show && prog ? programmerAttributes(show, prog.lines, prog.values) : new Map());
  const parked = $derived(show && prog ? programmerAttributes(show, prog.inactive_lines ?? [], prog.inactive_values ?? {}) : new Map());

  // First selected fixture that has the attribute stands for the selection, as on MA3.
  function valueOf(a: string): number | undefined {
    const id = selection.find((f) => show && fixtureAttributes(show, f).includes(a));
    if (id === undefined) return undefined;
    // Nothing playing on it: the fixture outputs its channel default.
    return engine.snap?.fixtures?.[id]?.[a] ?? prog?.values[id]?.[a] ?? channelDefault(id, a);
  }
  function channelDefault(id: number, a: string): number | undefined {
    const f = show?.fixtures.find((x) => x.id === id);
    const m = show?.fixture_types.find((t) => t.id === f?.fixture_type)?.modes.find((x) => x.name === f?.mode);
    return m?.channels.find((c) => c.attribute === a)?.default;
  }
  const isActive = (a: string) => selection.some((id) => touched.get(id)?.has(a));
  const isParked = (a: string) => selection.some((id) => parked.get(id)?.has(a));
  // As a window it fills its grid cells; as the screen's bar it has a fixed height.
  let { inWindow = false }: { inWindow?: boolean } = $props();
  const nudge = (a: string) => (delta: number) => engine.fire({ cmd: 'nudge_attribute', attribute: a, delta });

  // Phaser layer: the encoders edit the phaser in the phaser editor (MA3's Phaser layer).
  const ph = $derived(ui.encoderLayer === 'phaser' ? phaserEdit.phaser : null);
  let wingAcc = 0;
  const phEncoders = $derived.by(() => {
    if (!ph) return [];
    const from = ph.phase_from ?? 0, to = ph.phase_to ?? 0, w = ph.wings ?? 0;
    const pct = (v: number) => `${Math.round(v * 100)} %`;
    return [
      { name: 'Speed', value: Math.min(1, ph.bpm / 240), text: `${+ph.bpm.toFixed(1)} BPM`,
        nudge: (d: number) => phaserEdit.update((q) => { q.bpm = Math.max(0, Math.round((q.bpm + d * 120) * 2) / 2); }) },
      { name: 'Phase', value: Math.min(1, Math.abs(to - from) / 720), text: `${Math.round(from)} → ${Math.round(to)}`,
        nudge: (d: number) => phaserEdit.update((q) => { q.phase_to = Math.round((q.phase_to ?? 0) + d * 360); }) },
      { name: 'Width', value: ph.width ?? 1, text: pct(ph.width ?? 1),
        nudge: (d: number) => phaserEdit.update((q) => { q.width = Math.max(0, Math.min(1, (q.width ?? 1) + d)); }) },
      { name: 'Size', value: Math.min(1, ph.size ?? 1), text: pct(ph.size ?? 1),
        nudge: (d: number) => phaserEdit.update((q) => { q.size = Math.max(0, Math.min(2, (q.size ?? 1) + d)); }) },
      { name: 'Wings', value: w > 1 ? Math.min(1, w / 8) : 0, text: w > 1 ? String(w) : 'off',
        nudge: (d: number) => {
          wingAcc += d;
          if (Math.abs(wingAcc) < 0.08) return;
          const step = Math.sign(wingAcc);
          wingAcc = 0;
          phaserEdit.update((q) => { const n = Math.max(1, q.wings ?? 0) + step; q.wings = n <= 1 ? 0 : Math.min(16, n); });
        } },
    ];
  });
</script>

<section class="win bar" class:inwin={inWindow} aria-label="Encoder bar">
  <div class="fgs">
    {#each FEATURE_GROUPS as g}
      {@const any = [...selAttrs].some((a) => groupOf(a) === g)}
      <button type="button" class="tile c {ui.featureGroup === g ? 'sel' : ''} {any || !selection.length ? '' : 'emp'}" onclick={() => pickGroup(g)}>{g.name}{#if ui.featureGroup === g && pages > 1} <span class="pgn">{page + 1}/{pages}</span>{/if}</button>
    {/each}
  </div>
  <div class="encs">
    {#if ui.encoderLayer === 'phaser'}
      {#if !ph}
        <div class="hint dim">No phaser to edit. Make one in the phaser editor.</div>
      {:else}
        {#each phEncoders as e (e.name)}
          <Encoder name={e.name} value={e.value} text={e.text} active onNudge={e.nudge} />
        {/each}
        <div class="phn dim"><span class="m">{ph.id}</span> {ph.name}</div>
      {/if}
    {:else if !selection.length}
      <div class="hint dim">Select fixtures or a group to get encoders.</div>
    {:else if !encoders.length}
      <div class="hint dim">The selection has no {ui.featureGroup.name} attributes.</div>
    {:else}
      {#each encoders.slice(page * PER_PAGE, (page + 1) * PER_PAGE) as a (a)}
        <Encoder name={SHORT[a] ?? a} value={valueOf(a)} active={isActive(a)} inactive={isParked(a)} onNudge={nudge(a)} />
      {/each}
    {/if}
  </div>
  <div class="layers">
    <button type="button" class="tile c {ui.encoderLayer === 'absolute' ? 'sel' : ''}" onclick={() => (ui.encoderLayer = 'absolute')}>Absolute</button>
    <button type="button" class="tile c {ui.encoderLayer === 'phaser' ? 'sel' : ''}" onclick={() => (ui.encoderLayer = 'phaser')}>Phaser</button>
  </div>
</section>

<style>
  .bar { height: 92px; flex: none; flex-direction: row; gap: 2px; padding: 3px; }
  .bar.inwin { height: 100%; border: 0; flex-wrap: wrap; align-content: flex-start; }
  .fgs { width: 370px; flex: none; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 2px; }
  .fgs .tile { height: 41px; }
  .encs { flex: 1; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; }
  .layers { width: 90px; flex: none; display: grid; grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 2px; }
  .phn { align-self: center; padding: 0 8px; font-size: 11px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .pgn { font-family: var(--mono); font-size: 10px; opacity: .8; }
  .hint { grid-column: 1 / -1; align-self: center; padding: 0 12px; }
</style>
