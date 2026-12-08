<script lang="ts">
  import { presetColor } from '../lib/color';
  // A preset pool. "dynamic" follows the encoder bar's feature group, as
  // MA3's Dynamic preset pool does; a fixed pool shows one kind.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { PRESET_POOLS, presetNumber, type Preset, type PresetKind, type Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { id, settings = {} }: { id: string; settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const dynamic = $derived(!settings.pool || settings.pool === 'dynamic');
  const kind = $derived<PresetKind | 'phaser'>(dynamic ? ui.presetPool : (settings.pool as PresetKind));
  const pool = $derived(PRESET_POOLS.find((p) => p.kind === kind));
  const used = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('preset' in l.content ? [l.content.preset] : []))));
  const usedPh = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('phaser' in l.content ? [l.content.phaser] : []))));

  const tiles = $derived<Tile[]>(kind === 'phaser'
    ? (show?.phasers ?? []).map((p) => ({ id: p.id, label: p.name, state: usedPh.has(p.id) ? 'sel' : '' }))
    : (show?.presets ?? []).filter((p) => p.kind === kind).map((p) => ({ id: presetNumber(p), label: p.name, state: used.has(p.id) ? 'sel' : '', swatch: show ? presetColor(show, p) : undefined })));
  const count = (k: string) => (k === 'phaser' ? show?.phasers.length ?? 0 : show?.presets.filter((p) => p.kind === k).length ?? 0);
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  function pick(k: PresetKind | 'phaser') {
    if (dynamic) ui.presetPool = k;
    else screens.setWindowSettings(id, { pool: k });
  }
  function swipe(t: Tile, empty: boolean): SwipeTarget {
    if (kind === 'phaser') return { words: `Phaser ${t.id}`, name: t.label, empty, noMove: usedPh.has(t.id) ? 'clear the programmer first' : undefined,
      edit: () => { ui.line = ''; ui.run(`Edit Phaser ${t.id}`); } };
    return { words: `Preset ${pool!.pool}.${t.id}`, name: t.label, empty };
  }
  function tap(n: number, empty: boolean) {
    const words = kind === 'phaser' ? `Phaser ${n}` : `Preset ${pool!.pool}.${n}`;
    ui.object(words, empty ? () => {} : undefined);
  }
</script>

<div class="kinds">
  <span class="dim">{dynamic ? 'Dynamic' : 'Fixed'}</span>
  {#each PRESET_POOLS as p}<button type="button" class="kind" class:on={kind === p.kind} onclick={() => pick(p.kind)}>{p.pool} {p.short}{#if count(p.kind)}<span class="cnt">{count(p.kind)}</span>{/if}</button>{/each}
  <button type="button" class="kind" class:on={kind === 'phaser'} onclick={() => pick('phaser')}>FX{#if count('phaser')}<span class="cnt">{count('phaser')}</span>{/if}</button>
</div>
<Pool title="Presets" bare {tiles} {columns} minSlots={18} showEmpty={settings.empty !== false} onTap={tap} {swipe} />

<style>
  .kinds { display: flex; gap: 2px; padding: 3px 3px 0; align-items: center; flex-wrap: wrap; font-size: 10px; }
  .kinds .dim { padding: 0 4px; }
  .kind { height: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; display: flex; gap: 4px; align-items: center; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
  .cnt { color: var(--dim); font-family: var(--mono); }
</style>
