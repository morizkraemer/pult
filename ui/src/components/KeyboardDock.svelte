<script lang="ts">
  // The screen keyboard along the bottom of the screen, for the command line
  // (ABC) and any text field on a touchscreen (canvas board B4). It floats
  // over the desk like a pop-up and never moves the UI (Moriz, 16 Dec).
  // When the field being typed into is under the keyboard (the command line
  // usually is), a line on top of the keys echoes its text and cursor.
  // The Label pop-up docks its own.
  import { keyboard } from '../lib/keyboard.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';
  import { swipey } from '../lib/swipey.svelte';

  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);
  const size = $derived(keyboard.shown === 'full' && vw >= 600 ? 'full' : 'compact');
  const show = $derived(!!keyboard.target && keyboard.docked && keyboard.mode !== 'hidden' && !swipey.labelling);
  const HEIGHT = { full: 'min(330px, 42vh)', compact: 'min(240px, 40vh)' };

  let dock = $state<HTMLDivElement | null>(null);
  let covered = $state(false);
  let text = $state({ before: '', sel: '', after: '' });

  function read() {
    const t = keyboard.target;
    if (!t || !dock) { covered = false; return; }
    const kb = dock.getBoundingClientRect(), r = t.getBoundingClientRect();
    covered = r.bottom > kb.top && r.top < kb.bottom && r.right > kb.left && r.left < kb.right;
    const v = t.value, a = t.selectionStart ?? v.length, b = t.selectionEnd ?? a;
    text = { before: v.slice(0, a), sel: v.slice(a, b), after: v.slice(b) };
  }

  $effect(() => {
    if (!show || !dock) return;
    const t = keyboard.target;
    read();
    const on = () => read();
    t?.addEventListener('input', on);
    document.addEventListener('selectionchange', on);
    addEventListener('resize', on);
    return () => {
      t?.removeEventListener('input', on);
      document.removeEventListener('selectionchange', on);
      removeEventListener('resize', on);
    };
  });
</script>

<svelte:window bind:innerWidth={vw} />

{#if show}
  <div bind:this={dock} class="dock {size}" style="height: {HEIGHT[size]}">
    {#if covered}
      <div class="echo" aria-hidden="true">{text.before}<span class="sel" class:caret={!text.sel}>{text.sel}</span>{text.after}</div>
    {/if}
    <ScreenKeyboard {size} />
  </div>
{/if}

<style>
  .dock { position: fixed; z-index: 40; bottom: 0; border-top: 1px solid #3a3a3a; box-shadow: 0 -8px 30px rgba(0, 0, 0, .6); }
  .dock.full { left: 0; right: 0; }
  .dock.compact { left: 50%; transform: translateX(-50%); width: min(640px, 100vw); border: 1px solid #3a3a3a; }
  .echo { position: absolute; left: -1px; right: -1px; bottom: 100%; height: 32px; box-sizing: border-box; padding: 0 10px;
    display: flex; align-items: center; white-space: pre; overflow: hidden; background: #0e0e0e; border: 1px solid #3a3a3a;
    border-bottom: 0; color: #ececec; font-family: ui-monospace, monospace; font-size: 15px; pointer-events: none; }
  .sel { background: var(--sel-bg); color: var(--sel); }
  .sel.caret { display: inline-block; width: 0; height: 1.2em; border-left: 2px solid var(--sel); margin-right: -2px; background: none; }
</style>
