<script lang="ts">
  // Save in the title bar of a settings pop-up (MA3 window preferences): type a
  // name, or tap a saved one to save over it or delete it. Load is a Dropdown.
  import type { WindowSettings } from '../lib/layout';
  import { findSaved, type Saved } from '../lib/saved';

  let { list, current, start = '', verb = 'Save', onsave, ondelete, onclose }: {
    list: Saved[]; current: WindowSettings;
    /** Name filled in at the start: the saved one these settings came from. */
    start?: string;
    /** What the key says: Save, or Store where it makes an object of its own. */
    verb?: string;
    onsave: (name: string, settings: WindowSettings) => void; ondelete: (name: string) => void; onclose: () => void;
  } = $props();
  // svelte-ignore state_referenced_locally
  let name = $state(start);
  const over = $derived(findSaved(list, name));
  function save() {
    if (!name.trim()) return;
    onsave(name.trim(), current);
    onclose();
  }
</script>

<form class="sv" aria-label="{verb} settings" onsubmit={(e) => { e.preventDefault(); save(); }}>
  {#if list.length}
    <div class="ls">{#each list as s (s.name)}<button type="button" class="btn" class:on={over === s} aria-pressed={over === s} onclick={() => (name = over === s ? '' : s.name)}>{s.name}</button>{/each}</div>
  {/if}
  <div class="ln">
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={name} placeholder="Name" aria-label="Name" autocomplete="off" spellcheck="false" autofocus={!list.length} />
    {#if over}<button type="button" class="btn red" onclick={() => { ondelete(name); name = ''; }}>Delete</button>{/if}
    <button type="submit" class="btn on" disabled={!name.trim()}>{over ? 'Overwrite' : verb}</button>
  </div>
</form>

<style>
  .sv { padding: 8px 12px; background: #1c1c1c; border-bottom: 1px solid #333; display: flex; flex-direction: column; gap: 6px; }
  .ls { display: flex; flex-wrap: wrap; gap: 4px; }
  .ln { display: flex; gap: 4px; }
  input { flex: 1; min-width: 0; height: 40px; box-sizing: border-box; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; font-size: 13px; user-select: text; }
  .btn { height: 40px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  .btn:disabled { opacity: .35; cursor: default; }
</style>
