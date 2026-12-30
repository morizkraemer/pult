<script lang="ts">
  // MA3 Menu > Backup: first the keys (Save, Save as, Load, New show), then a step per key.
  // Download / Upload move show files between pultd and this device (MA3: Save/Load to USB).
  // In the list, tap a show to pick it (its latest version); the arrow opens its older versions.
  import Icon from '../components/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { engine } from '../lib/engine.svelte';
  import NewShowPopup from '../components/NewShowPopup.svelte';
  import NameField from '../components/NameField.svelte';
  import { psrSource } from '../lib/psrSource.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { when } from '../lib/when';

  type Version = { version: number; saved?: number | null };
  type ShowInfo = { slug: string; name: string; latest: number; versions: number; saved?: number | null };
  const snap = $derived(engine.snap);
  const show = $derived(engine.show);
  const loaded = $derived(snap?.show.version ?? null);
  const dirty = $derived(!!snap?.show.dirty);
  type Step = 'start' | 'saveas' | 'load' | 'parts';
  const TITLE: Record<Step, string> = { start: '', saveas: 'Save as', load: 'Load a show', parts: 'Import parts of a show' };
  let step = $state<Step>('start');
  let shows = $state<ShowInfo[]>([]);
  /** The show whose versions are open (one at a time, none at first). */
  let open = $state<string | null>(null);
  let versions = $state<Version[]>([]);
  /** The picked show (none at first) and version (null = its latest). */
  let pick = $state<string | null>(null);
  let pickV = $state<number | null>(null);
  let sure = $state(false);
  /** The version Save writes: the loaded show's next one. */
  const next = $derived((shows.find((s) => s.name === show?.name)?.latest ?? 0) + 1);
  /** Save as: the name typed, and whether a saved show has it already. */
  let name = $state('');
  const taken = (n: string) => shows.some((s) => s.slug === slugOf(n));
  let newShow = $state(false);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let fileInput: HTMLInputElement;
  let psrInput: HTMLInputElement;

  const vname = (v: number) => `v${String(v).padStart(4, '0')}`;
  function slugOf(n: string) { return n.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'show'; }

  async function refresh() {
    try { shows = await engine.send({ cmd: 'list_shows' }); } catch { shows = []; }
    await list();
  }
  async function list() {
    const name = open;
    if (name === null) return;
    let v: Version[] = [];
    try { v = (await engine.send({ cmd: 'list_versions', name })).reverse(); } catch { /* never saved */ }
    if (name === open) versions = v;
  }
  $effect(() => { if (engine.connected) refresh(); });

  function go(to: Step) {
    step = to;
    open = pick = pickV = msg = null;
    sure = false;
    if (to !== 'saveas' || !show) return;
    // A free name to start from: BHF 2, BHF 3 …
    const base = show.name.replace(/ \d+$/, '');
    let n = 2;
    while (taken(`${base} ${n}`)) n++;
    name = `${base} ${n}`;
  }
  function unfold(name: string) {
    open = open === name ? null : name;
    versions = [];
    list();
  }
  function choose(name: string, version: number | null) {
    pick = name;
    pickV = version;
    sure = false;
    msg = null;
  }
  // Loading drops unsaved changes, so with some it takes a second tap.
  function load() {
    if (dirty && !sure) { sure = true; return; }
    sure = false;
    const name = pick, version = pickV;
    if (name === null) return;
    act(async () => {
      await engine.send(version === null ? { cmd: 'load_show', name } : { cmd: 'load_show', name, version });
      go('start');
      return `Loaded ${name}${version === null ? '' : ` ${vname(version)}`}`;
    });
  }

  async function act(f: () => Promise<string>) {
    try { const text = await f(); msg = text ? { text, error: false } : null; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
    await refresh();
  }
  const save = () => act(async () => `Saved as ${vname((await engine.send({ cmd: 'save_show' })).version)}`);
  function saveAs() {
    const n = name.trim();
    if (!n || taken(n)) return;
    act(async () => { await engine.send({ cmd: 'save_show', name: n }); go('start'); return `Saved as ${n}`; });
  }
  function saveFile(name: string, text: string) {
    const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  const read = () => engine.send(pickV === null ? { cmd: 'read_show', name: pick } : { cmd: 'read_show', name: pick, version: pickV });
  const download = () => act(async () => {
    const r = await read();
    saveFile(`${slugOf(pick ?? '')}.${vname(r.version)}.json`, r.file);
    return `Downloaded ${pick} ${vname(r.version)}`;
  });
  /** The loaded show as it is now, with its unsaved changes. */
  const downloadNow = () => act(async () => {
    if (!show) return '';
    saveFile(`${slugOf(show.name)}.${dirty || !loaded ? 'now' : vname(loaded)}.json`, JSON.stringify(show, null, 2));
    return `Downloaded${dirty ? ' with unsaved changes' : ''}`;
  });
  // Partial show read (MA3 Show Creator > Partial Show Read) from a saved version or a file on this device.
  const parts = () => act(async () => {
    const r = await read();
    await psrSource.open(r.file, `${pick} ${vname(r.version)}`);
    return '';
  });
  function fromFile(f: (text: string, name: string) => Promise<string>) {
    return (e: Event) => {
      const input = e.currentTarget as HTMLInputElement, file = input.files?.[0];
      input.value = '';
      if (file) act(async () => f(await file.text(), file.name));
    };
  }
  const upload = fromFile(async (file) => {
    const r = await engine.send({ cmd: 'import_show', file });
    pick = r.name;
    pickV = null;
    sure = false;
    return `Uploaded as ${vname(r.version)}`;
  });
  const partsFile = fromFile(async (text, name) => { await psrSource.open(text, name); return ''; });
</script>

<input type="file" accept=".json,application/json" hidden bind:this={fileInput} onchange={upload} />
<input type="file" accept=".json,application/json" hidden bind:this={psrInput} onchange={partsFile} />

{#snippet key(icon: IconName, label: string, run: () => void, dead = false, cls = '')}
  <button type="button" class="k {cls}" disabled={dead} onclick={run}><Icon n={icon} /><span>{label}</span></button>
{/snippet}
{#snippet note()}{#if msg}<span class={msg.error ? 'err' : 'ok'}>{msg.text}</span>{/if}{/snippet}
{#snippet row(name: string, version: number | null, label: string, isLoaded: boolean, at: string)}
  {@const on = pick === name && pickV === version}
  <button type="button" class="r" class:on onclick={() => choose(name, version)}>
    <b>{label}</b>
    <span class="tag">{isLoaded ? 'Loaded' : ''}</span>
    <span class="d">{at}</span>
  </button>
{/snippet}

<div class="page">
  <div class="mid">
    {#if step === 'start'}
      <section class="now">
        <div class="nm">{show?.name}</div>
        <div class="state">{#if !loaded}Never saved{:else}{vname(loaded)}{#if dirty}<b>Unsaved changes</b>{:else}<i>All saved</i>{/if}{/if}<em>{@render note()}</em></div>
        <div class="has">{#each [['Fixtures', show?.fixtures.length], ['Groups', show?.groups.length], ['Presets', show?.presets.length], ['Sequences', show?.sequences.length], ['Executors', show?.executors.length]] as [n, v] (n)}<span><b>{v}</b> {n}</span>{/each}</div>
      </section>
      <div class="big">
        {@render key('save', `Save ${vname(next)}`, save, false, dirty ? 'dirty' : '')}
        {@render key('copy', 'Save as', () => go('saveas'))}
        {@render key('backup', 'Load', () => go('load'))}
        {@render key('plus', 'New show', () => (newShow = true))}
      </div>
      <div class="keys">{@render key('download', 'Download', downloadNow)}{@render key('copy', 'Import parts', () => go('parts'))}</div>
    {:else}
      <header><button type="button" class="k back" onclick={() => go('start')}><Icon n="left" /><span>Back</span></button><h3>{TITLE[step]}</h3>{@render note()}</header>
      {#if step === 'saveas'}
        <section class="as">
          <NameField bind:value={name} label="Name of the show" onenter={saveAs} onescape={() => go('start')} />
          <div class="hint" class:err={taken(name)}>{taken(name) ? 'There is already a show with this name' : loaded ? `${show?.name} stays as it was last saved` : ''}</div>
        </section>
        <div class="keys">{@render key('save', 'Save', saveAs, !name.trim() || taken(name), 'dirty')}</div>
      {:else}
        <div class="list" use:scrollbar>
          {#each shows as s (s.slug)}
            <div class="sh">
              <button type="button" class="ar" aria-expanded={open === s.name} aria-label="Versions of {s.name}" onclick={() => unfold(s.name)}><Icon n={open === s.name ? 'down' : 'right'} /></button>
              {@render row(s.name, null, s.name, s.name === show?.name, when(s.saved))}
            </div>
            {#if open === s.name}
              {#each versions as v (v.version)}<div class="sub">{@render row(s.name, v.version, vname(v.version), s.name === show?.name && v.version === loaded, when(v.saved))}</div>{/each}
            {/if}
          {/each}
        </div>
        {#if step === 'load'}
          <div class="keys">{@render key('backup', sure ? 'Load without saving' : 'Load', load, pick === null, sure ? 'sure' : '')}{@render key('download', 'Download', download, pick === null)}{@render key('upload', 'Upload', () => fileInput.click())}</div>
        {:else}
          <div class="keys">{@render key('copy', 'Import parts', parts, pick === null)}{@render key('upload', 'From a file', () => psrInput.click())}</div>
        {/if}
      {/if}
    {/if}
  </div>
</div>

{#if newShow}
  <NewShowPopup onclose={() => (newShow = false)} ondone={(text) => { newShow = false; msg = { text, error: false }; refresh(); }} />
{/if}

<style>
  /* A page that doesn't need the whole screen keeps its content in the middle. */
  .page { flex: 1; min-height: 0; display: flex; justify-content: center; padding: 28px 16px; background: #0d0d0d; border: 1px solid var(--line); }
  .mid { width: 100%; max-width: 620px; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .nm { font-size: 34px; line-height: 1.1; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .state { margin-top: 6px; font-size: 15px; color: #a8a8a8; } .state b, .state i { margin-left: 12px; font-style: normal; font-weight: 600; } .state b { color: var(--sel); }
  .state i, .ok { color: #8fd69a; } .err { color: #f0a49a; }
  .state em { float: right; font-style: normal; font-weight: 600; }
  .now { flex: none; padding: 20px 18px; background: #1b1b1b; }
  header { flex: none; display: flex; align-items: center; gap: 16px; font-size: 15px; font-weight: 500; }
  h3 { flex: 1; margin: 0; font-size: 20px; font-weight: 600; color: #fff; }
  .as { flex: none; padding: 8px 8px 14px; background: #1b1b1b; } .hint { padding: 4px 9px 0; font-size: 14px; color: #8f8f8f; } .hint.err { color: #f0a49a; }
  .has { margin-top: 20px; display: flex; flex-wrap: wrap; justify-content: space-between; gap: 4px 16px; font-size: 14px; color: #8f8f8f; } .has b { color: #ddd; font-weight: 600; }
  .list { flex: 0 1 auto; min-height: 0; margin: 0; overflow-y: auto; background: #161616; }
  .sh { display: flex; }
  .ar { width: 52px; flex: none; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: #1e1e1e; color: #a8a8a8; font-size: 15px; padding: 0; }
  .r { flex: 1; min-width: 0; width: 100%; height: 52px; display: flex; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 14px; color: #a8a8a8; }
  .r b { font-size: 16px; font-weight: 600; color: #eee; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { padding-left: 52px; } .sub .r { height: 46px; } .sub .r b { font-size: 14.5px; font-weight: 500; }
  .tag { flex: 1; color: #8fd69a; white-space: nowrap; } .d { white-space: nowrap; font-variant-numeric: tabular-nums; }
  .r.on { background: #3a3215; } .r.on b { color: var(--sel); }
  .keys { flex: none; display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 8px; }
  .k { height: 56px; min-width: 0; padding: 0 8px; display: flex; align-items: center; justify-content: center; gap: 8px; border: 0; border-radius: 0; background: #232323; color: #fff; font: inherit; font-size: 15px; font-weight: 600; line-height: 1.15; }
  .k span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .k:disabled { background: #171717; color: #5c5c5c; }
  .big { flex: none; display: grid; grid-template-columns: 1fr 1fr; gap: 8px; } .big .k { height: 96px; font-size: 20px; gap: 12px; }
  .k.back { flex: none; width: 112px; } .k.dirty:not(:disabled) { background: #4a3e14; color: var(--sel); }
  .k.sure { background: var(--sel); color: #111; }
</style>
