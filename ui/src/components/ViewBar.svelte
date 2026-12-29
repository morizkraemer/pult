<script lang="ts">
  // The screen's view buttons (N.1 … N.10), as on MA3: tap recalls the view
  // on this screen, an empty button clears the screen, a long press (or
  // Store, then tap) stores this screen there. With Assign View n typed, a
  // tap puts that view on the button; Delete + tap empties the button,
  // unless its view is locked (MA3 Lock): then Delete is dropped and the
  // tap just switches to the view. Move (or Copy), tap, tap: the view goes
  // to the other button (swaps with what is there; the view keeps its number).
  import Look from './Look.svelte';
  import { darkText, findLook } from '../lib/appearance';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import { tokenize } from '../lib/commandline';
  import Icon from './Icon.svelte';

  const s = $derived(screens.screen);
  const label = (id: number | null) => (id == null ? '' : screens.views.find((v) => v.id === id)?.name || `View ${id}`);
  let held: { i: number; timer: ReturnType<typeof setTimeout> } | null = null;
  let longPressed = false;

  function down(i: number) {
    longPressed = false;
    held = { i, timer: setTimeout(() => { longPressed = true; store(i); }, 600) };
  }
  function up() { if (held) clearTimeout(held.timer); held = null; }

  function store(i: number) {
    const id = s.buttons[i] ?? screens.firstFree();
    screens.popup = { kind: 'store', id, button: i };
  }

  function tap(i: number) {
    if (longPressed) { longPressed = false; return; }
    const id = s.buttons[i];
    const toks = tokenize(ui.line).map((t) => t.toLowerCase());
    const verb = toks[0] ?? '';
    try {
      if (verb.startsWith('sto')) { ui.line = ''; store(i); return; }
      if (verb.startsWith('del')) {
        ui.line = '';
        if (!screens.isLocked(id)) { screens.assignButton(null, i); return; }
        screens.recall(id!);
        ui.echo = { text: `View ${id} is locked: Delete dropped, switched to it`, error: false };
        return;
      }
      // MA3 Move / Copy: tap the button whose view goes, then the button it goes to.
      if (['move', 'mov', 'mo', 'copy', 'cop', 'co'].includes(verb)) {
        const here = `${screens.number}.${i + 1}`;
        if (toks.length === 1) {
          if (id == null) { ui.echo = { text: `ViewButton ${here} is empty: tap a button with a view`, error: true }; return; }
          ui.type(`ViewButton ${here}`);
          ui.echo = { text: `${ui.line}: now tap where it goes`, error: false };
          return;
        }
        if (toks[1]?.startsWith('viewb') || toks[1] === 'vb') {
          if (!toks.some((t) => t === 'at' || t === '@')) ui.type('At');
          ui.type(here); ui.run(); return;
        }
      }
      if (verb.startsWith('ass')) { ui.type(`At ViewButton ${screens.number}.${i + 1}`); ui.run(); return; }
      if (verb.startsWith('lab') && id != null) { ui.line = ''; ui.askLabel?.(`View ${id}`, screens.views.find((v) => v.id === id)?.name ?? ''); return; }
      if (id == null) { screens.clearScreen(); return; }
      screens.recall(id);
      ui.echo = { text: `View ${id} ${label(id)}`, error: false };
    } catch (e) {
      ui.echo = { text: (e as Error).message, error: true };
    }
  }
</script>

<nav aria-label="View bar">
  <div class="btns">
  {#each s.buttons as id, i}
    {@const on = id != null && s.view === id}
    {@const look = id == null ? undefined : findLook(engine.show, screens.views.find((v) => v.id === id)?.appearance)}
    <button type="button" class="vb" class:on class:emp={id == null}
      onpointerdown={() => down(i)} onpointerup={up} onpointerleave={up} onpointercancel={up} onclick={() => tap(i)}
      oncontextmenu={(e) => e.preventDefault()}>
      {#if look}<Look {look} inset={3} below={14} />{/if}
      <span class="n" class:lkt={!!look}>{screens.number}.{i + 1}{#if screens.isLocked(id)}<span class="pad" title="Locked: Delete and Store leave it alone"> <Icon n="lock" /></span>{/if}</span><span class="l" class:lkt={!!look} class:dk={darkText(look)}>{label(id)}{on && s.changed ? ' *' : ''}</span>
    </button>
  {/each}
  </div>
  <!-- Menu sits in the header; here only when the screen has no header. -->
  {#if screens.screen.bars.header === false}<button type="button" class="vb menu" class:on={screens.menu !== null} onclick={() => (screens.menu = screens.menu ? null : 'patch')}>Menu</button>{/if}
</nav>

<style>
  nav { width: 84px; flex: none; display: flex; flex-direction: column; gap: 2px; background: #0d0d0d; border: 1px solid var(--line); padding: 2px; min-height: 0; }
  .btns { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
  .vb { height: 56px; flex: none; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; text-align: left;
    border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; padding: 4px 5px; -webkit-touch-callout: none; }
  .vb .n { font-family: var(--mono); font-size: 9px; color: var(--dim); }
  .vb .pad { font-size: 9px; margin-left: 4px; }
  .vb .l { width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .vb.emp { border-style: dashed; color: #6f6f6f; }
  .vb.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  /* MA3: a view button shows its view's appearance; on = the yellow outline. */
  .vb { position: relative; overflow: hidden; }
  .vb > span { position: relative; }
  .lkt { color: #fff; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .lkt.dk { color: #111; text-shadow: 0 0 2px rgba(255, 255, 255, .6); }
  .vb.on:has(.lkt) { box-shadow: inset 0 0 0 2px var(--sel); }
  .vb.on .lkt { color: var(--sel); }
  .vb.menu { height: 44px; align-items: center; justify-content: center; }
</style>
