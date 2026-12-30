<script lang="ts">
  // Sequence editor (Edit Sequence n): the real Sequence sheet in
  // the pop-up frame; the Settings cell swaps it for the sequence's settings.
  import { untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { exclusiveSpec } from '../lib/pickSpecs';
  import SequenceSheet from '../windows/SequenceSheet.svelte';
  import SequenceSettings from './SequenceSettings.svelte';
  import { POOL_COLOR } from '../lib/poolColors';
  import BigPop from './BigPop.svelte';

  let { id, start = false, onClose }: { id: number; start?: boolean; onClose: () => void } = $props();
  const q = $derived(engine.show?.sequences.find((x) => x.id === id));
  let sheet = $state<WindowSettings>({ panels: 'all' });
  let set = $state(untrack(() => start));
</script>

<BigPop no="Sequence {id}" name={q?.name || `Sequence ${id}`} color={POOL_COLOR.sequences} words="Sequence {id}" look={q?.appearance ?? null} {onClose}
  cells={[{ k: 'Exclusive group', v: q?.exclusive_group ? `Group ${q.exclusive_group}` : 'None', dd: () => exclusiveSpec(engine.show, q, (n) => engine.fire({ cmd: 'edit', op: 'update_sequence', id, exclusive_group: n } as never)) },
    { k: 'Cue sheet', v: 'Cues', on: !set, run: () => (set = false) }, { k: 'Sequence', v: 'Settings', on: set, run: () => (set = true) }]}>
  {#if set}<div class="s"><SequenceSettings {id} bare cols={innerWidth < 860 ? 2 : 4} /></div>
  {:else}<div class="c"><SequenceSheet settings={{ ...sheet, sequence: id }} onset={(s) => (sheet = { ...sheet, ...s })} /></div>{/if}
</BigPop>

<style>
  .s { flex: 1; min-height: 0; overflow: auto; }
  .c { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .c > :global(*) { flex: 1; min-height: 0; }
</style>
