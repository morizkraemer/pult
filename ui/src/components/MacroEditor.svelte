<script lang="ts">
  import { movable } from '../lib/movable';
  // Edit Macro n: name and command lines, one per row, run top to bottom.
  import { waitSeconds, type MacroLine } from '../lib/macros';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import Complete from './Complete.svelte';
  import Icon from './Icon.svelte';

  let { id }: { id: number } = $props();
  const stored = $derived(ui.macros.find((m) => m.id === id));
  let lines = $state<MacroLine[]>([]);
  let loaded = $state(-1);
  let fields = $state<HTMLInputElement[]>([]);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let confirmDelete = $state(false);
  $effect(() => {
    if (stored && loaded !== id) { lines = stored.lines.map((l) => ({ ...l })); loaded = id; }
  });

  const dirty = $derived(!!stored && JSON.stringify(lines) !== JSON.stringify(stored.lines));
  const close = () => (screens.popup = null);
  const current = () => ({ ...$state.snapshot(stored), id, name: stored?.name || `Macro ${id}`, lines: lines.map((l) => ({ ...l, cmd: l.cmd.trim() })).filter((l) => l.cmd) });
  async function save(andClose = false) {
    try {
      await ui.putMacro(current());
      msg = { text: 'Saved', error: false };
      if (andClose) close();
    } catch (e) { msg = { text: (e as Error).message, error: true }; }
  }
  async function run() {
    if (dirty) await save();
    // Runs what the editor shows, even before the show echoes the save.
    try { await ui.runMacro(id, 0, current()); msg = { text: `Macro ${id} ran`, error: false }; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
  }
  async function del() {
    if (!confirmDelete) { confirmDelete = true; return; }
    try { await ui.saveMacros(ui.macros.filter((m) => m.id !== id)); close(); }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
  }
  const lastCommand = $derived(ui.history.find((h) => !/^\s*(store|edit)\s+mac/i.test(h)) ?? '');
  const moveLine = (i: number, d: number) => {
    const j = i + d;
    if (j < 0 || j >= lines.length) return;
    const l = [...lines];
    [l[i], l[j]] = [l[j], l[i]];
    lines = l;
  };
</script>

<div use:movable class="pop" role="dialog" aria-label="Edit macro {id}">
  <div class="ph">Edit Macro {id}<span class="dim">one command line per row, run top to bottom</span><span style="flex:1"></span>
    <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
  <div class="acts">
    <b>Lines</b>
    <button type="button" class="btn" onclick={() => (lines = [...lines, { cmd: '', execute: true }])}><span class="iw"><Icon n="plus" /> Add line</span></button>
    <button type="button" class="btn" disabled={!lastCommand} onclick={() => (lines = [...lines, { cmd: lastCommand, execute: true }])} title={lastCommand}>Add last command</button>
    <button type="button" class="btn" onclick={() => (lines = [...lines, { cmd: 'Wait 1', execute: true }])}>Add wait</button>
    <span style="flex:1"></span>
    <button type="button" class="btn red" class:on={confirmDelete} onclick={del}>{#if confirmDelete}Tap again to delete{:else}<span class="iw"><Icon n="trash" /> Delete</span>{/if}</button>
    <button type="button" class="btn" onclick={run}><span class="iw"><Icon n="running" /> Run</span></button>
    <button type="button" class="btn on" onclick={() => save(true)}>{dirty ? 'Save' : 'Done'}</button>
  </div>
  <div class="lines">
    {#each lines as l, i}
      <div class="ln">
        <span class="m dim n">{i + 1}</span>
        <Complete el={fields[i]} bind:value={l.cmd} macro>
          <input class="m" type="text" autocomplete="off" spellcheck="false" bind:this={fields[i]} bind:value={l.cmd} placeholder="Group 4 At Preset 4.11" aria-label="Line {i + 1}" />
        </Complete>
        {#if waitSeconds(l.cmd) === null}
          <button type="button" class="btn sm ex" class:on={l.execute} aria-pressed={l.execute} aria-label="Execute line {i + 1}"
            title={l.execute ? 'Runs right away' : 'Only typed on the command line: finish it or press Please'} onclick={() => (l.execute = !l.execute)}>Execute</button>
        {:else}<span class="ex"></span>{/if}
        <button type="button" class="btn sm" onclick={() => moveLine(i, -1)} aria-label="Move line {i + 1} up"><Icon n="arrowUp" /></button>
        <button type="button" class="btn sm" onclick={() => moveLine(i, 1)} aria-label="Move line {i + 1} down"><Icon n="arrowDown" /></button>
        <button type="button" class="btn sm" onclick={() => (lines = lines.filter((_, k) => k !== i))} aria-label="Delete line {i + 1}"><Icon n="close" /></button>
      </div>
    {:else}
      <div class="dim empty">No lines yet.</div>
    {/each}
  </div>
  {#if msg}<div class="foot {msg.error ? 'err' : 'pb'}">{msg.text}</div>{/if}
  <div class="foot dim">Any command line works. "Wait 2" pauses two seconds. A line that fails stops the macro. Execute off: the line is only typed, to finish with a tap or Please.</div>
</div>

<style>
  .pop { position: fixed; z-index: 21; left: 50%; top: 10%; transform: translateX(-50%); width: min(640px, 94vw); max-height: 82vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { position: sticky; top: 0; z-index: 2; height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .lines { padding: 6px 12px; display: flex; flex-direction: column; gap: 4px; }
  .ln { display: flex; gap: 4px; align-items: center; }
  .n { width: 22px; text-align: right; }
  input { height: 36px; flex: 1; min-width: 0; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; font-size: 13px; user-select: text; }
  .btn { height: 40px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .btn.sm { height: 36px; padding: 0; }
  .ex { width: 72px; flex: none; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  /* The lines' header, keys at full touch height. */
  .acts { flex: none; display: flex; gap: 2px; background: #1e1e1e; border-top: 3px solid #7a3560; overflow-x: auto; }
  .acts b { align-self: center; padding: 0 10px 0 14px; font-size: 15px; color: #fff; }
  .acts .btn { flex: none; height: 48px; border: 0; border-radius: 0; background: #2a2a2a; font-size: 13px; font-weight: 600; white-space: nowrap; } .acts .btn.on { background: var(--sel-bg); }
  .foot { padding: 6px 12px; font-size: 11px; }
  .empty { padding: 6px 0; }
</style>
