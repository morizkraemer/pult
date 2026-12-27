<script lang="ts">
  import Icon from '../components/Icon.svelte';
  // MA3 Menu > Backup: save the show, Oops, load another show or an older version.
  // Download / Upload move show files between pultd and this device (MA3: Save/Load to USB).
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';
  import NewShowPopup from '../components/NewShowPopup.svelte';
  import { psrSource } from '../lib/psrSource.svelte';

  type Version = { version: number; path: string };
  type ShowInfo = { slug: string; name: string; latest: number; versions: number };
  let shows = $state<ShowInfo[]>([]);
  let confirmShow = $state<string | null>(null);
  const snap = $derived(engine.snap);
  const show = $derived(engine.show);
  let versions = $state<Version[]>([]);
  // Versions panel starts collapsed (Moriz, 21 Dec): only its title bar shows until opened.
  let versionsOpen = $state(false);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let confirmLoad = $state<number | null>(null);
  let newShow = $state(false);
  let uploaded = $state<string | null>(null);
  let fileInput: HTMLInputElement;
  let psrInput: HTMLInputElement;
  // Partial show read (MA3 Show Creator > Partial Show Read) from a saved show or a file on this device.
  function importShow(s: ShowInfo) {
    act(async () => {
      const r = await engine.send({ cmd: 'read_show', name: s.name });
      await psrSource.open(r.file, `${s.name} ${vname(r.version)}`);
      return '';
    });
  }
  async function importFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    await act(async () => { await psrSource.open(await file.text(), file.name); return ''; });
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
  const slugOf = (n: string) => n.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'show';
  // The show as it is now, unsaved changes included.
  function downloadCurrent() {
    if (!show) return;
    const v = snap?.show.version;
    const tag = snap?.show.dirty || !v ? 'now' : vname(v);
    saveFile(`${slugOf(show.name)}.${tag}.json`, JSON.stringify(show, null, 2));
    msg = { text: `Downloaded ${show.name}${snap?.show.dirty ? ' with unsaved changes' : ''}`, error: false };
  }
  function downloadShow(s: ShowInfo) {
    act(async () => {
      const r = await engine.send({ cmd: 'read_show', name: s.name });
      saveFile(`${s.slug}.${vname(r.version)}.json`, r.file);
      return `Downloaded ${s.name} ${vname(r.version)}`;
    });
  }
  async function upload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    await act(async () => {
      const r = await engine.send({ cmd: 'import_show', file: await file.text() });
      uploaded = r.slug;
      return `Uploaded ${r.name} as ${vname(r.version)}. Load it from Shows.`;
    });
  }

  async function refresh() {
    try { versions = (await engine.send({ cmd: 'list_versions' })).reverse(); }
    catch { versions = []; }
    try { shows = await engine.send({ cmd: 'list_shows' }); }
    catch { shows = []; }
  }
  $effect(() => { if (engine.connected) refresh(); });

  async function act(f: () => Promise<string>) {
    try { const text = await f(); msg = text ? { text, error: false } : null; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
    await refresh();
  }
  const save = () => act(async () => { const v = await engine.send({ cmd: 'save_show' }); return `Saved version ${v.version}`; });
  function load(v: number) {
    // Loading resets playback and the programmer, so it takes a second tap.
    if (confirmLoad !== v) { confirmLoad = v; return; }
    confirmLoad = null;
    act(async () => { await engine.send({ cmd: 'load_show', version: v }); return `Loaded version ${v}`; });
  }
  function loadShow(s: ShowInfo) {
    if (confirmShow !== s.slug) { confirmShow = s.slug; return; }
    confirmShow = null;
    act(async () => { await engine.send({ cmd: 'load_show', name: s.name }); return `Loaded ${s.name} v${s.latest}`; });
  }
  const vname = (v: number) => `v${String(v).padStart(4, '0')}`;
</script>

<div class="page">
  <div class="col">
    <Window title="Show" info={show?.name ?? ''} style="flex:none">
      <div class="kv">
        <span class="dim">Name</span><span class="name">{show?.name}</span>
        <span class="dim">Saved version</span><span class="m">{snap?.show.version ? vname(snap.show.version) : 'never saved'}</span>
        <span class="dim">Unsaved changes</span><span class={snap?.show.dirty ? 'yl' : ''}>{snap?.show.dirty ? 'yes' : 'no'}</span>
        <span class="dim">Contents</span><span>{show?.fixtures.length} fixtures, {show?.groups.length} groups, {show?.presets.length} presets, {show?.sequences.length} sequences, {show?.executors.length} executors</span>
      </div>
      <div class="btns">
        <button type="button" class="tile c sel" onclick={save}><span class="iw"><Icon n="save" /> Save</span></button>
        <button type="button" class="tile c" onclick={() => act(async () => { await engine.send({ cmd: 'oops' }); return 'Undid the last show change'; })}><span class="iw"><Icon n="undo" /> Oops</span></button>
        <button type="button" class="tile c" onclick={() => (newShow = true)}>New Show</button>
        <button type="button" class="tile c" onclick={downloadCurrent}><span class="iw"><Icon n="download" /> Download</span></button>
        <button type="button" class="tile c" onclick={() => fileInput.click()}><span class="iw"><Icon n="upload" /> Upload</span></button>
        <input type="file" accept=".json,application/json" hidden bind:this={fileInput} onchange={upload} />
        <button type="button" class="tile c" onclick={() => psrInput.click()}>Import from file</button>
        <input type="file" accept=".json,application/json" hidden bind:this={psrInput} onchange={importFile} />
        {#if msg}<span class={msg.error ? 'err' : 'pb'}>{msg.text}</span>{/if}
      </div>
    </Window>
    <Window title="Shows" info="saved in the engine's show folder" style="flex:1">
      <table>
        <thead><tr><th>Show</th><th>Latest</th><th>Versions</th><th></th></tr></thead>
        <tbody>
          {#each shows as s (s.slug)}
            <tr class={s.name === show?.name ? 'cur' : ''} class:new={uploaded === s.slug}>
              <td>{s.name}</td><td class="m">{vname(s.latest)}</td><td class="m">{s.versions}</td>
              <td class="act"><div class="acts">{#if s.name !== show?.name}<button type="button" class="tile c dl" onclick={() => importShow(s)}>Import</button>{/if}<button type="button" class="tile c dl" onclick={() => downloadShow(s)}><span class="iw"><Icon n="download" /> Download</span></button><button type="button" class="tile c load" class:sel={confirmShow === s.slug} onclick={() => loadShow(s)}>{confirmShow === s.slug ? 'Tap again to load' : 'Load latest'}</button></div></td>
            </tr>
          {:else}
            <tr><td colspan="4" class="dim">No saved shows yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
  </div>
  <div class="col">
    {#if !versionsOpen}
      <Window title="Versions of {show?.name ?? ''}" info="{versions.length} saved" style="flex:none">
        {#snippet right()}<button type="button" class="tile c xs" onclick={() => (versionsOpen = true)}><span class="iw"><Icon n="eye" /> Show</span></button>{/snippet}
        {#snippet children()}{/snippet}
      </Window>
    {:else}
    <Window title="Versions of {show?.name ?? ''}" info="every save is a new file; nothing is overwritten" style="flex:1">
      {#snippet right()}<button type="button" class="tile c xs" onclick={() => (versionsOpen = false)}><span class="iw"><Icon n="eyeOff" /> Hide</span></button>{/snippet}
      <table>
        <thead><tr><th>Version</th><th>File</th><th></th></tr></thead>
        <tbody>
          {#each versions as v (v.version)}
            <tr class={v.version === snap?.show.version ? 'cur' : ''}>
              <td class="m">{vname(v.version)}</td><td class="m dim">{v.path}</td>
              <td class="act"><button type="button" class="tile c load" class:sel={confirmLoad === v.version} onclick={() => load(v.version)}>{confirmLoad === v.version ? 'Tap again to load' : 'Load'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="3" class="dim">No saved versions yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
    {/if}
  </div>
</div>

{#if newShow}
  <NewShowPopup onclose={() => (newShow = false)} ondone={(text) => { newShow = false; msg = { text, error: false }; refresh(); }} />
{/if}

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .kv { display: grid; grid-template-columns: 160px 1fr; gap: 6px 12px; padding: 10px; font-size: 12px; }
  .btns { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; padding: 0 3px 3px; }
  .btns .tile { width: 120px; height: 46px; }
  .btns span { padding-left: 10px; }
  .act { text-align: right; }
  .acts { display: flex; justify-content: flex-end; }
  .load { height: 40px; width: 116px; }
  .kv .name { font-size: 22px; font-weight: 600; line-height: 1.1; }
  .xs { height: 28px; font-size: 11px; padding: 0 8px; }
  .dl { height: 40px; width: 84px; margin-right: 2px; }
  tr.new td { box-shadow: inset 0 0 0 999px rgba(80, 200, 120, 0.12); }
  @media (max-width: 900px) { .page { flex-direction: column; overflow: auto; } }
</style>
