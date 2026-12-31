<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Pop-ups on top of the screen: Add window, window settings, Store view.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { POOL_COLOR } from '../lib/poolColors';
  import { type WindowSettings } from '../lib/layout';
  import { findSaved, sameSettings, windowScope, withSaved, withoutSaved } from '../lib/saved';
  import { rights } from '../lib/rights.svelte';
  import { COMMON_SETTINGS, settingValue, windowDef } from '../windows/registry';
  import { PRESET_POOLS } from '../lib/types';
  import AddWindow from './AddWindow.svelte';
  import PickDropdown from './PickDropdown.svelte';
  import SavedSettings from './SavedSettings.svelte';
  import ExecutorConfig from './ExecutorConfig.svelte';
  import MacroEditor from './MacroEditor.svelte';
  import AppearanceEditor from './AppearanceEditor.svelte';
  import MatricksEditor from './MatricksEditor.svelte';
  import PhaserEditor from '../windows/PhaserEditor.svelte';
  import MatricksWindow from '../windows/MatricksWindow.svelte';
  import PagesPool from '../windows/PagesPool.svelte';
  import ColorPicker from './ColorPicker.svelte';
  import EngineInfo from './EngineInfo.svelte';
  import Help from './Help.svelte';
  import SequenceEditor from './SequenceEditor.svelte';
  import SettingTiles from './SettingTiles.svelte';
  import { references, refSpec, refText } from '../lib/references';
  import { picker, PICKER_MODES } from '../lib/pickerState.svelte';
  import { latest } from '../lib/frame';
  import { calc } from '../lib/calc.svelte';
  import { ui } from '../lib/ui.svelte';
  import GroupEditor from './GroupEditor.svelte';
  import BigPop, { type PopCell } from './BigPop.svelte';
  import { matricks } from '../lib/matricksState.svelte';
  import { phaserEdit } from '../lib/phaserEdit.svelte';

  const p = $derived(screens.popup);
  const close = () => (screens.popup = null);
  const ex = $derived(engine.show?.executors.find((x) => x.id === ui.selectedExecutor));
  const exSeq = $derived(ex && typeof ex.assignment === 'object' && 'sequence' in ex.assignment ? engine.show?.sequences.find((q) => q.id === (ex.assignment as { sequence: number }).sequence) : undefined);
  const exCells = $derived<PopCell[]>(ex ? [{ k: 'Fix', v: ex.fixed ? 'On' : 'Off', on: !!ex.fixed, run: () => engine.fire({ cmd: 'edit', op: 'fix_executor', page: ex.page, slot: ex.slot, on: !ex.fixed } as never) },
    { k: 'Executor', v: 'Clear', red: true, run: () => { engine.fire({ cmd: 'edit', op: 'clear_slot', page: ex.page, slot: ex.slot } as never); ui.selectedExecutor = null; } }] : []);

  // Group editor: where the group is used.
  function groupCells(id: number): PopCell[] {
    const refs = references(engine.show!, { group: id });
    return [{ k: 'References', v: refText(refs.length), off: !refs.length, dd: () => refSpec(refs) }];
  }

  // ---- Window settings
  const slide = latest((s: { id: string; set: WindowSettings }) => screens.setWindowSettings(s.id, s.set));
  const win = $derived(p?.kind === 'settings' ? screens.window(p.window) : undefined);
  const def = $derived(win ? windowDef(win.type) : undefined);
  // The window's own settings first, grouped by section; Title bar / Font size last under "Window".
  const sections = $derived.by(() => {
    const out: { name: string; defs: typeof COMMON_SETTINGS }[] = [];
    for (const d of [...(def?.settings ?? []), ...COMMON_SETTINGS]) {
      const name = d.section ?? '';
      const sec = out.find((x) => x.name === name) ?? (out.push({ name, defs: [] }), out[out.length - 1]);
      sec.defs.push(d);
    }
    return out;
  });

  // Save / Load (MA3 window preferences): every window type has its own list.
  const scope = $derived(win ? windowScope(win.type) : '');
  const saved = $derived(win ? screens.saved(scope) : []);
  const defaults = $derived(Object.fromEntries([...(def?.settings ?? []), ...COMMON_SETTINGS].map((d) => [d.key, d.default])));
  /** The saved settings this window has right now. */
  const loaded = $derived(saved.find((s) => sameSettings(s.settings, win?.settings ?? {}, defaults)));
  let saving = $state(false);
  let loadAt = $state<DOMRect | null>(null);
  $effect(() => { void (p?.kind === 'settings' && p.window); saving = false; loadAt = null; });
  function load(name: string | null) {
    const s = name !== null ? findSaved(saved, name) : undefined;
    if (!win || !s) return;
    const id = win.id;
    screens.loadWindowSettings(id, s.settings);
    const now = screens.window(id);
    if (now && def) screens.growWindow(id, def.minOf?.(now) ?? def.min);
  }

  // ---- Store view
  let name = $state('');
  let storeId = $state(1);
  $effect(() => {
    if (p?.kind === 'store') {
      storeId = p.id;
      name = screens.views.find((v) => v.id === p.id)?.name ?? '';
    }
  });
  const overwriting = $derived(p?.kind === 'store' && screens.views.some((v) => v.id === storeId));
  const storeLocked = $derived(p?.kind === 'store' && screens.isLocked(storeId));

  // ---- View settings (Edit View n, Settings swipe on the Views pool, Settings in Store view)
  const vw = $derived(p?.kind === 'view' ? screens.views.find((v) => v.id === p.id) : undefined);
  function viewTry(f: () => void) { try { f(); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; } }

  function doStore() {
    if (p?.kind !== 'store' || storeLocked) return;
    screens.store(Math.max(1, Math.round(storeId)), name || `View ${storeId}`, p.button);
  }
