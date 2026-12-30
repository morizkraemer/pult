<script lang="ts">
  import { movable } from '../lib/movable';
  import { scrollbar } from '../lib/scrollbar';
  // Pop-ups on top of the screen: Add window, window settings, Store view.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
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
  import Help from './Help.svelte';
  import SequenceSettings from './SequenceSettings.svelte';
  import { picker, PICKER_MODES } from '../lib/pickerState.svelte';
  import { latest } from '../lib/frame';
  import { calc } from '../lib/calc.svelte';
  import { ui } from '../lib/ui.svelte';
  import Icon from './Icon.svelte';
  import { exclusiveSpec } from '../lib/pickSpecs';
  import GroupEditor from './GroupEditor.svelte';
  import BigPop, { type PopCell } from './BigPop.svelte';
  import { matricks } from '../lib/matricksState.svelte';
  import { phaserEdit } from '../lib/phaserEdit.svelte';

  const p = $derived(screens.popup);
  const close = () => (screens.popup = null);
  let veilDown = false;
  // Pop-ups in the shared frame (BigPop), which brings its own shade.
  const framed = $derived(!!p && ['settings', 'executor', 'phaser', 'sequence', 'macro', 'matricks-edit', 'group'].includes(p.kind));
  const ex = $derived(engine.show?.executors.find((x) => x.id === ui.selectedExecutor));
  const exSeq = $derived(ex && typeof ex.assignment === 'object' && 'sequence' in ex.assignment ? engine.show?.sequences.find((q) => q.id === (ex.assignment as { sequence: number }).sequence) : undefined);
  const exCells = $derived<PopCell[]>(ex ? [{ k: 'Fix', v: ex.fixed ? 'On' : 'Off', on: !!ex.fixed, run: () => engine.fire({ cmd: 'edit', op: 'fix_executor', page: ex.page, slot: ex.slot, on: !ex.fixed } as never) },
    { k: 'Executor', v: 'Clear', red: true, run: () => { engine.fire({ cmd: 'edit', op: 'clear_slot', page: ex.page, slot: ex.slot } as never); ui.selectedExecutor = null; } }] : []);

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
  let vName = $state('');
  $effect(() => { if (p?.kind === 'view') vName = screens.views.find((v) => v.id === p.id)?.name ?? ''; });
  function saveName() { if (vw && vName.trim() && vName !== vw.name) screens.label(vw.id, vName.trim()); }
  function viewTry(f: () => void) { try { f(); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; } }

  function doStore() {
    if (p?.kind !== 'store' || storeLocked) return;
    screens.store(Math.max(1, Math.round(storeId)), name || `View ${storeId}`, p.button);
  }
</script>

