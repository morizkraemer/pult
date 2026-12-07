<script lang="ts">
  import { engine } from './lib/engine.svelte';
  import { ui, type View } from './lib/ui.svelte';
  import CommandLine from './components/CommandLine.svelte';
  import PlaybackBar from './components/PlaybackBar.svelte';
  import Program from './views/Program.svelte';
  import Playback from './views/Playback.svelte';
  import Patch from './views/Patch.svelte';
  import Setup from './views/Setup.svelte';

  engine.connect();

  const VIEWS: { id: View; name: string }[] = [
    { id: 'program', name: 'Program' }, { id: 'playback', name: 'Playback' }, { id: 'patch', name: 'Patch' }, { id: 'setup', name: 'Setup' },
  ];
  const snap = $derived(engine.snap);
  const sel = $derived(snap?.state.programmer.selection.length ?? 0);
  const pr = $derived(snap?.state.programmer);
  const progActive = $derived(!!pr && (pr.lines.length > 0 || Object.keys(pr.values).length > 0));
  const progInactive = $derived(!!pr && ((pr.inactive_lines?.length ?? 0) > 0 || Object.keys(pr.inactive_values ?? {}).length > 0));
  let clock = $state(new Date());
  $effect(() => { const t = setInterval(() => (clock = new Date()), 1000); return () => clearInterval(t); });
</script>

<div class="app">
  <header>
    <span class="brand">Pult</span>
    <span>Show <span class="m bright">{snap?.show.name ?? '…'}{snap?.show.version ? `.v${String(snap.show.version).padStart(4, '0')}` : ''}{snap?.show.dirty ? ' *' : ''}</span></span>
    <span>Selection <span class={sel ? 'yl' : 'bright'}>{sel} fixture{sel === 1 ? '' : 's'}</span></span>
    <span>Programmer <span class={progActive ? 'pg' : progInactive ? 'pgi' : 'bright'}>{progActive ? 'active' : progInactive ? 'inactive only' : 'empty'}</span></span>
    {#if snap?.state.blackout}<span class="err">BLACKOUT</span>{/if}
    {#if snap && snap.state.grand_master < 1}<span>Grand <span class="yl m">{Math.round(snap.state.grand_master * 100)}</span></span>{/if}
    <span style="flex:1"></span>
    <span class="m">{#if snap}{snap.output.fps.toFixed(0)} Hz{/if}</span>
    <span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? '● engine' : '● reconnecting'}</span>
    <span class="m bright">{clock.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
  </header>

  <div class="body">
    <main>
      {#if !engine.show}
        <div class="wait dim">Waiting for the engine…</div>
      {:else if ui.view === 'program'}<Program />
      {:else if ui.view === 'playback'}<Playback />
      {:else if ui.view === 'patch'}<Patch />
      {:else}<Setup />{/if}
    </main>
    <nav aria-label="Views">
      {#each VIEWS as v}
        <button type="button" class="vb" class:on={ui.view === v.id} onclick={() => (ui.view = v.id)}>{v.name}</button>
      {/each}
    </nav>
  </div>
  <CommandLine />
  <PlaybackBar />
</div>

<style>
  .app { height: 100%; display: flex; flex-direction: column; gap: 2px; }
  header { height: 36px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 10px; background: #141414;
    border-bottom: 1px solid var(--line); font-size: 11px; color: var(--dim); white-space: nowrap; overflow: hidden; }
  .brand { color: #d6d6d6; font-weight: 600; font-size: 12px; }
  .bright { color: #d6d6d6; }
  .body { flex: 1; min-height: 0; display: flex; gap: 2px; }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  nav { width: 84px; flex: none; display: flex; flex-direction: column; gap: 2px; background: #0d0d0d; border: 1px solid var(--line); padding: 2px; }
  .vb { height: 56px; flex: none; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; }
  .vb.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .wait { margin: auto; }
</style>