</script>

{#if p?.kind === 'add'}
  <AddWindow rect={p.rect} />
{:else if p?.kind === 'settings' && win}
  {@const beside = def?.panel || def?.settings?.some((d) => d.slider) ? screens.screen.grid.cols - win.x - win.w - win.x : null}
  <!-- A window with a panel or sliders is seen changing: the pop-up opens beside it. -->
  <BigPop size="side" side={beside !== null && beside <= 0 ? 'left' : 'right'} no="Window settings" name={def?.title?.(win, engine.show) ?? def?.name ?? win.type} color={def?.color} onClose={close}
    cells={[...(rights.canProgram ? [{ k: 'Settings', v: 'Save', on: saving, run: () => (saving = !saving) }] : []), { k: 'Settings ', v: 'Load', off: !saved.length, run: (el: Element) => (loadAt = el.getBoundingClientRect()) }, { k: 'Window', v: 'Delete', red: true, run: () => screens.deleteWindow(win.id) }]}>
    {#if saving}<SavedSettings list={saved} current={win.settings ?? {}} start={loaded?.name}
      onsave={(n, s) => screens.setSaved(scope, withSaved(saved, n, s))} ondelete={(n) => screens.setSaved(scope, withoutSaved(saved, n))} onclose={() => (saving = false)} />{/if}
    {#if loadAt}<PickDropdown at={loadAt} onclose={() => (loadAt = null)}
      spec={{ title: 'Load', numbers: false, choices: saved.map((s) => ({ words: s.name, no: '', name: s.name, on: s === loaded })), onpick: load }} />{/if}
    {#if def?.panel}{@const Panel = def.panel}<Panel {win} />{/if}
    <SettingTiles {sections} value={(d) => settingValue(win, d)} set={(k, v) => screens.setWindowSettings(win.id, { [k]: v })} slide={(k, v) => slide.push({ id: win.id, set: { [k]: v } })} done={() => slide.flush()} />
    <div class="foot dim">{win.w} × {win.h} cells at {win.x + 1}, {win.y + 1}. Stored with the view.</div>
  </BigPop>
{:else if p?.kind === 'executor'}
  <BigPop no={ex ? `Executor ${ex.page}.${ex.slot}` : 'Executor settings'} name={exSeq?.name ?? (ex ? 'Settings' : 'Tap an executor')} color={exSeq ? POOL_COLOR.sequences : undefined} cells={exCells} onClose={close}><ExecutorConfig onClose={close} /></BigPop>
{:else if p?.kind === 'phaser'}
  <BigPop no="Phaser editor" name={phaserEdit.phaser?.name || 'Programmer'} color={POOL_COLOR.presets} onClose={close}><PhaserEditor settings={{ pool: false }} /></BigPop>
{:else if p?.kind === 'matricks'}
  <BigPop no="On the selection" name="MAtricks" color={POOL_COLOR.matricks} onClose={close}><div class="mxe"><MatricksWindow title="MAtricks" /></div></BigPop>
{:else if p?.kind === 'engine'}
  <EngineInfo onClose={close} />
{:else if p?.kind === 'help'}
  <BigPop no="Pult manual" name="Help" onClose={close}><Help autofocus /></BigPop>
{:else if p?.kind === 'sequence'}
  {#key p.id}<SequenceEditor id={p.id} start={!!p.settings} onClose={close} />{/key}
{:else if p?.kind === 'pages'}
  <BigPop no="Page {engine.snap?.state.page ?? 1}" name="Pages" color={POOL_COLOR.pages} onClose={close}><PagesPool onPicked={close} /></BigPop>
{:else if p?.kind === 'color'}
  <BigPop no="On the selection" name="Color picker" color={POOL_COLOR.presets} onClose={close}
    cells={PICKER_MODES.map((m) => ({ k: m.hint, v: m.name, on: picker.popupMode === m.id, run: () => (picker.popupMode = m.id) }))}><ColorPicker mode={picker.popupMode} /></BigPop>
{:else if p?.kind === 'macro'}
  <BigPop no="Macro {p.id}" name={ui.macros.find((m) => m.id === p.id)?.name ?? ''} color={POOL_COLOR.macros} words="Macro {p.id}" look={ui.macros.find((m) => m.id === p.id)?.appearance ?? null} onClose={close}><MacroEditor id={p.id} /></BigPop>
{:else if p?.kind === 'appearance'}
  {#key p.id}<AppearanceEditor id={p.id} onClose={close} />{/key}
{:else if p?.kind === 'group'}
  {@const go = engine.show?.groups.find((x) => x.id === p.id)}
  <BigPop no="Group {p.id}" name={go?.name || `Group ${p.id}`} color={POOL_COLOR.groups} words="Group {p.id}" look={go?.appearance ?? null} cells={go ? groupCells(go.id) : []} onClose={close}><GroupEditor id={p.id} /></BigPop>
{:else if p?.kind === 'matricks-edit'}
  {@const mo = matricks.pool.find((x) => x.id === p.id)}
  <BigPop no="MAtricks {p.id}" name={mo?.name || `MAtricks ${p.id}`} color={POOL_COLOR.matricks} words="MAtricks {p.id}" look={mo?.appearance ?? null} onClose={close}><div class="mxe">{#key p.id}<MatricksEditor id={p.id} onClose={close} />{/key}</div></BigPop>
{:else if p?.kind === 'store'}
  <BigPop size="card" no="Store view" name="View {storeId}" onClose={close} cells={overwriting ? [{ k: 'This view', v: 'Settings', run: () => (screens.popup = { kind: 'view', id: storeId }) }] : []}>
    <form class="vf" onsubmit={(e) => { e.preventDefault(); doStore(); }}>
      <label class="fc"><span>Number</span><input class="m" type="number" min="1" bind:value={storeId} /></label>
      <label class="fc two"><span>Name</span><!-- svelte-ignore a11y_autofocus --><input type="text" bind:value={name} placeholder="View {storeId}" autofocus /></label>
      <p class:warn={overwriting}>{#if storeLocked}View {storeId} is locked and can't be overwritten.{:else}{overwriting ? `View ${storeId} exists and will be overwritten. ` : ''}Stores screen {screens.number} with {screens.screen.windows.length} window{screens.screen.windows.length === 1 ? '' : 's'}{p.button !== undefined ? ` on view button ${screens.number}.${p.button + 1}` : ''}.{/if}</p>
      {#if storeLocked}<button type="button" class="go" onclick={() => screens.lockViews([storeId], false)}>Unlock</button>
      {:else}<button type="submit" class="go on">{overwriting ? 'Overwrite' : 'Store'}</button>{/if}
    </form>
  </BigPop>
{:else if p?.kind === 'view' && vw}
  <BigPop size="card" no="View {vw.id}" name={vw.name || `View ${vw.id}`} onrename={(n) => viewTry(() => screens.label(vw.id, n))} onClose={close}
    cells={[{ k: 'Lock', v: vw.lock ? 'Locked' : 'Off', on: !!vw.lock, run: () => screens.lockViews([vw.id], !vw.lock) }, { k: 'View', v: 'Delete', red: true, off: !!vw.lock, run: () => viewTry(() => { screens.deleteViews([vw.id]); close(); }) }]}>
    <div class="vf">
      <p>{vw.windows.length} window{vw.windows.length === 1 ? '' : 's'} on a {vw.grid.cols} × {vw.grid.rows} grid. {vw.lock ? 'Locked: it can be called, not deleted, moved or stored over.' : ''}</p>
      <button type="button" class="go" disabled={!!vw.lock} onclick={() => viewTry(() => screens.store(vw.id))}>Store this screen here</button>
    </div>
  </BigPop>
{/if}

<style>
  .mxe { flex: 1; min-height: 0; }
  .mxe :global(.top) { display: none; }
  .vf { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 16px 20px 20px; }
  .fc { height: 72px; display: flex; flex-direction: column; justify-content: center; gap: 6px; padding: 0 14px; background: #232323; color: #b8b8b8; font-size: 12.5px; }
  .fc.two { grid-column: span 2; }
  .fc input { width: 100%; height: 34px; border: 0; border-bottom: 1px solid #555; background: none; padding: 0; color: #fff; font: inherit; font-size: 18px; font-weight: 700; }
  .vf p { grid-column: 1 / -1; margin: 10px 0; font-size: 13px; line-height: 1.45; color: #b8b8b8; } .vf p.warn { color: var(--sel); }
  .go { grid-column: 1 / -1; height: 52px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 15px; font-weight: 600; }
  .go.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .go:disabled { opacity: .4; }
  .foot { padding: 10px 20px 16px; font-size: 12px; }
</style>
