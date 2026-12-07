<script lang="ts">
  import { engine } from './lib/engine.svelte';
  import { screens } from './lib/screen.svelte';
  import CommandLine from './components/CommandLine.svelte';
  import PlaybackBar from './components/PlaybackBar.svelte';
  import EncoderBar from './components/EncoderBar.svelte';
  import ScreenGrid from './components/ScreenGrid.svelte';
  import ScreenPopups from './components/ScreenPopups.svelte';
  import ViewBar from './components/ViewBar.svelte';
  import Menu from './components/Menu.svelte';
  import { rights, RIGHTS } from './lib/rights.svelte';

  engine.connect();
  // Tell the engine which screen this is, again whenever the number changes.
  $effect(() => { void screens.number; rights.identify(); });

  // One browser window is one screen (MA3 screens 1, 2, 3 …): its windows,
  // view buttons and bars come from the show (see lib/screen.svelte.ts).
  const scr = $derived(screens.screen);
  const view = $derived(screens.currentView);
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
    <span>Screen <span class="m bright">{screens.number}</span>{#if !rights.full} <span class="yl">· {RIGHTS.find((r) => r.id === rights.rights)?.name}</span>{/if}</span>
    <span>View <span class={view ? 'yl' : 'bright'}>{view ? `${view.id} ${view.name}${scr.changed ? ' *' : ''}` : '–'}</span></span>
    <span>Selection <span class={sel ? 'yl' : 'bright'}>{sel} fixture{sel === 1 ? '' : 's'}</span></span>
    <span>Programmer <span class={progActive ? 'pg' : progInactive ? 'pgi' : 'bright'}>{progActive ? 'active' : progInactive ? 'inactive only' : 'empty'}</span></span>
    {#if snap?.state.blackout}<span class="err">BLACKOUT</span>{/if}
    {#if snap && snap.state.grand_master < 1}<span>Grand <span class="yl m">{Math.round(snap.state.grand_master * 100)}</span></span>{/if}
    <span style="flex:1"></span>
    <span class="m">{#if snap}{snap.output.fps.toFixed(0)} Hz{/if}</span>
    <span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? '● engine' : '● reconnecting'}</span>
    <span class="m bright">{clock.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
    {#if !scr.bars.viewBar}<button type="button" class="hm" onclick={() => (screens.menu = screens.menu ? null : 'display')}>Menu</button>{/if}
  </header>

  <div class="body">
    <main>
      {#if !engine.show}
        <div class="wait dim">Waiting for the engine…</div>
      {:else if screens.menu}<Menu />
      {:else}<ScreenGrid />{/if}
    </main>
    {#if scr.bars.viewBar}<ViewBar />{/if}
  </div>
  {#if scr.bars.encoderBar && rights.canProgram}<EncoderBar />{/if}
  {#if scr.bars.commandLine && rights.canProgram}<CommandLine />{/if}
  {#if scr.bars.playbackBar}<PlaybackBar />{/if}
</div>
<ScreenPopups />

<style>
  .app { height: 100%; display: flex; flex-direction: column; gap: 2px; }
  header { height: 36px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 10px; background: #141414;
    border-bottom: 1px solid var(--line); font-size: 11px; color: var(--dim); white-space: nowrap; overflow: hidden; }
  .brand { color: #d6d6d6; font-weight: 600; font-size: 12px; }
  .bright { color: #d6d6d6; }
  .body { flex: 1; min-height: 0; display: flex; gap: 2px; }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .hm { height: 26px; padding: 0 10px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; }
  .wait { margin: auto; }
</style>
