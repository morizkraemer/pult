<script lang="ts">
  import { clearCloses } from './lib/popups.svelte';
  import { applyPageScale } from './lib/pageScale';
  import { engine } from './lib/engine.svelte';
  import { screens, type Menu as MenuPage } from './lib/screen.svelte';
  import { uiMemory } from './lib/uiMemory.svelte';
  import './lib/popupRoute.svelte';
  import CommandLine from './components/CommandLine.svelte';
  import PlaybackBar from './components/PlaybackBar.svelte';
  import EncoderBar from './components/EncoderBar.svelte';
  import ScreenGrid from './components/ScreenGrid.svelte';
  import ScreenPopups from './components/ScreenPopups.svelte';
  import CueListPopup from './components/CueListPopup.svelte';
  import Swipey from './components/Swipey.svelte';
  import ViewBar from './components/ViewBar.svelte';
  import Menu from './components/Menu.svelte';
  import { rights, RIGHTS } from './lib/rights.svelte';
  import StoreOptions from './components/StoreOptions.svelte';
  import CopyOptions from './components/CopyOptions.svelte';
  import DeleteAsk from './components/DeleteAsk.svelte';
  import RecookPopup from './components/RecookPopup.svelte';
  import StoreSettings from './components/StoreSettings.svelte';
  import PoolSettings from './components/PoolSettings.svelte';
  import { ui } from './lib/ui.svelte';
  import { controller } from './lib/controller.svelte';
  import { webControllers } from './lib/webControllers.svelte';
  import { syncSurfaces } from './lib/surfaceSync.svelte';
  import Calculator from './components/Calculator.svelte';
  import { installCalcInputs } from './lib/calc.svelte';
  import { installKeyboardInputs } from './lib/keyboard.svelte';
  import KeyboardDock from './components/KeyboardDock.svelte';
  import KeysPopup from './components/KeysPopup.svelte';
  import { cueNum } from './lib/execDisplay';
  import { encoderBarPx } from './lib/layout';
  import ShortcutKeys from './components/ShortcutKeys.svelte';
  import LockScreen from './components/LockScreen.svelte';
  import OutputOff from './components/OutputOff.svelte';
  import { outputSwitch } from './lib/outputSwitch.svelte';
  import { lock } from './lib/lock.svelte';
  import { installUiReload } from './lib/uiReload';
  import Icon from './components/Icon.svelte';

  engine.connect();
  engine.watch();
  installUiReload();
  engine.onInput = (m) => controller.handle(m);
  controller.start();
  webControllers.start();
  // Number fields open the calculator on tap (MA3), not the on-screen keyboard.
  installCalcInputs();
  installKeyboardInputs();
  // Hardware bindings follow the surfaces (Menu > Surfaces).
  syncSurfaces();
  // Tell the engine which screen this is, again whenever the number changes.
  $effect(() => { void screens.number; rights.identify(); });
  // A reload comes back on the Menu page it was on (scrolls and list cursors: lib/uiMemory).
  uiMemory.setScreen(screens.number);
  if (uiMemory.menu) screens.menu = uiMemory.menu as MenuPage;
  $effect(() => { uiMemory.setScreen(screens.number); uiMemory.setMenu(screens.menu); });
  // Configure display opens and closes on every screen at once (Moriz, 17 Dec),
  // each showing its own settings, so screens without a Menu key can be set up too.
  let menuWas = screens.menu;
  $effect(() => {
    const m = screens.menu;
    if (m === menuWas) return;
    if (m === 'display') engine.fire({ cmd: 'display_config', open: true });
    else if (menuWas === 'display') engine.fire({ cmd: 'display_config', open: false });
    menuWas = m;
  });
  let cfgWas: boolean | undefined;
  $effect(() => {
    const on = engine.snap?.display_config;
    if (on === undefined || on === cfgWas) return;
    cfgWas = on;
    if (on && screens.menu !== 'display') { menuWas = 'display'; screens.menu = 'display'; }
    else if (!on && screens.menu === 'display') { menuWas = null; screens.menu = null; }
  });
  // A latched Step (presets fill one step each) lets go on Clear and on a new
  // selection: MA3's Step is held, so it never outlives what it was for.
  let stepSel = '';
  $effect(() => {
    const pr = engine.snap?.state.programmer;
    const sel = (pr?.selection ?? []).join(',');
    const empty = !pr || (!pr.selection.length && !pr.lines.length);
    if (ui.stepHeld && (empty || (stepSel && sel !== stepSel))) ui.stepHeld = false;
    stepSel = sel;
  });
  // MA3 (encoder toolbar): clearing the programmer sends the layer toolbar
  // back to Values and Timings / Absolute; Phaser Overall and Phaser Steps
  // keep the layer they were on for next time (EncoderBar's lastLayer).
  // The step bar goes back to step 1 in the engine (clear_active / clear_all).
  let hadActive = false;
  $effect(() => {
    const pr = engine.snap?.state.programmer;
    if (!pr) return;
    const active = pr.lines.length > 0 || Object.keys(pr.values).length > 0;
    if (hadActive && !active) ui.encoderLayer = 'absolute';
    hadActive = active;
  });

  // The feature group and dynamic preset pool live in the engine, so a pick
  // on one screen moves the encoder bar and dynamic pools on every screen.
  const feature = $derived(engine.snap?.state.programmer.feature);
  const presetPool = $derived(engine.snap?.state.programmer.preset_pool);
  $effect(() => { ui.followFeature(feature, presetPool); });

  // One browser window is one screen (MA3 screens 1, 2, 3 …): its windows,
  // view buttons and bars come from the show (see lib/screen.svelte.ts).
  const scr = $derived(screens.screen);
  $effect(() => { applyPageScale(scr.bars.scale ?? 100); });
  const view = $derived(screens.currentView);
  const snap = $derived(engine.snap);
  const sel = $derived(snap?.state.programmer.selection.length ?? 0);
  const pr = $derived(snap?.state.programmer);
  const progActive = $derived(!!pr && (pr.lines.length > 0 || Object.keys(pr.values).length > 0));
  const progInactive = $derived(!!pr && ((pr.inactive_lines?.length ?? 0) > 0 || Object.keys(pr.inactive_values ?? {}).length > 0));
  // Edit Cue ends when Blind goes off some other way (another screen, a show load).
  // (Only once Blind has been seen on: the state arrives a moment after Edit Cue.)
  let sawBlind = false;
  $effect(() => {
    if (!ui.editing || !snap) { sawBlind = false; return; }
    if (snap.state.blind) sawBlind = true;
    else if (sawBlind) { ui.editing = null; sawBlind = false; }
  });
  // Screen settings Show: a screen can drop the header and the window area.
  // Without windows the playback bar (else the encoder bar) takes the free height.
  // Auto panel: encoder bar and playback bar share one slot (command line keys switch).
  const shared = $derived(!!scr.bars.autoPanel && scr.bars.encoderBar && scr.bars.playbackBar && rights.canProgram);
  const encOn = $derived(scr.bars.encoderBar && rights.canProgram && (!shared || screens.panel.encoder));
  const pbOn = $derived(scr.bars.playbackBar && (!shared || screens.panel.playback));
  // The Menu takes the bars' room (only the command line stays).
  const barsHidden = $derived(!!screens.menu);
  const fill = $derived(scr.bars.windows !== false ? null : pbOn ? 'playback' : encOn ? 'encoder' : null);
  // Order of the two bars (Configure display: Encoders on top / Playbacks on top).
  const order = $derived(scr.bars.playbackFirst ? (['playback', 'encoder'] as const) : (['encoder', 'playback'] as const));
  const encPx = $derived(encoderBarPx(scr.bars));
  // Esc leaves Setup mode (when no pop-up is open; pop-ups take Esc first).
  $effect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape' && ui.execSetup && !screens.popup) ui.execSetup = false; };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  });
  // A new selection (Fixture sheet, groups, Layout, command line, any screen)
  // brings the encoders up; an empty selection goes back to the playbacks.
  let panelSel = '';
  $effect(() => {
    const s = (engine.snap?.state.programmer.selection ?? []).join(',');
    if (s === panelSel) return;
    panelSel = s;
    // Both on (stacked) stays as it is; with one bar the selection picks it.
    if (shared && !(screens.panel.encoder && screens.panel.playback)) screens.panel = { encoder: !!s, playback: !s };
  });
  const inputs = $derived(snap?.input?.devices ?? []);
  let clock = $state(new Date());
  $effect(() => { const t = setInterval(() => (clock = new Date()), 1000); return () => clearInterval(t); });
  clearCloses(() => !!ui.execSetup, () => (ui.execSetup = false));
