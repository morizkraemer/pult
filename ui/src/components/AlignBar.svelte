<script lang="ts">
  // MA3 Align Bar: the Align modes and transitions as keys. One row, or modes above
  // transitions. In its own window, under the Selection grid and in the encoder bar's pop-up.
  import { engine } from '../lib/engine.svelte';
  import { ALIGNS, TRANSITIONS } from '../lib/matricks';
  import { toMatricks, type Align, type AlignTransition } from '../lib/types';

  let { rows = 1 }: { rows?: 1 | 2 } = $props();
  const m = $derived(toMatricks(engine.snap?.state.programmer?.matricks));
  const set = (to: { align?: Align; align_transition?: AlignTransition }) => engine.fire({ cmd: 'set_matricks', matricks: { ...m, ...to } });
</script>

<div class="ab" class:two={rows === 2}>
  <div class="g" role="group" aria-label="Align" style="--n:{ALIGNS.length}">
    {#each ALIGNS as a (a.id)}
      <button type="button" class="tile c k" class:sel={m.align === a.id} aria-pressed={m.align === a.id} aria-label="Align {a.id}" title={a.name} onclick={() => set({ align: a.id })}>{a.sym}</button>
    {/each}
  </div>
  <div class="g" role="group" aria-label="Align transition" style="--n:{TRANSITIONS.length}">
    {#each TRANSITIONS as t (t.id)}
      <button type="button" class="tile c k" class:sel={m.align_transition === t.id} aria-pressed={m.align_transition === t.id} title={t.name} onclick={() => set({ align_transition: t.id })}>{t.sym}</button>
    {/each}
  </div>
</div>

<style>
  .ab { height: 100%; min-width: 0; min-height: 0; display: flex; gap: 10px; }
  .ab.two { flex-direction: column; gap: 4px; }
  /* Keys of one kind touch, as in the Selection grid's tools. */
  .g { flex: var(--n) 1 0; min-width: 0; min-height: 0; display: flex; }
  .two .g { flex: 1 1 0; }
  .k { flex: 1 1 0; min-width: 0; height: 100%; padding: 0; border-radius: 0; font-size: 14px; }
  .k + .k { margin-left: -1px; }
  .k:first-child { border-radius: 3px 0 0 3px; } .k:last-child { border-radius: 0 3px 3px 0; }
  .k.sel { position: relative; z-index: 1; }
</style>