{#if p && !framed}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <!-- Close only on a press that started on the veil. Window settings open on
       the pool title's pointerup; on touch the browser's click comes after it and
       lands on the fresh veil, which closed the pop-up at once. -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) close(); veilDown = false; }}></div>
{/if}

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
    {#each sections as sec (sec.name)}
      {#if sec.name}<div class="sec">{sec.name}</div>{/if}
      {#each sec.defs as d (d.key)}
        {@const cur = settingValue(win, d)}
        <div class="row"><span class="k">{d.label}{#if d.hint}<small>{d.hint}</small>{/if}</span>
          <div class="opts">
            {#each d.choices(engine.show) as c}
              <button type="button" class="btn" class:on={cur === c.value} onclick={() => screens.setWindowSettings(win.id, { [d.key]: c.value })}>{c.label}</button>
            {/each}
            {#if d.slider}
              {@const sl = d.slider}
              <input type="range" min={sl.min} max={sl.max} step="5" value={Number(cur)} aria-label={d.label} oninput={(e) => slide.push({ id: win.id, set: { [d.key]: +e.currentTarget.value } })} onchange={() => slide.flush()} />
              <button type="button" class="btn num" aria-label="Type {d.label}"
                onclick={(e) => calc.open({ title: d.label, unit: '%', value: Number(cur), min: sl.min, max: sl.max, integer: true, anchor: (e.currentTarget as Element).getBoundingClientRect(),
                  apply: (v) => screens.setWindowSettings(win.id, { [d.key]: Math.min(sl.max, Math.max(sl.min, Math.round(v))) }) })}>{cur} %</button>
            {/if}
            {#if d.number}
              {@const nr = d.number}
              <button type="button" class="btn num" class:on={!d.choices(engine.show).some((c) => c.value === cur)} aria-label="Type {d.label}"
                onclick={(e) => calc.open({ title: d.label, value: Number(cur), min: nr.min, max: nr.max, integer: true, anchor: (e.currentTarget as Element).getBoundingClientRect(),
                  apply: (v) => screens.setWindowSettings(win.id, { [d.key]: Math.min(nr.max, Math.max(nr.min, Math.round(v))) }) })}>{d.choices(engine.show).some((c) => c.value === cur) ? 'Type…' : cur}</button>
            {/if}
          </div>
        </div>
      {/each}
      {#if sec.name === 'Window'}<div class="row"><span class="k">Place</span><span class="m">{win.x + 1},{win.y + 1} · {win.w} × {win.h} cells</span></div>{/if}
    {/each}
    {#if !sections.some((x) => x.name === 'Window')}<div class="row"><span class="k">Place</span><span class="m">{win.x + 1},{win.y + 1} · {win.w} × {win.h} cells</span></div>{/if}
    <div class="foot dim">Settings belong to this window and are stored with the view.</div>
  </BigPop>
{:else if p?.kind === 'executor'}
  <BigPop no={ex ? `Executor ${ex.page}.${ex.slot}` : 'Executor settings'} name={exSeq?.name ?? (ex ? 'Settings' : 'Tap an executor')} color={exSeq ? '#1f6464' : undefined} cells={exCells} onClose={close}><ExecutorConfig onClose={close} /></BigPop>
{:else if p?.kind === 'phaser'}
  <BigPop no="Phaser editor" name={phaserEdit.phaser?.name || 'Programmer'} color="#55407a" onClose={close}><PhaserEditor settings={{ pool: false }} /></BigPop>
{:else if p?.kind === 'matricks'}
  <div use:movable class="pop mx" role="dialog" aria-label="MAtricks">
    <div class="ph">MAtricks<span class="dim">on the selection</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="body"><MatricksWindow /></div>
  </div>
{:else if p?.kind === 'help'}
  <div use:movable class="pop hlp" role="dialog" aria-label="Help">
    <div class="ph">Help<span class="dim">the Pult manual · tap a command to put it on the command line</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="body"><Help autofocus /></div>
  </div>
{:else if p?.kind === 'sequence'}
  {@const q = engine.show?.sequences.find((x) => x.id === p.id)}
  <BigPop size="fit" no="Sequence {p.id}" name={q?.name || `Sequence ${p.id}`} color="#1f6464" words="Sequence {p.id}" look={q?.appearance ?? null} cells={[{ k: 'Exclusive group', v: q?.exclusive_group ? `Group ${q.exclusive_group}` : 'None', dd: () => exclusiveSpec(engine.show, q, (n) => engine.fire({ cmd: 'edit', op: 'update_sequence', id: p.id, exclusive_group: n } as never)) }]} onClose={close}><SequenceSettings id={p.id} bare /></BigPop>
{:else if p?.kind === 'pages'}
  <div use:movable class="pop pg" role="dialog" aria-label="Pages">
    <div class="ph">Pages<span class="dim">tap a page to go there · Label / Delete / Copy first to edit it</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="body"><PagesPool onPicked={close} /></div>
  </div>
{:else if p?.kind === 'color'}
  <div use:movable class="pop cpk" role="dialog" aria-label="Color picker">
    <div class="ph">Color picker
      <span class="cpm">{#each PICKER_MODES as m (m.id)}<button type="button" class="tile c" class:sel={picker.popupMode === m.id} onclick={() => (picker.popupMode = m.id)}>{m.name}</button>{/each}</span>
      <span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="body"><ColorPicker mode={picker.popupMode} /></div>
  </div>
{:else if p?.kind === 'macro'}
  <BigPop no="Macro {p.id}" name={ui.macros.find((m) => m.id === p.id)?.name ?? ''} color="#7a3560" words="Macro {p.id}" look={ui.macros.find((m) => m.id === p.id)?.appearance ?? null} onClose={close}><MacroEditor id={p.id} /></BigPop>
{:else if p?.kind === 'appearance'}
  {#key p.id}<AppearanceEditor id={p.id} onClose={close} />{/key}
{:else if p?.kind === 'group'}
  {@const go = engine.show?.groups.find((x) => x.id === p.id)}
  <BigPop no="Group {p.id}" name={go?.name || `Group ${p.id}`} color="#2b5278" words="Group {p.id}" look={go?.appearance ?? null} onClose={close}><GroupEditor id={p.id} /></BigPop>
{:else if p?.kind === 'matricks-edit'}
  {@const mo = matricks.pool.find((x) => x.id === p.id)}
  <BigPop no="MAtricks {p.id}" name={mo?.name || `MAtricks ${p.id}`} color="#6a5a2c" words="MAtricks {p.id}" look={mo?.appearance ?? null} onClose={close}><div class="mxe">{#key p.id}<MatricksEditor id={p.id} onClose={close} />{/key}</div></BigPop>
{:else if p?.kind === 'store'}
  <form use:movable class="pop store" aria-label="Store view" onsubmit={(e) => { e.preventDefault(); doStore(); }}>
    <div class="ph">Store view<span style="flex:1"></span>
      {#if overwriting}<button type="button" class="btn" onclick={() => (screens.popup = { kind: 'view', id: storeId })}>View {storeId} settings</button>{/if}
      <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <label class="row"><span class="k">View number</span><input class="m num" type="number" min="1" bind:value={storeId} /></label>
    <label class="row"><span class="k">Name</span><!-- svelte-ignore a11y_autofocus --><input type="text" bind:value={name} placeholder="View {storeId}" autofocus /></label>
    <div class="row"><span class="k">From</span><span>Screen {screens.number}, {screens.screen.windows.length} window{screens.screen.windows.length === 1 ? '' : 's'}</span></div>
    {#if p.button !== undefined}<div class="row"><span class="k">View button</span><span class="m">{screens.number}.{p.button + 1}</span></div>{/if}
    {#if storeLocked}<div class="row warn"><span class="k"><Icon n="lock" /></span><span>View {storeId} is locked and can't be overwritten.</span><button type="button" class="btn" onclick={() => screens.lockViews([storeId], false)}>Unlock</button></div>
    {:else if overwriting}<div class="row warn"><span class="k"></span><span>View {storeId} exists and will be overwritten.</span></div>{/if}
    <div class="acts"><button type="button" class="btn" onclick={close}>Cancel</button><button type="submit" class="btn on" disabled={storeLocked}>{overwriting ? 'Overwrite' : 'Store'}</button></div>
  </form>
{:else if p?.kind === 'view' && vw}
  <div use:movable class="pop store" role="dialog" aria-label="View settings">
    <div class="ph">View {vw.id} settings<span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <label class="row"><span class="k">Name</span><input type="text" bind:value={vName} placeholder="View {vw.id}" onchange={saveName} onkeydown={(e) => { if (e.key === 'Enter') saveName(); }} /></label>
    <div class="row"><span class="k">Lock<small>MA3 Lock: no Delete, Store over it or Move. Delete + tap on its view button just switches to it.</small></span>
      <div class="opts">
        <button type="button" class="btn" class:on={!vw.lock} onclick={() => screens.lockViews([vw.id], false)}>Unlocked</button>
        <button type="button" class="btn" class:on={!!vw.lock} onclick={() => screens.lockViews([vw.id], true)}><Icon n="lock" /> Locked</button>
      </div></div>
    <div class="row"><span class="k">Windows</span><span>{vw.windows.length} on a {vw.grid.cols} × {vw.grid.rows} grid</span></div>
    <div class="acts">
      <button type="button" class="btn red" disabled={!!vw.lock} title={vw.lock ? 'Unlock it first' : ''} onclick={() => viewTry(() => { screens.deleteViews([vw.id]); close(); })}>Delete view</button>
      <span style="flex:1"></span>
      <button type="button" class="btn" disabled={!!vw.lock} title={vw.lock ? 'Unlock it first' : ''} onclick={() => viewTry(() => screens.store(vw.id))}>Store this screen here</button>
      <button type="button" class="btn on" onclick={close}>Done</button>
    </div>
  </div>
{/if}

<style>
  .mxe { flex: 1; min-height: 0; }
  .mxe :global(.top) { display: none; }
  .veil { position: fixed; inset: 0; z-index: 20; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 21; left: 50%; top: 12%; transform: translateX(-50%); width: min(720px, 94vw); max-height: 80vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .pop.store { width: min(520px, 94vw); }
  .pop.cpk { width: min(760px, 94vw); height: min(440px, 72vh); max-height: none; overflow: hidden; }
  .pop.cpk .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .cpm { display: flex; gap: 2px; margin-left: 12px; }
  .cpm .tile { padding: 0 10px; height: 24px; min-height: 0; font-size: 12px; }
  .pop.mx { width: min(560px, 94vw); height: min(560px, 80vh); max-height: none; overflow: hidden; }
  .pop.pg { width: min(760px, 94vw); height: min(420px, 70vh); max-height: none; overflow: hidden; }
  .pop.pg .body { flex: 1; min-height: 0; }
  .pop.hlp { width: min(1000px, 96vw); height: min(680px, 82vh); max-height: none; overflow: hidden; }
  .pop.hlp .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .pop.mx .body { flex: 1; min-height: 0; overflow: auto; }
  .ph { position: sticky; top: 0; z-index: 2; height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .row .btn { height: 40px; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  @media (max-width: 480px) { .ph { gap: 4px; } .ph .btn { flex: none; padding: 0 8px; } }
  .ph .btn:disabled { opacity: .35; cursor: default; }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  .row { display: flex; align-items: center; gap: 10px; min-height: 48px; border-bottom: 1px solid #242424; padding: 4px 12px; }
  .row .k { width: 210px; flex: none; color: #d0d0d0; }
  .row .k small { display: block; margin-top: 2px; font-size: 11px; line-height: 1.25; color: var(--dim); }
  .sec { padding: 14px 12px 4px; font-size: 11px; letter-spacing: .08em; text-transform: uppercase; color: var(--dim); border-bottom: 1px solid #242424; }
  .row.warn { color: var(--sel); }
  .opts input[type=range] { width: 190px; height: 40px; accent-color: var(--sel); }
  .opts { display: flex; flex-wrap: wrap; gap: 4px; }
  input { height: 36px; flex: 1; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; font-size: 13px; user-select: text; }
  input.num { flex: none; width: 100px; }
  .acts { display: flex; gap: 6px; justify-content: flex-end; padding: 10px 12px; }
  .acts .btn { height: 44px; }
  .acts .btn:disabled { opacity: .35; cursor: default; }
  .foot { padding: 8px 12px; font-size: 11px; }
</style>
