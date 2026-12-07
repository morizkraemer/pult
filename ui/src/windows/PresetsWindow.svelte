<script lang="ts">
  // A preset pool. "dynamic" follows the encoder bar's feature group, as
  // MA3's Dynamic preset pool does; a fixed pool shows one kind.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { PRESET_POOLS, presetNumber, type Preset, type PresetKind, type Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';

  let { id, settings = {} }: { id: string; settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const dynamic = $derived(!settings.pool || settings.pool === 'dynamic');
  const kind = $derived<PresetKind | 'phaser'>(dynamic ? ui.presetPool : (settings.pool as PresetKind));
  const pool = $derived(PRESET_POOLS.find((p) => p.kind === kind));
  const used = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('preset' in l.content ? [l.content.preset] : []))));
  const usedPh = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('phaser' in l.content ? [l.content.phaser] : []))));

  function swatch(p: Preset): string | undefined {
    const g = p.global ?? {};
    if (g.ColorR === undefined && g.ColorG === undefined && g.ColorB === undefined) return undefined;
    const c = (v = 0) => Math.round(Math.min(1, v + (g.ColorW ?? 0) * 0.6) * 255);
    return `rgb(${c(g.ColorR)},${c(g.ColorG)},${c(g.ColorB)})`;
  }
  const tiles = $derived<Tile[]>(kind === 'phaser'
    ? (show?.phasers ?? []).map((p) => ({ id: p.id, label: p.name, state: usedPh.has(p.id) ? 'sel' : '' }))
    : (show?.presets ?? []).filter((p) => p.kind === kind).map((p) => ({ id: presetNumber(p), label: p.name, state: used.has(p.id) ? 'sel' : '', swatch: swatch(p) })));
  const count = (k: string) => (k === 'phaser' ? show?.phasers.length ?? 0 : show?.presets.filter((p) => p.kind === k).length ?? 0);
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  function pick(k: PresetKind | 'phaser') {
    if (dynamic) ui.presetPool = k;
    else screens.setWindowSettings(id, { pool: k });
  }
  function tap(n: number, empty: boolean) {
    const words = kind === 'phaser' ? `Phaser ${n}` : `Preset ${pool!.pool}.${n}`;
    ui.object(words, empty ? () => {} : undefined);
  }
</script>

<div class="kinds">
  <span class="dim">{dynamic ? 'Dynamic' : 'Fixed'}</span>
  {#each PRESET_POOLS as p}<button type="button" class="kind" class:on={kind === p.kind} onclick={() => pick(p.kind)} title="Preset pool {p.pool} {p.name}">{p.pool} {p.short}{#if count(p.kind)}<span class="cnt">{count(p.kind)}</span>{/if}</button>{/each}
  <button type="button" class="kind" class:on={kind === 'phaser'} onclick={() => pick('phaser')}>FX{#if count('phaser')}<span class="cnt">{count('phaser')}</span>{/if}</button>
</div>
<Pool title="Presets" bare {tiles} {columns} minSlots={18} showEmpty={settings.empty !== false} onTap={tap} />

<style>
  .kinds { display: flex; gap: 2px; padding: 3px 3px 0; align-items: center; flex-wrap: wrap; font-size: 10px; }
  .kinds .dim { padding: 0 4px; }
  .kind { height: 22px; padding: 0 6px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; display: flex; gap: 4px; align-items: center; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
  .cnt { color: var(--dim); font-family: var(--mono); }
</style>
