<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Forms window (board 19A): MA3-style shapes for the edited phaser. Tap a
  // form: the attributes the editor shows (Pan + Tilt in 2D) get new steps
  // in the edited layer; speed and phase stay. With no phaser yet, it
  // starts one on the selection first.
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { engine } from '../lib/engine.svelte';
  import { FORMS, type Form } from '../lib/phaserForms';

  const p = $derived(pe.phaser);
  const hasSel = $derived((engine.snap?.state.programmer.selection.length ?? 0) > 0);
  let last = $state<Form | null>(null);
  async function tap(f: Form) {
    if (!pe.phaser) {
      if (!hasSel) return;
      await pe.startNew();
    }
    pe.form(f);
    pe.flush();
    last = f;
  }
</script>

<div class="forms" use:scrollbar>
  {#each FORMS as f, i (f)}
    <button type="button" class="tile" class:sel={last === f} disabled={!p && !hasSel} onclick={() => tap(f)}>
      <span class="n">{i + 1}</span><span class="l">{f}</span>
    </button>
  {/each}
  <div class="dim note">{p ? `For ${pe.view === '2d' && pe.panTilt ? 'Pan + Tilt' : pe.attr}, ${pe.relative ? 'relative' : 'absolute'} layer.` : hasSel ? 'Starts a phaser on the selection.' : 'Select fixtures first.'}</div>
</div>

<style>
  .forms { height: 100%; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); grid-auto-rows: 46px; gap: 2px; padding: 3px; align-content: start; }
  .tile:disabled { opacity: .4; }
  .note { grid-column: 1 / -1; font-size: 11px; padding: 2px 4px; }
</style>
