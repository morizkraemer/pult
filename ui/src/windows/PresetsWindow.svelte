<script lang="ts">
  import { findLook } from '../lib/appearance';
  import { presetColor } from '../lib/color';
  // A preset pool. "dynamic" follows the encoder bar's feature group, as
  // MA3's Dynamic preset pool does; a fixed pool shows one kind.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import { PRESET_POOLS, presetNumber, type Preset, type PresetKind, type Tile } from '../lib/types';
  import { presetModes } from '../lib/presetSteps';
  import { presetPhaser } from '../lib/phaser';
  import Pool from '../components/Pool.svelte';
  import PresetPicture from '../components/PresetPicture.svelte';
  import { presetPicture } from '../lib/presetPicture';
  import { storePrefs } from '../lib/storePrefs.svelte';
  import { presetFits } from '../lib/presetFits';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { id, settings = {}, head }: { id: string; settings?: WindowSettings; head?: PoolHead } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const dynamic = $derived(!settings.pool || settings.pool === 'dynamic');
  // A window saved on the old Phasers pool shows the All pool.
  const kind = $derived<PresetKind>(dynamic ? ui.presetPool : settings.pool === 'phaser' ? 'all' : (settings.pool as PresetKind));
  const pool = $derived(PRESET_POOLS.find((p) => p.kind === kind));
  const used = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('preset' in l.content ? [l.content.preset] : []))));

  // MA3: presets with nothing for the selection are greyed out (the engine refuses them).
  const sel = $derived(prog?.selection ?? []);
  // A preset holding a phaser is marked (MA3 shows its phaser symbol).
  const tiles = $derived<Tile[]>((show?.presets ?? []).filter((p) => p.kind === kind).map((p) => ({ id: presetNumber(p), label: p.name, look: findLook(show, p.appearance), state: used.has(p.id) ? 'sel' : '', cls: show && !presetFits(show, p, sel) ? 'nofit' : undefined, swatch: show && !presetPhaser(p) && !presetPicture(show, p) ? presetColor(show, p) : undefined, phaser: !!presetPhaser(p), modes: presetModes(p) })));
  // The picture in each tile's middle (MA3 draws one on every preset).
  const pics = $derived(new Map((show?.presets ?? []).filter((p) => p.kind === kind).map((p) => [presetNumber(p), show ? presetPicture(show, p) : undefined])));
  // MA3 shows the pool's default preset mode as one letter in the title's top right.
  const modeLetter = $derived((storePrefs.get().presetMode ?? 'selective')[0].toUpperCase());
  const count = (k: string) => show?.presets.filter((p) => p.kind === k).length ?? 0;
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  function pick(k: PresetKind) {
    if (dynamic) ui.presetPool = k;
    else screens.setWindowSettings(id, { pool: k });
  }
  function swipe(t: Tile, empty: boolean): SwipeTarget {
    const words = `Preset ${pool!.pool}.${t.id}`;
    const p = show?.presets.find((x) => x.kind === kind && presetNumber(x) === t.id);
    return { words, name: t.label, empty, edit: t.phaser ? () => { ui.line = ''; ui.run(`Edit ${words}`); } : undefined,
      settings: p ? () => (ui.presetSettings = p.id) : undefined };
  }
  function tap(n: number, empty: boolean) {
    ui.object(`Preset ${pool!.pool}.${n}`, empty ? () => {} : undefined);
  }
</script>

{#if !head}
<div class="kinds">
  <span class="dim">{dynamic ? 'Dynamic' : 'Fixed'}</span>
  {#each PRESET_POOLS as p}<button type="button" class="kind" class:on={kind === p.kind} onclick={() => pick(p.kind)}>{p.pool} {p.short}{#if count(p.kind)}<span class="cnt">{count(p.kind)}</span>{/if}</button>{/each}
</div>
{/if}
{#snippet picture(t: Tile)}
  {@const pic = pics.get(t.id)}
  {#if pic}<PresetPicture {pic} uid="{id}-{t.id}" />{/if}
{/snippet}

<Pool title="Presets" bare head={head && { ...head, title: `${pool?.pool} ${pool?.name}`, mark: `${dynamic ? 'Dyn ' : ''}${modeLetter}` }} {tiles} {columns} minSlots={18} showEmpty={settings.empty !== false} onTap={tap} {swipe} {picture} />

<style>
  .kinds { display: flex; gap: 2px; padding: 3px 3px 0; align-items: center; flex-wrap: wrap; font-size: 10px; }
  .kinds .dim { padding: 0 4px; }
  .kind { height: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; display: flex; gap: 4px; align-items: center; }
  .kind.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .cnt { color: var(--dim); font-family: var(--mono); }
</style>
