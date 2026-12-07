<script lang="ts">
  // On-screen command keys. Only keys the engine can act on are here; more
  // arrive as the engine grows (Highlight, Blind, Preview …).
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';

  type Key = { l: string; kind?: 'obj' | 'num' | 'go'; act: () => void };
  const w = (word: string) => () => ui.type(word);
  const keys: Key[] = [
    { l: 'Fixture', kind: 'obj', act: w('Fixture') }, { l: 'Group', kind: 'obj', act: w('Group') }, { l: 'Preset', kind: 'obj', act: w('Preset') },
    { l: 'Sequ', kind: 'obj', act: w('Sequence') }, { l: 'Cue', kind: 'obj', act: w('Cue') },
    { l: 'Store', act: w('Store') }, { l: 'Delete', act: w('Delete') }, { l: 'Label', act: w('Label') }, { l: 'Assign', act: w('Assign') }, { l: 'Exec', kind: 'obj', act: w('Executor') },
    { l: '7', kind: 'num', act: w('7') }, { l: '8', kind: 'num', act: w('8') }, { l: '9', kind: 'num', act: w('9') }, { l: '+', act: w('+') }, { l: 'Thru', act: w('Thru') },
    { l: '4', kind: 'num', act: w('4') }, { l: '5', kind: 'num', act: w('5') }, { l: '6', kind: 'num', act: w('6') }, { l: '-', act: w('-') }, { l: 'At', act: w('At') },
    { l: '1', kind: 'num', act: w('1') }, { l: '2', kind: 'num', act: w('2') }, { l: '3', kind: 'num', act: w('3') }, { l: '.', kind: 'num', act: w('.') }, { l: 'Full', act: () => { ui.type('Full'); ui.run(); } },
    { l: '0', kind: 'num', act: w('0') }, { l: 'Goto', act: w('Goto') }, { l: 'Page', kind: 'obj', act: w('Page') },
    { l: 'Esc', act: () => (ui.line = '') }, { l: 'Oops', act: () => (ui.line.trim() ? ui.backspace() : ui.run('Oops')) },
    { l: 'Go-', act: w('Go-') }, { l: 'Off', act: w('Off') }, { l: 'Pause', act: w('Pause') }, { l: 'Go+', act: w('Go+') },
    { l: 'Clear', act: () => engine.fire({ cmd: 'clear' }) },
    { l: 'Please', kind: 'go', act: () => ui.run() },
  ];
</script>

<div class="keys">
  {#each keys as k}
    <button type="button" class="k {k.kind ?? ''}" class:wide={k.l === 'Please'} onclick={k.act}>{k.l}</button>
  {/each}
</div>

<style>
  .keys { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .k { height: 52px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0; }
  .k:active { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .go { border-color: var(--sel); color: var(--sel); }
  .wide { grid-column: span 5; }
</style>
