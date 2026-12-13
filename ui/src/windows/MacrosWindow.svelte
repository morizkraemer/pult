<script lang="ts">
  // Macro pool (board "11 Macros"): a tap runs the macro, an empty tile
  // opens a new one in the editor. With Store/Edit/Delete/Label typed, the
  // tap completes the command, as on MA3.
  import { findLook } from '../lib/appearance';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { settings = {}, head }: { settings?: WindowSettings; head?: PoolHead } = $props();
  const tiles = $derived<Tile[]>(ui.macros.map((m) => ({ id: m.id, label: m.name || `Macro ${m.id}`, look: findLook(engine.show, m.appearance), cols: [String(m.lines.length), m.lines[0] ?? ''], state: ui.runningMacros.includes(m.id) ? 'run' : '' })));
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Macro ${t.id}`, name: t.label, empty,
    edit: () => { ui.line = ''; ui.run(`Edit Macro ${t.id}`); } });

  function tap(id: number, empty: boolean) {
    if (empty && !ui.line.trim()) { ui.run(`Store Macro ${id}`); return; }
    ui.object(`Macro ${id}`);
  }
</script>

<Pool title="Macros" bare {head} {tiles} {columns} minSlots={15} showEmpty={settings.empty !== false} onTap={tap} {swipe} colNames={['Lines', 'First line']} />
{#if !tiles.length && !head}<p class="dim hint">Tap an empty tile to write a macro: one command line per row. Edit Macro 3 changes one.</p>{/if}

<style>
  .hint { margin: 4px 8px; font-size: 11px; }
</style>
