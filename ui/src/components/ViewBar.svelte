<script lang="ts">
  // The screen's view buttons (N.1 … N.10), as on MA3: tap recalls the view
  // on this screen, an empty button clears the screen, a long press (or
  // Store, then tap) stores this screen there. With Assign View n typed, a
  // tap puts that view on the button; Delete + tap empties the button.
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import { tokenize } from '../lib/commandline';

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
      if (verb.startsWith('del')) { ui.line = ''; screens.assignButton(null, i); return; }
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
    <button type="button" class="vb" class:on class:emp={id == null}
      onpointerdown={() => down(i)} onpointerup={up} onpointerleave={up} onpointercancel={up} onclick={() => tap(i)}
      oncontextmenu={(e) => e.preventDefault()}>
      <span class="n">{screens.number}.{i + 1}</span><span class="l">{label(id)}{on && s.changed ? ' *' : ''}</span>
    </button>
  {/each}
  </div>
  <button type="button" class="vb menu" class:on={screens.menu !== null} onclick={() => (screens.menu = screens.menu ? null : 'patch')}>Menu</button>
</nav>

<style>
  nav { width: 84px; flex: none; display: flex; flex-direction: column; gap: 2px; background: #0d0d0d; border: 1px solid var(--line); padding: 2px; min-height: 0; }
  .btns { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
  .vb { height: 56px; flex: none; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; text-align: left;
    border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; padding: 4px 5px; -webkit-touch-callout: none; }
  .vb .n { font-family: var(--mono); font-size: 9px; color: var(--dim); }
  .vb .l { width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .vb.emp { border-style: dashed; color: #6f6f6f; }
  .vb.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .vb.menu { height: 44px; align-items: center; justify-content: center; }
</style>
