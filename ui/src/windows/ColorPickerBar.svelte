<script lang="ts">
  // Title bar of the Color picker window: mode tabs (HSB Fader Gels Wheels)
  // when the window is wide, one cycling chip when narrow (board D), and the
  // step the picker writes to (board E).
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { PICKER_MODES, type PickerMode } from '../lib/pickerState.svelte';
  import { stepBar } from '../lib/steps';
  import type { WindowSpec } from '../lib/layout';
  import PickDropdown from '../components/PickDropdown.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import Icon from '../components/Icon.svelte';

  let { win }: { win?: WindowSpec } = $props();
  const mode = $derived<PickerMode>((win?.settings?.mode as PickerMode) ?? 'hsb');
  const set = (m: PickerMode) => win && screens.setWindowSettings(win.id, { mode: m });
  const cycle = () => { const i = PICKER_MODES.findIndex((x) => x.id === mode); set(PICKER_MODES[(i + 1) % PICKER_MODES.length].id); };
  const sb = $derived(stepBar(engine.snap?.state.programmer, engine.snap?.selection?.phaser_steps));
  const wide = $derived((win?.w ?? 0) >= 7);
  const stop = (e: Event) => e.stopPropagation();
  // Narrow: tap = next mode, hold or right-click = the list (like the cycling settings tiles).
  let at = $state<DOMRect | null>(null);
  let holdAt: DOMRect | null = null;
</script>

<div class="cpb" onpointerdown={stop} role="group" aria-label="Color picker mode">
  {#if wide}
    {#each PICKER_MODES as m (m.id)}
      <button type="button" class="tile c" class:sel={mode === m.id} onclick={() => set(m.id)}>{m.name}</button>
    {/each}
    {#if (win?.w ?? 0) >= 9 && (sb.m > 1 || sb.cur > 0)}<span class="step" title="The picker writes to this step">Step {sb.text}</span>{/if}
  {:else}
    <button type="button" class="tile c sel" onclick={cycle} aria-label="Mode {mode}: tap for the next, hold for the list" aria-haspopup="listbox"
      onpointerdown={(e) => (holdAt = e.currentTarget.getBoundingClientRect())} use:holdAction={() => (at = holdAt)}><span class="iw">{PICKER_MODES.find((x) => x.id === mode)?.name} <Icon n="down" /></span></button>
  {/if}
</div>
{#if at}
  <PickDropdown {at} onclose={() => (at = null)} spec={() => ({ title: 'Color picker mode', numbers: false,
    choices: PICKER_MODES.map((m) => ({ words: m.id, no: '', name: m.name, on: m.id === mode })), onpick: (w) => w && set(w as PickerMode) })} />
{/if}

<style>
  .cpb { display: flex; gap: 2px; height: 20px; min-width: 0; align-items: stretch; }
  .cpb .tile { padding: 0 8px; font-size: 12px; min-height: 0; }
  .step { align-self: center; margin-left: 6px; font-size: 11px; color: var(--phaser, #b48cff); white-space: nowrap; }
</style>
