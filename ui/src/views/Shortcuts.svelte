<script lang="ts">
  // Menu > Keyboard shortcuts (MA3: Preferences and Timings > Keyboard Shortcuts).
  // Left: the list, tap a row to edit it. Right: the editor: press the key,
  // then pick what it does: a command key (same list as Input mapping's Key
  // target) or a command, run at once or put on the line. The list is kept
  // in the show; Load defaults brings back S C D L.
  import Window from '../components/Window.svelte';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  import { POPUP_PAGES, POPUP_PAD, LONG } from '../lib/keysPopup.svelte';
  import { shortcuts, keyText, doesText, put, DEFAULTS, type Shortcut } from '../lib/shortcuts.svelte';

  // Sorted like the Keys pop-up (board K3) so a key is found where it sits there.
  const SECTIONS: { name: string; keys: string[] }[] = [
    ...POPUP_PAGES.keys, ...POPUP_PAGES.options,
    { name: 'Number pad', keys: POPUP_PAD },
    { name: 'Controller keys', keys: CONTROLLER_KEYS.map((k) => k.l).filter((l) => l !== 'Shortcuts') },
  ];
  // Anything a command key has that the pop-up leaves out still gets a place.
  const placed = new Set(SECTIONS.flatMap((x) => x.keys));
  const rest = COMMAND_KEYS.map((k) => k.l).filter((l) => !placed.has(l));
  if (rest.length) SECTIONS.push({ name: 'Other', keys: rest });

  const list = $derived([...shortcuts.list].sort((a, b) => a.key.localeCompare(b.key)));
  /** The row being edited (its key), or null for a new shortcut. */
  let editing = $state<string | null>(null);
  let key = $state<string | null>(null);
  let kind = $state<'key' | 'cmd'>('key');
  let target = $state<string | null>(null);
  let cmd = $state('');
  let run = $state(true);
  let msg = $state('');
  let armed = $state<'defaults' | 'delete' | null>(null);

  function edit(s: Shortcut | null) {
    editing = s?.key ?? null; key = s?.key ?? null; msg = ''; armed = null;
    if (s && 'cmd' in s.does) { kind = 'cmd'; cmd = s.does.cmd; run = s.does.run; target = null; }
    else { kind = 'key'; target = s ? (s.does as { key: string }).key : null; cmd = ''; run = true; }
    if (!s) learn();
  }
  function learn() {
    msg = '';
    shortcuts.learning = (n) => { key = n; };
  }
  const other = $derived(key ? shortcuts.list.find((s) => s.key === key && s.key !== editing) : undefined);
  const ready = $derived(!!key && (kind === 'key' ? !!target : !!cmd.trim()));
  const changed = $derived.by(() => {
    const s = shortcuts.list.find((x) => x.key === editing);
    if (!s || key !== editing) return true;
    return kind === 'key' ? !('key' in s.does) || s.does.key !== target : !('cmd' in s.does) || s.does.cmd !== cmd.trim() || s.does.run !== run;
  });
  async function save() {
    if (!key || !ready) return;
    const s: Shortcut = { key, does: kind === 'key' ? { key: target! } : { cmd: cmd.trim(), run } };
    try { await shortcuts.save(put(shortcuts.list, s, editing ?? undefined)); editing = key; msg = `Saved: ${keyText(key)} = ${doesText(s.does)}`; }
    catch (e) { msg = (e as Error).message; }
  }
  // Two taps for anything that throws work away (as in Input mapping).
  function arm(a: 'defaults' | 'delete', go: () => void) {
    if (armed !== a) { armed = a; setTimeout(() => { if (armed === a) armed = null; }, 3000); return; }
    armed = null; go();
  }
  async function remove() {
    if (editing == null) return;
    await shortcuts.save(shortcuts.list.filter((s) => s.key !== editing));
    msg = `Deleted ${keyText(editing)}`; editing = null; key = null; target = null; cmd = '';
  }
  async function defaults() {
    await shortcuts.save(null);
    msg = 'Defaults loaded: S Store, C Clear, D Delete, L Label'; editing = null; key = null; target = null; cmd = '';
  }
  $effect(() => () => { shortcuts.learning = null; });
</script>

