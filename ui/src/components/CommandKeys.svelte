<script lang="ts">
  // On-screen command keys. Only keys the engine can act on are here.
  // Prev / Next / All step through the selection; Clear is MA3's three steps;
  // Blind, Prvw, Highlt and Freeze are the programmer modes.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';

  type Mode = 'blind' | 'preview' | 'highlight' | 'freeze';
  type Key = { l: string; kind?: 'obj' | 'num' | 'go'; mode?: Mode; act: () => void };
  const on = (m?: Mode) => !!m && !!engine.snap?.state[m];
  const w = (word: string) => () => ui.type(word);
  const fire = (cmd: string) => () => engine.fire({ cmd });
  const keys: Key[] = [
    { l: 'Fixture', kind: 'obj', act: w('Fixture') }, { l: 'Group', kind: 'obj', act: w('Group') }, { l: 'Preset', kind: 'obj', act: w('Preset') },
    { l: 'Phaser', kind: 'obj', act: w('Phaser') }, { l: 'Sequ', kind: 'obj', act: w('Sequence') },
    { l: 'Cue', kind: 'obj', act: w('Cue') }, { l: 'Exec', kind: 'obj', act: w('Executor') }, { l: 'Page', kind: 'obj', act: w('Page') },
    { l: 'Store', act: w('Store') }, { l: 'Update', act: w('Update') },
    { l: 'Delete', act: w('Delete') }, { l: 'Label', act: w('Label') }, { l: 'Assign', act: w('Assign') }, { l: 'Goto', act: w('Goto') },
    { l: 'Esc', act: () => (ui.line = '') },
    // Programmer modes light up while on; Time with a number typed sets programmer time.
    { l: 'Edit', act: w('Edit') }, { l: 'Copy', act: w('Copy') }, { l: 'Move', act: w('Move') },
    { l: 'Time', act: () => (/^[\d.]+$/.test(ui.line.trim()) ? ui.run(`ProgTime ${ui.line.trim()}`) : ui.type('ProgTime')) },
    { l: 'Blind', mode: 'blind', act: () => ui.run('Blind') },
    { l: 'Prvw', mode: 'preview', act: () => (engine.snap?.state.preview ? ui.run('Preview') : ui.type('Preview')) },
    { l: 'Highlt', mode: 'highlight', act: () => ui.run('Highlight') }, { l: 'Freeze', mode: 'freeze', act: () => ui.run('Freeze') },
    { l: '/Remove', act: w('/remove') }, { l: '/CueOnly', act: w('/cueonly') },
    { l: '7', kind: 'num', act: w('7') }, { l: '8', kind: 'num', act: w('8') }, { l: '9', kind: 'num', act: w('9') }, { l: '+', act: w('+') }, { l: 'Thru', act: w('Thru') },
    { l: '4', kind: 'num', act: w('4') }, { l: '5', kind: 'num', act: w('5') }, { l: '6', kind: 'num', act: w('6') }, { l: '-', act: w('-') }, { l: 'At', act: w('At') },
    { l: '1', kind: 'num', act: w('1') }, { l: '2', kind: 'num', act: w('2') }, { l: '3', kind: 'num', act: w('3') }, { l: '.', kind: 'num', act: w('.') }, { l: 'Full', act: () => { ui.type('Full'); ui.run(); } },
    { l: '0', kind: 'num', act: w('0') }, { l: 'Prev', act: fire('select_prev') }, { l: 'Next', act: fire('select_next') }, { l: 'All', act: fire('select_all') },
    { l: 'Oops', act: () => (ui.line.trim() ? ui.backspace() : ui.run('Oops')) },
    { l: 'Go-', act: w('Go-') }, { l: 'Off', act: w('Off') }, { l: 'Pause', act: w('Pause') }, { l: 'Go+', act: w('Go+') },
    // MA3: Clear empties a typed command line first, then the programmer.
    { l: 'Clear', act: () => (ui.line.trim() ? (ui.line = '') : engine.fire({ cmd: 'clear' })) },
    { l: 'Please', kind: 'go', act: () => ui.run() },
  ];
  // Keys act when pressed, like console keys; click only for the keyboard
  // (Enter or Space on a focused key, detail 0).
  function press(e: PointerEvent, k: Key) {
    if (e.button !== 0) return;
    e.preventDefault(); // keep focus where it is (the command line)
    k.act();
  }
</script>

<div class="keys">
  {#each keys as k}
    <button type="button" class="k {k.kind ?? ''}" class:lit={on(k.mode)} class:wide={k.l === 'Please'}
      onpointerdown={(e) => press(e, k)} onclick={(e) => { if (e.detail === 0) k.act(); }}>{k.l}</button>
  {/each}
</div>

<style>
  .keys { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .k { height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0; touch-action: none; }
  .k:active { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .lit { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .go { border-color: var(--sel); color: var(--sel); }
  .wide { grid-column: span 5; }
</style>
