<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { PRESET_POOLS, presetNumber, type Preset, type Tile } from '../lib/types';
  import Window from '../components/Window.svelte';
  import Pool from '../components/Pool.svelte';
  import FixtureSheet from '../components/FixtureSheet.svelte';
  import CommandKeys from '../components/CommandKeys.svelte';
  import EncoderBar from '../components/EncoderBar.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const running = $derived(new Set(engine.snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []));
  const used = $derived.by(() => {
    const presets = new Set<number>(), phasers = new Set<number>();
    for (const l of prog?.lines ?? []) {
      if ('preset' in l.content) presets.add(l.content.preset);
      if ('phaser' in l.content) phasers.add(l.content.phaser);
    }
    return { presets, phasers };
  });

  function swatch(p: Preset): string | undefined {
    const g = p.global ?? {};
    if (g.ColorR === undefined && g.ColorG === undefined && g.ColorB === undefined) return undefined;
    const c = (v = 0) => Math.round(Math.min(1, v + (g.ColorW ?? 0) * 0.6) * 255);
    return `rgb(${c(g.ColorR)},${c(g.ColorG)},${c(g.ColorB)})`;
  }

  const pool = $derived(PRESET_POOLS.find((p) => p.kind === ui.presetPool));
  const groups = $derived<Tile[]>((show?.groups ?? []).map((g) => ({
    id: g.id, label: g.name,
    state: prog?.sources?.some((s) => 'group' in s && s.group === g.id) ? 'sel' : '',
  })));
  const presetTiles = $derived<Tile[]>(ui.presetPool === 'phaser'
    ? (show?.phasers ?? []).map((p) => ({ id: p.id, label: p.name, state: used.phasers.has(p.id) ? 'sel' : '' }))
    : (show?.presets ?? []).filter((p) => p.kind === ui.presetPool)
      .map((p) => ({ id: presetNumber(p), label: p.name, state: used.presets.has(p.id) ? 'sel' : '', swatch: swatch(p) })));
  const seqs = $derived<Tile[]>((show?.sequences ?? []).map((s) => ({ id: s.id, label: s.name, state: running.has(s.id) ? 'run' : '' })));
  const count = (k: string) => k === 'phaser' ? show?.phasers.length ?? 0 : show?.presets.filter((p) => p.kind === k).length ?? 0;

  function tapPreset(n: number, empty: boolean) {
    const words = ui.presetPool === 'phaser' ? `Phaser ${n}` : `Preset ${pool!.pool}.${n}`;
    ui.object(words, empty ? () => {} : undefined);
  }
  const sourceText = $derived((prog?.sources ?? []).map((s) => 'group' in s
    ? `Group ${s.group} ${show?.groups.find((g) => g.id === s.group)?.name ?? ''}`.trim()
    : `Fixture ${s.fixture}`).join(' + '));
  const stepText = $derived(prog?.step != null ? `Next/Prev: fixture ${prog.selection[prog.step]} (${prog.step + 1} of ${prog.selection.length})` : '');
  const inactiveCount = $derived((prog?.inactive_lines?.length ?? 0) + Object.keys(prog?.inactive_values ?? {}).length);
</script>

<div class="program">
  <div class="main">
    <div class="row top">
      <Window title="Fixture sheet" info="{show?.fixtures.length ?? 0} fixtures" style="flex:1.6">
        {#snippet right()}<span class="yl">■</span> selected <span class="pg">■</span> active <span class="pgi">■</span> inactive <span class="pb">■</span> playback{/snippet}
        <FixtureSheet />
      </Window>
      <Pool title="Groups" info="tap adds to the selection" tiles={groups} columns={4} minSlots={16} style="flex:1" onTap={(id, empty) => ui.object(`Group ${id}`, empty ? () => {} : undefined)} />
    </div>
    <div class="row bottom">
      <section class="win" style="flex:1.6" aria-label="Presets">
        <div class="wt"><b>{ui.presetPool === 'phaser' ? 'Phasers' : `Presets ${pool?.pool} ${pool?.name}`}</b>
          <span style="flex:1"></span>
          {#each PRESET_POOLS as p}<button type="button" class="kind" class:on={ui.presetPool === p.kind} onclick={() => (ui.presetPool = p.kind)} title="Preset pool {p.pool} {p.name}">{p.pool} {p.short}{#if count(p.kind)}<span class="cnt">{count(p.kind)}</span>{/if}</button>{/each}
          <button type="button" class="kind" class:on={ui.presetPool === 'phaser'} onclick={() => (ui.presetPool = 'phaser')}>FX{#if count('phaser')}<span class="cnt">{count('phaser')}</span>{/if}</button>
        </div>
        <div class="wb"><Pool title="Presets" bare tiles={presetTiles} columns={6} minSlots={18} onTap={tapPreset} /></div>
      </section>
      <Pool title="Sequences" info="pool" tiles={seqs} columns={4} minSlots={12} style="flex:1" onTap={(id, empty) => ui.object(`Sequence ${id}`, empty ? () => {} : undefined)} />
    </div>
  </div>
  <section class="win dock" aria-label="Command keys">
    <div class="wt"><b>Command keys</b></div>
    <CommandKeys />
    <div class="status">
      <div><span class="yl">{prog?.selection.length ?? 0} selected</span>{#if sourceText} · {sourceText}{/if}</div>
      {#if stepText}<div class="yl">{stepText}</div>{/if}
      {#if inactiveCount}<div class="pgi">{inactiveCount} inactive programmer entr{inactiveCount === 1 ? 'y' : 'ies'}: on stage, not stored</div>{/if}
      <div class="dim">Clear: selection, then active values go inactive, then everything.</div>
    </div>
  </section>
</div>
<EncoderBar />

<style>
  .program { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .row { display: flex; gap: 2px; min-height: 0; }
  .top { flex: 1.25; }
  .bottom { flex: 1; }
  .dock { width: 318px; flex: none; }
  .status { padding: 8px 10px; font-size: 11px; line-height: 1.5; border-top: 1px solid var(--line); }
  .kind { height: 20px; padding: 0 6px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; display: flex; gap: 4px; align-items: center; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
  .cnt { color: var(--dim); font-family: var(--mono); }
</style>
