<script lang="ts">
  // A name to type, with Pult's screen keyboard (as in the Label pop-up).
  // `dock` tells the owner that the keyboard covers the bottom of the screen.
  import { onDestroy, tick } from 'svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import { device } from '../lib/device.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';
  import Icon from './Icon.svelte';

  let { value = $bindable(), dock = $bindable(false), label, onenter = () => {}, onescape = () => {} }:
    { value: string; dock?: boolean; label: string; onenter?: () => void; onescape?: () => void } = $props();
  let input = $state<HTMLInputElement>();
  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);

  const mode = $derived(keyboard.mode);
  const phone = $derived(vw < 600);
  const inline = $derived(mode === 'compact' && !phone);
  $effect(() => { dock = mode === 'full' || (mode === 'compact' && phone); });
  $effect(() => {
    const el = input;
    if (!el) return;
    keyboard.attach(el, { dock, onEnter: () => onenter(), onClose: () => {} });
  });
  tick().then(() => { input?.focus(); input?.select(); });
  onDestroy(() => keyboard.detach(input));
  function kb() { keyboard.mode = mode === 'hidden' ? keyboard.shown : 'hidden'; input?.focus(); }
  function onkeydown(e: KeyboardEvent) {
    const f = e.key === 'Escape' ? onescape : e.key === 'Enter' ? onenter : null;
    if (f) { e.preventDefault(); f(); }
  }
</script>

<svelte:window bind:innerWidth={vw} />

<div class="name">
  <input bind:this={input} type="text" bind:value aria-label={label} data-osk="off" autocomplete="off" spellcheck="false"
    inputmode={device.touch && mode !== 'hidden' ? 'none' : 'text'} {onkeydown} />
  <button type="button" class="kbt" class:on={mode !== 'hidden'} onpointerdown={(e) => e.preventDefault()} onclick={kb}
    aria-label={mode === 'hidden' ? 'Show the screen keyboard' : 'Hide the screen keyboard'} aria-pressed={mode !== 'hidden'}>
    <Icon n="keyboard" size={20} /></button>
</div>
{#if inline}<div class="kbin"><ScreenKeyboard size="compact" /></div>{/if}

<style>
  .name { display: grid; grid-template-columns: minmax(0, 1fr) 56px; gap: 6px; padding: 8px; }
  input { height: 44px; box-sizing: border-box; min-width: 0; background: #0b0b0b; border: 1px solid var(--sel); color: #f2f2f2; border-radius: 2px;
    font-family: var(--mono, ui-monospace, monospace); font-size: 16px; padding: 0 10px; user-select: text; outline: none; }
  input::selection { background: #5a4a14; color: #fff; }
  .kbt { height: 44px; display: flex; align-items: center; justify-content: center; padding: 0; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; }
  .kbt.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .kbin { height: 220px; border-top: 1px solid #3a3a3a; border-bottom: 1px solid #3a3a3a; flex: none; }
</style>
