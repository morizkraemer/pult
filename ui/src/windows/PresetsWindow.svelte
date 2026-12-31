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
  import { poolActions, type PoolAction } from '../lib/poolAction';
  import { presetMatricks } from '../lib/presetMatricks';
  import { presetPhaser } from '../lib/phaser';
  import Pool from '../components/Pool.svelte';
  import { isRange } from '../lib/presetRange';
  import { allSources, linkMark } from '../lib/presetLinks';
  import { presetPicture } from '../lib/presetPicture';
  import { storePrefs } from '../lib/storePrefs.svelte';
  import { presetFits, presetFixtures } from '../lib/presetFits';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { id, settings = {}, head }: { id: string; settings?: WindowSettings; head?: PoolHead } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const dynamic = $derived(!settings.pool || settings.pool === 'dynamic');
  // A window saved on the old Phasers pool shows the All pool.
  const kind = $derived<PresetKind>(dynamic ? ui.presetPool : settings.pool === 'phaser' ? 'all' : (settings.pool as PresetKind));
  const pool = $derived(PRESET_POOLS.find((p) => p.kind === kind));
  // On its own, so a turned encoder (new values, same lines) leaves the tiles alone.
  const lines = $derived(prog?.lines);
  const used = $derived(new Set((lines ?? []).flatMap((l) => ('preset' in l.content ? [l.content.preset] : []))));

  // MA3: presets with nothing for the selection are greyed out (the engine refuses them).
  const selection = $derived(prog?.selection);
  const sel = $derived(selection ?? []);
  const given = $derived(show ? allSources(show) : new Set<number>());
  // A preset holding a phaser is marked (MA3 shows its phaser symbol).
  const tiles = $derived<Tile[]>((show?.presets ?? []).filter((p) => p.kind === kind).map((p) => ({ id: presetNumber(p), label: p.name, look: findLook(show, p.appearance), state: used.has(p.id) ? 'sel' : '', cls: show && !presetFits(show, p, sel) ? 'nofit' : undefined, swatch: show && !presetPhaser(p) && !presetPicture(show, p) ? presetColor(show, p) : undefined, phaser: !!presetPhaser(p), matricks: !!presetMatricks(p), range: isRange(p), link: linkMark(p, given), action: poolActions('presets').find((a) => a === p.action), modes: presetModes(p), ...(p.lock ? { locked: true } : {}) })));
  // The picture in each tile's middle (MA3 draws one on every preset).
  const pics = $derived(new Map((show?.presets ?? []).filter((p) => p.kind === kind).map((p) => [presetNumber(p), show ? presetPicture(show, p) : undefined])));
  const picture = (n: number) => pics.get(n);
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
    return { words, name: t.label, empty, edit: true,
      settings: p ? () => (ui.poolSettings = { pool: 'preset', id: p.id }) : undefined };
  }
  function tap(n: number, empty: boolean) {
    ui.object(`Preset ${pool!.pool}.${n}`, empty ? () => {} : undefined);
  }
  // Pool action SelFix / At (MA3): nothing selected = select the fixtures the preset fits; the next tap calls it.
  function act(n: number, a: PoolAction) {
    if (a !== 'selfix') { tap(n, false); return; }
    const p = show?.presets.find((x) => x.kind === kind && presetNumber(x) === n);
    const fixtures = show && p && !sel.length ? presetFixtures(show, p) : [];
    if (fixtures.length) engine.fire({ cmd: 'select', fixtures, mode: 'add' });
    else tap(n, false);
  }
</script>

{#if !head}
<div class="kinds">
  <span class="dim">{dynamic ? 'Dynamic' : 'Fixed'}</span>
  {#each PRESET_POOLS as p}<button type="button" class="kind" class:on={kind === p.kind} onclick={() => pick(p.kind)}>{p.pool} {p.short}{#if count(p.kind)}<span class="cnt">{count(p.kind)}</span>{/if}</button>{/each}
</div>
{/if}
<Pool title="Presets" bare head={head && { ...head, title: `${pool?.pool} ${pool?.name}`, mark: `${dynamic ? 'Dyn ' : ''}${modeLetter}` }} {tiles} {columns} minSlots={18} showEmpty={settings.empty !== false} onTap={tap} {act} {swipe} {picture} />

<style>
  .kinds { display: flex; gap: 2px; padding: 3px 3px 0; align-items: center; flex-wrap: wrap; font-size: 10px; }
  .kinds .dim { padding: 0 4px; }
  .kind { height: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; display: flex; gap: 4px; align-items: center; }
  .kind.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .cnt { color: var(--dim); font-family: var(--mono); }
</style>
