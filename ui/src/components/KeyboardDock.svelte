<script lang="ts">
  // The screen keyboard docked along the bottom of the screen, for the
  // command line (ABC) and any text field on a touchscreen (canvas board B4).
  // The Label pop-up docks its own.
  import { keyboard } from '../lib/keyboard.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';
  import { swipey } from '../lib/swipey.svelte';

  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);
  const size = $derived(keyboard.shown === 'full' && vw >= 600 ? 'full' : 'compact');
  const show = $derived(!!keyboard.target && keyboard.docked && keyboard.mode !== 'hidden' && !swipey.labelling);
  const HEIGHT = { full: 'min(330px, 42vh)', compact: 'min(240px, 40vh)' };
  // The desk moves up above the keyboard, so the command line and the
  // object being worked on stay in sight.
  $effect(() => {
    const root = document.documentElement.style;
    if (show) root.setProperty('--kb-h', HEIGHT[size]); else root.removeProperty('--kb-h');
    return () => root.removeProperty('--kb-h');
  });
</script>

<svelte:window bind:innerWidth={vw} />

{#if show}
  <div class="dock {size}" style="height: {HEIGHT[size]}"><ScreenKeyboard {size} /></div>
{/if}

<style>
  .dock { position: fixed; z-index: 40; bottom: 0; border-top: 1px solid #3a3a3a; box-shadow: 0 -8px 30px rgba(0, 0, 0, .6); }
  .dock.full { left: 0; right: 0; }
  .dock.compact { left: 50%; transform: translateX(-50%); width: min(640px, 100vw); border: 1px solid #3a3a3a; }
</style>
