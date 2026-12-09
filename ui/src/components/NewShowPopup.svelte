<script lang="ts">
  // MA3 Backup > New Show: name the new show and pick what it keeps from the
  // current one. MA3 has four "Clear" checkboxes (Show Data, Local Settings,
  // Output Stations, DMX Protocols); Pult shows the same segments as
  // Keep / Clear tiles and splits Patch and Views out of Show Data.
  // Engine: new_show {name, keep[]} writes v0001 of the new show at once.
  import { onDestroy, tick } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import { device } from '../lib/device.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';

  let { onclose, ondone }: { onclose: () => void; ondone: (text: string) => void } = $props();

  type Part = 'show_data' | 'patch' | 'views' | 'local_settings' | 'controllers' | 'dmx_protocols';
  const KEY = 'pult.newShow.keep';
  // MA3 default: Clear Show Data ticked, everything else carried over.
  const DEFAULT: Part[] = ['views', 'local_settings', 'controllers', 'dmx_protocols'];
  function initialKeep(): Part[] {
    try { const v = JSON.parse(localStorage.getItem(KEY) ?? 'null'); if (Array.isArray(v)) return v; } catch { /* default */ }
    return DEFAULT;
  }

  const show = $derived(engine.show);
  const dirty = $derived(!!engine.snap?.show.dirty);
  const two = (n: number) => String(n).padStart(2, '0');
  const now = new Date();
  // MA3 suggests "New Show-date-time"; same idea, readable.
  let name = $state(`New Show ${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())} ${two(now.getHours())}.${two(now.getMinutes())}`);
  let keep = $state<Part[]>(initialKeep());
  let error = $state<string | null>(null);
  let busy = $state(false);
  let input = $state<HTMLInputElement>();
  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);

  const has = (p: Part) => keep.includes(p) || (p === 'patch' && keep.includes('show_data'));
  function toggle(p: Part) {
    if (p === 'patch' && keep.includes('show_data')) return;
    keep = keep.includes(p) ? keep.filter((k) => k !== p) : [...keep, p];
    try { localStorage.setItem(KEY, JSON.stringify(keep)); } catch { /* private mode */ }
  }
  const all = () => { keep = []; try { localStorage.setItem(KEY, '[]'); } catch { /* */ } };

  const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`;
  const ui = $derived(show?.ui ?? {});
  const screens = $derived(Object.keys(ui).filter((k) => k.startsWith('screen.')).length);
  const views = $derived(Array.isArray(ui.views) ? (ui.views as unknown[]).length : 0);
  const rights = $derived(Object.keys((ui.rights as Record<string, unknown>) ?? {}).length);
  const bindings = $derived(show?.input?.bindings.length ?? 0);
  const art = $derived(show?.output.artnet.length ?? 0);
  const sacn = $derived(show?.output.sacn?.length ?? 0);

  type Row = { part: Part; label: string; ma3: string; what: string };
  const rows = $derived<Row[]>([
    { part: 'show_data', label: 'Show data', ma3: 'Show Data',
      what: show ? `${plural(show.groups.length, 'group')}, ${plural(show.presets.length, 'preset')}, ${plural(show.sequences.length, 'sequence')}, ${plural(show.executors.length, 'executor')}, macros, layouts` : '' },
    { part: 'patch', label: 'Patch', ma3: 'part of Show Data',
      what: show ? `${plural(show.fixtures.length, 'fixture')}, ${plural(show.fixture_types.length, 'fixture type')}` : '' },
    { part: 'views', label: 'Views', ma3: 'part of Show Data',
      what: Array.isArray(ui.views) ? `${plural(views, 'view')} in the pool, ${plural(screens, 'screen')} set up` : `standard views, ${plural(screens, 'screen')} set up` },
    { part: 'local_settings', label: 'Screen rights', ma3: 'Local Settings',
      what: rights ? `rights set for ${plural(rights, 'screen')}` : 'all screens full rights' },
    { part: 'controllers', label: 'Controllers', ma3: 'Output Stations (MIDI)',
      what: `${plural(bindings, 'mapping')}${show?.input?.artnet_in || show?.input?.sacn_in ? ', DMX in' : ''}` },
    { part: 'dmx_protocols', label: 'DMX protocols', ma3: 'DMX Protocols',
      what: `${plural(art, 'Art-Net route')}, ${plural(sacn, 'sACN route')}${show?.output.interface ? `, interface ${show.output.interface}` : ''}` },
  ]);
  const kept = $derived(rows.filter((r) => has(r.part)).map((r) => r.label.startsWith('DMX') ? r.label : r.label.toLowerCase()));
  const summary = $derived(kept.length === 0 ? 'Starts empty: nothing is kept.'
    : has('show_data') ? `A copy of ${show?.name} with ${kept.filter((k) => k !== 'show data' && k !== 'patch').join(', ') || 'no settings'}.`
    : `Keeps ${kept.join(', ')}. Everything programmed starts empty.`);

  async function create(saveFirst: boolean) {
    if (busy) return;
    const n = name.trim();
    if (!n) { error = 'The new show needs a name.'; return; }
    busy = true; error = null;
    try {
      if (saveFirst) await engine.send({ cmd: 'save_show' });
      const old = show?.name;
      await engine.send({ cmd: 'new_show', name: n, keep: keep.includes('show_data') ? [...new Set([...keep, 'patch'])] : keep });
      ondone(`Created ${n} v0001${old ? ` (from ${old})` : ''}`);
    } catch (e) { error = (e as Error).message; }
    busy = false;
  }

  // Screen keyboard, as in the Label pop-up.
  const mode = $derived(keyboard.mode);
  const phone = $derived(vw < 600);
  const inPop = $derived(mode === 'compact' && !phone);
  const dock = $derived(mode === 'full' || (mode === 'compact' && phone));
  $effect(() => {
    const el = input;
    if (!el) return;
    keyboard.attach(el, { dock, onEnter: () => {}, onClose: () => {} });
  });
  tick().then(() => { input?.focus(); input?.select(); });
  onDestroy(() => keyboard.detach(input));
  function kb() { keyboard.mode = mode === 'hidden' ? keyboard.shown : 'hidden'; input?.focus(); }
</script>

<svelte:window bind:innerWidth={vw} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={onclose}></div>
<div class="pop" class:top={dock} role="dialog" aria-label="New Show">
  <div class="pt"><b>New Show</b><span class="dim">from {show?.name}</span>
    <button type="button" class="x" aria-label="Cancel" onclick={onclose}>✕</button></div>
  <div class="name">
    <input bind:this={input} type="text" bind:value={name} aria-label="Name of the new show" data-osk="off" autocomplete="off" spellcheck="false"
      inputmode={device.touch && mode !== 'hidden' ? 'none' : 'text'}
      onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); onclose(); } }} />
    <button type="button" class="btn kbt" class:on={mode !== 'hidden'} onpointerdown={(e) => e.preventDefault()} onclick={kb}
      aria-label={mode === 'hidden' ? 'Show the screen keyboard' : 'Hide the screen keyboard'} aria-pressed={mode !== 'hidden'}>
      <svg width="22" height="14" viewBox="0 0 22 14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <rect x="0.7" y="0.7" width="20.6" height="12.6" rx="2"></rect>
        <path d="M4 4.5h1.5M8 4.5h1.5M12.5 4.5h1.5M16.5 4.5h1.5M4 7.2h1.5M8 7.2h1.5M12.5 7.2h1.5M16.5 7.2h1.5M6.5 10h9"></path>
      </svg></button>
  </div>
  {#if inPop}<div class="kbin"><ScreenKeyboard size="compact" /></div>{/if}
  <div class="head"><span>Keep from {show?.name}</span><button type="button" class="btn sm" onclick={all}>Clear all</button></div>
  <div class="rows">
    {#each rows as r (r.part)}
      {@const on = has(r.part)}
      {@const locked = r.part === 'patch' && keep.includes('show_data')}
      <button type="button" class="row" class:on class:locked aria-pressed={on} onclick={() => toggle(r.part)}>
        <span class="txt"><span class="l">{r.label}<span class="ma3">MA3 {r.ma3}</span></span><span class="w">{locked ? 'kept with show data' : r.what}</span></span>
        <span class="st">{on ? 'Keep' : 'Clear'}</span>
      </button>
    {/each}
  </div>
  <div class="sum">{summary}</div>
  {#if error}<div class="err">{error}</div>{/if}
  <div class="foot">
    {#if dirty}
      <span class="warn">{show?.name} has unsaved changes.</span>
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button type="button" class="btn" disabled={busy} onclick={() => create(false)}>Don't save</button>
      <button type="button" class="btn ok" disabled={busy} onclick={() => create(true)}>Save, then New Show</button>
    {:else}
      <span class="warn dim">The current show stays saved as it is.</span>
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button type="button" class="btn ok" disabled={busy} onclick={() => create(false)}>New Show</button>
    {/if}
  </div>
</div>
{#if dock}
  <div class="dock" class:full={mode === 'full'}><ScreenKeyboard size={mode === 'full' ? 'full' : 'compact'} /></div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .45); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 8%; transform: translateX(-50%); width: min(640px, 96vw); max-height: 88vh; overflow: auto;
    background: #171717; border: 1px solid #5a5a5a; box-shadow: 0 10px 40px rgba(0, 0, 0, .8); display: flex; flex-direction: column; font-size: 12px; box-sizing: border-box; }
  .pop.top { top: 8px; max-height: calc(58vh - 16px); }
  .pt { height: 32px; flex: none; display: flex; align-items: center; gap: 8px; padding-left: 10px; background: #232323; border-bottom: 1px solid #3a3a3a;
    color: #d6d6d6; white-space: nowrap; overflow: hidden; }
  .pt .x { margin-left: auto; width: 40px; height: 31px; border: 0; border-left: 1px solid #3a3a3a; background: #2a2a2a; color: #d6d6d6; font: inherit; }
  .dim { color: #8f8f8f; }
  .name { display: grid; grid-template-columns: minmax(0, 1fr) 56px; gap: 6px; padding: 8px; }
  input { height: 40px; box-sizing: border-box; min-width: 0; background: #0b0b0b; border: 1px solid var(--sel); color: #f2f2f2; border-radius: 2px;
    font-family: var(--mono, ui-monospace, monospace); font-size: 16px; padding: 0 10px; user-select: text; outline: none; }
  input::selection { background: #5a4a14; color: #fff; }
  .kbin { height: 220px; border-top: 1px solid #3a3a3a; border-bottom: 1px solid #3a3a3a; flex: none; }
  .head { display: flex; align-items: center; justify-content: space-between; padding: 4px 8px 4px 10px; color: #8f8f8f; font-size: 11px; }
  .rows { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; padding: 0 8px; }
  .row { min-height: 52px; display: flex; align-items: center; gap: 8px; padding: 5px 8px; background: #191919; border: 1px solid #2e2e2e; border-radius: 2px;
    color: #9a9a9a; font: inherit; text-align: left; min-width: 0; }
  .row.on { background: #16201a; border-color: #3f5f42; color: #d6d6d6; }
  .row.locked { opacity: .7; }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .l { font-size: 13px; display: flex; align-items: baseline; gap: 8px; white-space: nowrap; }
  .ma3 { font-size: 9px; color: #6f6f6f; overflow: hidden; text-overflow: ellipsis; }
  .w { font-size: 11px; color: #8f8f8f; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .st { flex: none; width: 52px; height: 28px; display: flex; align-items: center; justify-content: center; border: 1px solid #333; border-radius: 2px; font-size: 11px; }
  .row.on .st { border-color: #3f5f42; color: #7fb383; }
  .sum { padding: 8px 10px 0; color: #cfcfcf; }
  .err { padding: 6px 10px 0; color: #e58b7f; }
  .foot { display: flex; align-items: center; gap: 6px; padding: 10px 8px 8px; }
  .warn { flex: 1; color: #e3c04d; min-width: 0; }
  .btn { height: 44px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 14px; font: inherit; font-size: 12px; }
  .btn.sm { height: 28px; padding: 0 10px; font-size: 11px; }
  .btn.ok { background: #3a3212; border-color: var(--sel); color: #f0d77a; font-weight: 600; }
  .btn.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .btn:disabled { opacity: .5; }
  .kbt { display: flex; align-items: center; justify-content: center; padding: 0; }
  .dock { position: fixed; z-index: 32; left: 0; right: 0; bottom: 0; height: min(250px, 42vh); border-top: 1px solid #3a3a3a; }
  .dock.full { height: min(330px, 42vh); }
  @media (max-width: 600px) {
    .rows { grid-template-columns: 1fr; }
    .foot { flex-wrap: wrap; }
    .warn { flex-basis: 100%; }
    .foot .btn { flex: 1; }
  }
</style>
