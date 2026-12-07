<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { Preset, PresetKind, Tile } from '../lib/types';
  import Window from '../components/Window.svelte';
  import Pool from '../components/Pool.svelte';
  import FixtureSheet from '../components/FixtureSheet.svelte';
  import CommandKeys from '../components/CommandKeys.svelte';
  import EncoderBar from '../components/EncoderBar.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const running = $derived(new Set(engine.snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []));
  const usedPresets = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('preset' in l.content ? [l.content.preset] : []))));

  let kind = $state<PresetKind | 'any'>('any');
  const KINDS: (PresetKind | 'any')[] = ['any', 'dimmer', 'position', 'color', 'beam', 'gobo', 'all'];

  function swatch(p: Preset): string | undefined {
    const g = p.global ?? {};
    if (g.ColorR === undefined && g.ColorG === undefined && g.ColorB === undefined) return undefined;
    const c = (v = 0) => Math.round(Math.min(1, v + (g.ColorW ?? 0) * 0.6) * 255);
    return `rgb(${c(g.ColorR)},${c(g.ColorG)},${c(g.ColorB)})`;
  }

  const groups = $derived<Tile[]>((show?.groups ?? []).map((g) => ({ id: g.id, label: g.name, state: prog?.selection_group === g.id ? 'sel' : '' })));
  const presets = $derived<Tile[]>((show?.presets ?? []).filter((p) => kind === 'any' || p.kind === kind)
    .map((p) => ({ id: p.id, label: p.name, state: usedPresets.has(p.id) ? 'sel' : '', swatch: swatch(p) })));
  const seqs = $derived<Tile[]>((show?.sequences ?? []).map((s) => ({ id: s.id, label: s.name, state: running.has(s.id) ? 'run' : '' })));
  const fixtureCount = $derived(prog?.selection.length ?? 0);
</script>

<div class="program">
  <div class="main">
    <div class="row top">
      <Window title="Fixture sheet" info="{show?.fixtures.length ?? 0} fixtures" style="flex:1.6">
        {#snippet right()}<span class="yl">■</span> selected <span class="pg">■</span> programmer <span class="pb">■</span> playback{/snippet}
        <FixtureSheet />
      </Window>
      <Pool title="Groups" info="pool" tiles={groups} columns={4} minSlots={16} style="flex:1" onTap={(id, empty) => ui.object(`Group ${id}`, empty ? () => {} : undefined)} />
    </div>
    <div class="row bottom">
      <section class="win" style="flex:1.6" aria-label="Presets">
        <div class="wt"><b>Presets</b><span>{presets.length} shown</span><span style="flex:1"></span>
          {#each KINDS as k}<button type="button" class="kind" class:on={kind === k} onclick={() => (kind = k)}>{k === 'any' ? 'Any' : k[0].toUpperCase() + k.slice(1)}</button>{/each}
        </div>
        <div class="wb"><Pool title="Presets" bare tiles={presets} columns={6} minSlots={18} onTap={(id, empty) => ui.object(`Preset ${id}`, empty ? () => {} : undefined)} /></div>
      </section>
      <Pool title="Sequences" info="pool" tiles={seqs} columns={4} minSlots={12} style="flex:1" onTap={(id, empty) => ui.object(`Sequence ${id}`, empty ? () => {} : undefined)} />
    </div>
  </div>
  <section class="win dock" aria-label="Command keys">
    <div class="wt"><b>Command keys</b></div>
    <CommandKeys />
    <div class="status">
      <div><span class="yl">{fixtureCount} selected</span>{#if prog?.selection_group != null} · from group {prog.selection_group}{/if}</div>
      <div class="dim">Clear: first the selection, then active values go inactive, then everything.</div>
      <div class="dim">Store, Delete, Label and Assign wait for a target: tap a pool tile or an executor.</div>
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
  .kind { height: 20px; padding: 0 7px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
</style>
