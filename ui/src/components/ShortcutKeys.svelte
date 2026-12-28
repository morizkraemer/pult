<script lang="ts">
  import Icon from './Icon.svelte';
  // ShCuts, Keys and ABC: in the header, or on the command line when the
  // screen has no header (Moriz, 17 Dec).
  import { device } from '../lib/device.svelte';
  import { keysPopup } from '../lib/keysPopup.svelte';
  import { shortcuts, keyText, doesText } from '../lib/shortcuts.svelte';
  import { screens } from '../lib/screen.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import { cmdKeys } from '../lib/cmdKeys.svelte';
  let { small = false }: { small?: boolean } = $props();
  let vw = $state(1440);
  const hint = $derived(shortcuts.list.map((s) => `${keyText(s.key)} ${doesText(s.does)}`).join(' · '));
</script>

<svelte:window bind:innerWidth={vw} />
<!-- MA3 ShCuts (F10): the PC keyboard's letters press command keys. Yellow = on,
     red = on but standing aside while a name pop-up / calculator / other field takes typing.
     A phone has no PC keyboard to make shortcuts of and no room: ShCuts hides (F10 still works). -->
{#if !(device.touch && vw < 700)}
<button type="button" class="abc sc" class:small class:on={shortcuts.on && !shortcuts.suspended} class:sus={shortcuts.suspended}
  onpointerdown={(e) => e.preventDefault()} onclick={() => shortcuts.toggle()} use:holdAction={() => (screens.menu = 'shortcuts')} aria-pressed={shortcuts.on}
  title={shortcuts.suspended ? 'Keyboard shortcuts paused while typing elsewhere (F10)' : shortcuts.on ? `Keyboard shortcuts on: ${hint} (F10, right-click or hold to edit)` : 'Keyboard shortcuts off: the keyboard types commands (F10, right-click or hold to edit)'}>ShCuts</button>
{/if}
<!-- The command section as a pop-up (Command keys window's keys). -->
<button type="button" class="abc" class:small class:on={keysPopup.open} onpointerdown={(e) => e.preventDefault()} onclick={() => keysPopup.toggle()}
  aria-label="Show the command keys" title="Command keys pop-up">Keys</button>
{#if device.touch && cmdKeys.abc}
  <button type="button" class="abc" class:small class:on={cmdKeys.abcOn} onpointerdown={(e) => e.preventDefault()} onclick={() => cmdKeys.abc?.()}
    aria-label="Show the on-screen keyboard"><Icon n="keyboard" size={18} /></button>
{/if}

<style>
  .abc { height: 32px; padding: 0 12px; flex: none; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; font-size: 11px; color: #a8a8a8; }
  .abc.small { height: 26px; padding: 0 10px; position: relative; overflow: visible; }
  /* In the header: the whole header height and half the gap on each side are touch area. */
  .abc.small::after { content: ''; position: absolute; top: -6px; bottom: -6px; left: -7px; right: -7px; }
  .abc.sus { border-color: #6b2f2f; color: var(--warn); background: #2a1616; }
  .abc.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
</style>