<div class="page">
  <Window title="Keyboard shortcuts" info="{list.length} key{list.length === 1 ? '' : 's'} · saved with the show" style="flex:1">
    {#snippet right()}
      <button type="button" class="tile c hb" class:sel={shortcuts.on} onclick={() => shortcuts.toggle()} title="Same as ShCuts on the command line and F10">ShCuts {shortcuts.on ? 'on' : 'off'}</button>
    {/snippet}
    <table>
      <thead><tr><th style="width:110px">Key</th><th>Does</th><th class="kd" style="width:140px">Kind</th></tr></thead>
      <tbody>
        {#each list as s (s.key)}
          <tr class:cur={editing === s.key} onclick={() => edit(s)}>
            <td><span class="kc">{keyText(s.key)}</span></td>
            <td class:m={'cmd' in s.does}>{doesText(s.does)}</td>
            <td class="dim kd">{'key' in s.does ? 'Command key' : s.does.run ? 'Command, runs' : 'Command, on line'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <div class="lf">
      <button type="button" class="tile c t" class:sel={editing == null && !key} onclick={() => edit(null)}>New shortcut</button>
      <button type="button" class="tile c t" class:warn={armed === 'defaults'} onclick={() => arm('defaults', defaults)}>{armed === 'defaults' ? 'Tap again to load defaults' : 'Load defaults'}</button>
    </div>
    <p class="hint dim">Unbound letters do nothing while shortcuts are on; numbers, Enter and Backspace type unless you bind them. Shift+letter types the letter. F10 and Esc can't be bound.</p>
  </Window>

  <Window title={editing ? `Edit ${keyText(editing)}` : 'New shortcut'} info="press a key, pick what it does" style="width:400px;flex:none">
    <div class="ed">
      <div class="step">
        <div class="sl">1 · Key</div>
        <button type="button" class="hwbox" class:wait={!!shortcuts.learning} onclick={learn}>
          {#if shortcuts.learning}<span class="big">Press a key…</span><div class="small dim">Esc cancels</div>
          {:else if key}<span class="big kc">{keyText(key)}</span><div class="small dim">tap to press another key</div>
          {:else}<span class="big">Tap, then press a key</span>{/if}
        </button>
        {#if other}<div class="small err">{keyText(other.key)} is {doesText(other.does)} now. Save replaces it.</div>{/if}
      </div>
      <div class="step">
        <div class="sl">2 · Does</div>
        <div class="g2">
          <button type="button" class="tile c t" class:sel={kind === 'key'} onclick={() => (kind = 'key')}>Command key</button>
          <button type="button" class="tile c t" class:sel={kind === 'cmd'} onclick={() => (kind = 'cmd')}>Command</button>
        </div>
        {#if kind === 'key'}
          {#each SECTIONS as sec}
            <div class="sec dim">{sec.name}</div>
            <div class={sec.name === 'Controller keys' ? 'g3' : 'g5'}>
              {#each sec.keys as k}<button type="button" class="tile c k" class:sel={target === k} onclick={() => (target = k)} title={LONG[k] ?? k}>{LONG[k] ?? k}</button>{/each}
            </div>
          {/each}
        {:else}
          <input class="m" bind:value={cmd} placeholder="Group 1 At 100, Go+ Executor 1.1, Fixture …" autocomplete="off" spellcheck="false" aria-label="Command" />
          <div class="g2">
            <button type="button" class="tile c t" class:sel={run} onclick={() => (run = true)}>Run at once<span class="n">like Please</span></button>
            <button type="button" class="tile c t" class:sel={!run} onclick={() => (run = false)}>Put on line<span class="n">you finish it</span></button>
          </div>
        {/if}
      </div>
      <div class="foot">
        {#if msg}<div class="small dim">{msg}</div>{/if}
        <div class="g2">
          <button type="button" class="tile c t" class:warn={armed === 'delete'} disabled={editing == null} onclick={() => arm('delete', remove)}>{armed === 'delete' ? 'Tap again' : 'Delete'}</button>
          <button type="button" class="tile c t go" class:sel={ready && changed} disabled={!ready || !changed} onclick={save}>Save</button>
        </div>
      </div>
    </div>
  </Window>
</div>

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  @media (max-width: 900px) { .page { flex-direction: column; overflow: auto; } .page > :global(.win) { width: auto !important; flex: none !important; } }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; font-weight: 400; color: #a8a8a8; font-size: 11px; padding: 6px 10px; border-bottom: 1px solid var(--line); }
  td { padding: 0 10px; height: 36px; border-bottom: 1px solid #1d1d1d; }
  tbody tr { cursor: pointer; }
  tr.cur td { background: var(--sel-bg); color: var(--sel); }
  .kc { display: inline-block; min-width: 28px; padding: 2px 8px; text-align: center; border: 1px solid #3a3a3a; border-radius: 3px; background: #1b1b1b; font-family: var(--mono); font-size: 12px; color: var(--bright); }
  .hint { padding: 10px; font-size: 11px; line-height: 1.5; margin: 0; }
  .hb { height: 30px; padding: 0 12px; font-size: 11px; }
  .ed { display: flex; flex-direction: column; gap: 14px; padding: 10px; min-height: 100%; }
  .step { display: flex; flex-direction: column; gap: 4px; }
  .sl { font-size: 11px; color: #a8a8a8; margin-bottom: 2px; }
  .g2, .g3, .g5 { display: grid; gap: 2px; }
  .g5 { grid-template-columns: repeat(5, minmax(0, 1fr)); }
  .sec { font-size: 10px; margin: 6px 0 1px; }
  .lf { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; padding: 8px 10px 0; max-width: 480px; }
  @media (max-width: 600px) { .kd { display: none; } }
  .g2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .g3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .t { height: 44px; font-size: 12px; }
  .t .n { display: block; font-size: 9px; }
  .k { height: 34px; font-size: 11px; padding: 2px; text-align: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hwbox { border: 1px solid var(--sel-line); background: var(--sel-bg); padding: 10px 12px; border-radius: 2px; text-align: left; color: inherit; min-height: 64px; }
  .hwbox.wait { animation: pulse 1.4s ease-in-out infinite; }
  @keyframes pulse { 50% { border-color: #6b5a24; } }
  .big { font-size: 18px; }
  .hwbox .kc { font-size: 18px; padding: 4px 14px; }
  .small { font-size: 11px; line-height: 1.5; margin-top: 2px; }
  input { height: 40px; background: #101010; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 8px; font-size: 14px; }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 6px; }
  .foot .t { height: 48px; }
  .warn { border-color: #e5484d; color: #e5484d; }
  button:disabled { opacity: .4; cursor: default; }
</style>