</script>


<div class="app">
  {#if scr.bars.header !== false}
  <header>
    <!-- Status on the left gives way (clips) when the screen is narrow, so the keys on the right,
         Menu above all, always stay on screen (iPad: Menu was cut off). -->
    <div class="info">
    <span class="brand">Pult</span>
    <button type="button" class="hl" onclick={() => (screens.menu = 'backup')}>Show <span class="m bright">{snap?.show.name ?? '…'}{snap?.show.version ? `.v${String(snap.show.version).padStart(4, '0')}` : ''}{snap?.show.dirty ? ' *' : ''}</span></button>
    <span>Screen <span class="m bright">{screens.number}</span>{#if !rights.full} <span class="yl">· {RIGHTS.find((r) => r.id === rights.rights)?.name}</span>{/if}</span>
    <span>View <span class={view ? 'yl' : 'bright'}>{view ? `${view.id} ${view.name}${scr.changed ? ' *' : ''}` : '–'}</span></span>
    <span>Selection <span class={sel ? 'yl' : 'bright'}>{sel} fixture{sel === 1 ? '' : 's'}</span></span>
    <span>Programmer <span class={progActive ? 'pg' : progInactive ? 'pgi' : 'bright'}>{progActive ? 'active' : progInactive ? 'inactive only' : 'empty'}</span></span>
    {#if snap?.state.blind}<button type="button" class="mode" onclick={() => (ui.editing ? ui.endEdit() : engine.fire({ cmd: 'blind', on: false }))}>{ui.editing ? `BLIND EDIT cue ${cueNum(ui.editing.number)}` : 'BLIND'}</button>{/if}
    {#if snap?.state.preview}<button type="button" class="mode" onclick={() => engine.fire({ cmd: 'preview', sequence: null })}>PREVIEW {snap.state.preview.sequence}/{snap.state.preview.cue}</button>{/if}
    {#if snap?.state.highlight}<button type="button" class="mode" onclick={() => engine.fire({ cmd: 'highlight', on: false })}>HIGHLIGHT</button>{/if}
    {#if snap?.state.freeze}<button type="button" class="mode err" onclick={() => engine.fire({ cmd: 'freeze', on: false })}>FREEZE</button>{/if}
    {#if snap?.state.programmer_fade}<button type="button" class="mode" onclick={() => engine.fire({ cmd: 'programmer_fade', seconds: 0 })}>Prog time {snap.state.programmer_fade}s</button>{/if}
    {#if snap?.state.blackout}<span class="err">BLACKOUT</span>{/if}
    {#if lock.controls && !lock.screens}<button type="button" class="mode err" onclick={() => (lock.open = true)}>CONTROLS LOCKED</button>{/if}
    {#if !outputSwitch.on}<button type="button" class="mode err" onclick={() => outputSwitch.ask()}>OUTPUT OFF</button>{/if}
    {#if snap && snap.state.grand_master < 1}<span>Grand <span class="yl m">{Math.round(snap.state.grand_master * 100)}</span></span>{/if}
    </div>
    {#if inputs.length}<button type="button" class="hl" onclick={() => (screens.menu = 'controllers')}>Inputs <span class="bright">{inputs.length} device{inputs.length === 1 ? '' : 's'}</span> <span class={inputs.some((d) => d.online) ? 'pb' : 'dim'}>●</span></button>{/if}
    <button type="button" class="hl" onclick={() => (screens.menu = 'output')}><span class="m">{#if snap && engine.connected}{snap.output.fps.toFixed(0)} Hz{:else}– Hz{/if}</span></button>
    <button type="button" class="hl" onclick={() => (screens.popup = { kind: 'engine' })}><span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? '● engine' : '● reconnecting'}</span></button>
    <span class="m bright">{clock.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
    <ShortcutKeys small />
    <button type="button" class="hm lk" class:on={lock.open} onclick={() => (lock.open = !lock.open)} aria-label="Lock" title="Lock screens and controls (F9)"><Icon n="lock" size={16} /></button>
    <button type="button" class="hm mn" class:on={screens.menu !== null} onclick={() => (screens.menu = screens.menu ? null : 'patch')} aria-label="Menu" title="Menu"><Icon n="menuCog" size={20} /></button>
  </header>
  {:else if !scr.bars.viewBar && !screens.menu}
    <div class="corner"><button type="button" class="hm" onclick={() => (screens.menu = screens.menu ? null : 'display')} aria-label="Menu" title="Menu"><Icon n="menuCog" size={18} /></button></div>
  {/if}
  {#if ui.execSetup}
    <!-- Setup mode (hold any executor, or a Setup key): floats while on, Done / Esc leaves it. -->
    <div class="setupbar" role="status"><span><b>Setup</b> · tap an executor to edit it, drag to move it</span><button type="button" class="tile c sel" onclick={() => (ui.execSetup = false)}>Done</button></div>
  {/if}

  <div class="body">
    <main>
      {#if !engine.show}
        <div class="wait dim">Waiting for the engine…</div>
      {:else if screens.menu}<Menu />
      {:else if fill === 'encoder'}<EncoderBar fill />
      {:else if fill === 'playback'}
        <div class="fillcol">
          {#if encOn && !scr.bars.playbackFirst}<EncoderBar height={encPx} /><div class="rule"></div>{/if}
          <PlaybackBar fill />
          {#if encOn && scr.bars.playbackFirst}<div class="rule"></div><EncoderBar height={encPx} />{/if}
        </div>
      {:else}<ScreenGrid />{/if}
    </main>
    {#if scr.bars.viewBar}<ViewBar />{/if}
  </div>
  <!-- Command line above the encoder bar (Moriz, 9 Dec); MA3 has it below. -->
  {#if scr.bars.commandLine && rights.canProgram}<CommandLine />{/if}
  <!-- The Menu is settings, not programming: it gets the encoder bar's and playback bar's room. The command line stays. -->
  {#if shared && !fill && !barsHidden}
    <!-- Auto panel: one fixed height for both bars, so switching never moves anything. -->
    <!-- Both keys on: both bars, each at that height (double). -->
    {#each order as b (b)}
      {#if b === 'encoder' && encOn}<div class="slot" style="height:{(scr.bars.panelRows ?? 3) * 64}px"><EncoderBar fill /></div>
      {:else if b === 'playback' && pbOn}<div class="slot" style="height:{(scr.bars.panelRows ?? 3) * 64}px"><PlaybackBar fill /></div>{/if}
    {/each}
  {:else if !fill && !barsHidden}
    {#each order as b (b)}
      {#if b === 'encoder' && encOn}<EncoderBar height={encPx} />
      {:else if b === 'playback' && pbOn}<PlaybackBar />{/if}
    {/each}
  {/if}
</div>
<ScreenPopups />
<CueListPopup />
<Swipey />
<StoreOptions />
<CopyOptions />
<DeleteAsk />
<RecookPopup />
<StoreSettings />
<PoolSettings />
<Calculator />
<KeyboardDock />
<KeysPopup />
<OutputOff />
<LockScreen />

<style>
  /* The docked screen keyboard takes the bottom of the screen; the desk shrinks above it. */
  .app { height: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 2px; }
  header { height: 36px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 10px; background: #141414;
    border-bottom: 1px solid var(--line); font-size: 11px; color: var(--dim); white-space: nowrap; overflow: hidden; }
  header > * { flex: none; }
  header > .info { flex: 1 1 0; min-width: 0; display: flex; align-items: center; gap: 14px; overflow: hidden; height: 100%; }
  .brand { color: #d6d6d6; font-weight: 600; font-size: 12px; }
  .bright { color: #d6d6d6; }
  .body { flex: 1; min-height: 0; display: flex; gap: 2px; }
  /* No window frame around the encoder bar here: the divide is the only line between the bars. */
  .fillcol > :global(.bar) { border: 0; }
  .fillcol { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  /* One line between the two bars. */
  .rule { height: 1px; flex: none; background: #3d3d3d; margin: 3px 0; }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .hm.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .hm { height: 26px; padding: 0 10px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; }
  /* Menu holds every setting of the desk: wider than its neighbours, cog in yellow. */
  .hm.mn { width: 48px; padding: 0; display: flex; align-items: center; justify-content: center; }
  .hm.lk { padding: 0 7px; display: flex; align-items: center; }
  .wait { margin: auto; }
  .slot { flex: none; display: flex; flex-direction: column; min-height: 0; }
  .corner { position: fixed; top: 0; right: 0; z-index: 5; }
  .corner .hm { height: 22px; padding: 0 8px; font-size: 10px; opacity: .75; border-radius: 0 0 0 4px; }
  .setupbar { position: fixed; top: 6px; left: 50%; transform: translateX(-50%); z-index: 20; display: flex; align-items: center; gap: 12px;
    padding: 4px 4px 4px 14px; background: #171717; border: 1px solid #555; border-radius: 2px; box-shadow: 0 6px 24px rgba(0, 0, 0, .7); font-size: 12px; color: #d6d6d6; white-space: nowrap; }
  .setupbar b { color: var(--sel); font-weight: 600; }
  .setupbar button { height: 40px; min-width: 88px; font-size: 13px; }
  .mode { height: 24px; padding: 0 8px; border: 1px solid var(--sel-line); color: var(--sel); background: var(--sel-bg); border-radius: 2px; font-size: 11px; }
  .mode.err { border-color: var(--warn); color: var(--warn); background: #241414; }
  .hl { background: none; border: 0; padding: 0; color: var(--dim); font-size: 11px; }
  /* Header keys are small to look at but take the whole header height and
     half the gap on each side as touch area (Moriz: hard to hit). */
  header button { position: relative; overflow: visible; }
  header button::after { content: ''; position: absolute; top: -6px; bottom: -6px; left: -7px; right: -7px; }
  .hl::after { top: -12px; bottom: -12px; }
  header button:last-child::after { right: -10px; }
</style>
