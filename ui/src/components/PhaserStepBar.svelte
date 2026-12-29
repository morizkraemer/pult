<script lang="ts">
  // MA3 Phaser Editor step bar: a square per step (yellow = picked, edits
  // and the 2D tools change it; grey = left alone), tap toggles a step,
  // ‹ › pick the previous / next step alone, the readout says what is
  // picked (MA3 "2/4", "1../4" for several, "*/4" for all), All picks
  // every step. It is the same step as the encoder bar's step bar. The
  // keys at the end switch the encoder bar between MA3's Preset Bar, 2D
  // Bar and Phaser Bar.
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FEATURE_GROUPS } from '../lib/attributes';
  import { layerGroupOf } from '../lib/steps';
  import Icon from './Icon.svelte';

  let { size = 'L' }: { size?: 'S' | 'M' | 'L' } = $props();
  const p = $derived(pe.phaser);
  const n = $derived(p?.steps.length ?? 0);
  const readout = $derived.by(() => {
    if (pe.selStep === null) return `*/${n}`;
    if (pe.ghost) return `${n + 1}/${n}`;
    const k = pe.pickedSteps;
    return k.length > 1 ? `${k[0] + 1}../${n}` : `${(pe.selStep ?? 0) + 1}/${n}`;
  });
  const bar = $derived(ui.encoderLayer === 'twod' ? '2d' : layerGroupOf(ui.encoderLayer).id === 'values' ? 'preset' : 'phaser');
  function pickBar(b: 'preset' | '2d' | 'phaser') {
    if (b === 'preset') ui.encoderLayer = 'absolute';
    else if (b === 'phaser') ui.encoderLayer = 'speed';
    else {
      ui.encoderLayer = 'twod';
      const pos = FEATURE_GROUPS.find((g) => g.name === 'Position');
      if (pos) ui.featureGroup = pos;
    }
  }
  // Squares that fit; the rest scroll.
  const shown = $derived(Array.from({ length: n }, (_, i) => i));
</script>

{#if p}
  <div class="sbar s{size}" role="toolbar" aria-label="Step bar">
    <button type="button" class="k ar" aria-label="Previous step" onclick={() => pe.stepBy(-1)}><Icon n="left" /></button>
    {#if size !== 'S'}
      <div class="sq">
        {#each shown as i (i)}
          <button type="button" class="st" class:on={pe.picked(i)} aria-pressed={pe.picked(i)} onclick={() => pe.togglePick(i)} title="Tap: step {i + 1} on / off">
            <span class="ic">{pe.picked(i) ? '●' : '○'}</span>{i + 1}
          </button>
        {/each}
        <button type="button" class="st empty" class:on={pe.ghost} title="New step after the current one" onclick={() => { pe.addStep(); pe.flush(); }}>+</button>
      </div>
    {/if}
    <button type="button" class="k ar" aria-label="Next step" onclick={() => pe.stepBy(1)}><Icon n="right" /></button>
    <span class="ro m" title="Picked steps">{readout}</span>
    <button type="button" class="k" class:on={pe.selStep === null} onclick={() => (pe.step = pe.selStep === null ? 0 : null)}>All</button>
    {#if size === 'L'}
      <span class="sep"></span>
      <span class="lbl">Encoder bar</span>
      {#each [['preset', 'Preset'], ['2d', '2D'], ['phaser', 'Phaser']] as const as [id, label]}
        <button type="button" class="k rb" class:on={bar === id} disabled={id === '2d' && !pe.panTilt} onclick={() => pickBar(id)}>{label}</button>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .sbar { display: flex; align-items: center; gap: 4px; padding: 4px 6px; border-top: 1px solid #262626; background: #121212; min-width: 0; flex: none; }
  .sq { display: flex; gap: 3px; overflow-x: auto; min-width: 0; scrollbar-width: none; }
  .st { flex: none; min-width: 42px; height: 30px; display: inline-flex; align-items: center; justify-content: center; gap: 4px; border: 1px solid #333; background: #2a2a2a; color: #9a9a9a; border-radius: 3px; font: 600 12px var(--mono, monospace); cursor: pointer; }
  .st .ic { font-size: 9px; }
  .st.on { color: var(--sel); border-color: #6b5a10; background: #26220f; }
  .st.empty { background: #141414; color: #5a5a5a; border-style: dashed; }
  .k { flex: none; height: 30px; min-width: 34px; padding: 0 10px; border: 1px solid #333; background: #1e1e1e; color: #ddd; border-radius: 3px; font-size: 12px; cursor: pointer; }
  .k.on { color: #111; background: var(--sel); border-color: var(--sel); }
  .k:disabled { opacity: .35; cursor: default; }
  .ar { font-size: 16px; padding: 0 8px; }
  .ro { flex: none; min-width: 52px; text-align: center; color: var(--sel); font-size: 13px; }
  .sep { width: 1px; align-self: stretch; background: #2a2a2a; margin: 0 4px; flex: none; }
  .lbl { color: #8f8f8f; font-size: 11px; flex: none; }
  .rb.on { background: #2b3a55; color: #fff; border-color: #7fa6e8; }
  .sS .ro { min-width: 40px; }
</style>
