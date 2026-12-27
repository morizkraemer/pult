<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Pop-ups on top of the screen: Add window, window settings, Store view.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { placeResized, type WindowSettings } from '../lib/layout';
  import { COMMON_SETTINGS, PICKER, PICK_TABS, pickAll, pickLabel, settingValue, windowDef, type PickEntry, type PickTab } from '../windows/registry';
  import type { WindowType } from '../lib/layout';
  import { PRESET_POOLS } from '../lib/types';
  import ExecutorConfig from './ExecutorConfig.svelte';
  import MacroEditor from './MacroEditor.svelte';
  import AppearanceEditor from './AppearanceEditor.svelte';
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

  const p = $derived(screens.popup);
  const close = () => (screens.popup = null);
  let veilDown = false;

  // ---- Add window (tabs and sections as on MA3, see PICKER)
  let tab = $state<PickTab>('Common');
  let find = $state('');
  type Item = { label: string; note: string; pult: boolean; add: () => void };
  const items = $derived.by<{ name?: string; items: Item[] }[]>(() => {
    if (p?.kind !== 'add') return [];
    const rect = p.rect;
    // A window drawn smaller than its minimum grows to it where there is room
    // (a 3 × 2 phaser editor is unusable); the drawn size is the floor.
    const add = (type: WindowType, settings?: WindowSettings) => () => {
      const min = windowDef(type)?.min ?? { w: 1, h: 1 };
      const s = screens.screen;
      const r = rect.w >= min.w && rect.h >= min.h && rect.w * rect.h >= (min.cells ?? 1) ? rect
        : placeResized(rect, Math.max(rect.w, min.w), Math.max(rect.h, min.h), s.grid, s.windows, { w: rect.w, h: rect.h, cells: min.cells });
      screens.addWindow(type, r, settings);
    };
    const item = (e: PickEntry): Item => ({ label: pickLabel(e), note: e.ma3 ?? (e.pult ? 'Pult' : ''), pult: !!e.pult, add: add(e.type, e.settings) });
    if (tab === 'All') {
      const q = find.trim().toLowerCase();
      return [{ items: pickAll().filter((e) => !q || pickLabel(e).toLowerCase().includes(q) || (e.ma3 ?? '').toLowerCase().includes(q)).map(item) }];
    }
    return PICKER[tab].map((sec) => ({ name: sec.name, items: sec.items.map(item) }));
  });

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

{#if p}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <!-- Close only on a press that started on the veil. Window settings open on
       the pool title's pointerup; on touch the browser's click comes after it and
       lands on the fresh veil, which closed the pop-up at once. -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) close(); veilDown = false; }}></div>
{/if}

{#if p?.kind === 'add'}
  <!-- Beside the drawn rectangle, not over it: on the side with more free columns. -->
  {@const g = screens.screen.grid}
  <div class="pop add" class:right={p.rect.x < g.cols - p.rect.x - p.rect.w} class:left={p.rect.x > g.cols - p.rect.x - p.rect.w} role="dialog" aria-label="Add window">
    <div class="ph">Add window <span class="dim">at {p.rect.x + 1},{p.rect.y + 1} · {p.rect.w} × {p.rect.h} cells</span><span style="flex:1"></span>
      <button type="button" class="btn red" onclick={() => screens.clearScreen()}>Clear screen</button>
      <button type="button" class="btn" onclick={() => { screens.popup = null; screens.menu = 'display'; }}>Configure display</button>
      <button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="tabs">{#each PICK_TABS as t}<button type="button" class="tab" class:on={tab === t} onclick={() => (tab = t)}>{t}</button>{/each}
      {#if tab === 'All'}<span style="flex:1"></span><input class="find" placeholder="Filter" bind:value={find} aria-label="Filter windows" />{/if}</div>
    <div class="items-wrap" use:scrollbar>
      {#each items as sec}
        {#if sec.name}<div class="sec">{sec.name}</div>{/if}
        <div class="items">
          {#each sec.items as it}<button type="button" class="tile" class:pult={it.pult} onclick={it.add}><span class="n">{it.note}</span><span class="l">{it.label}</span></button>{/each}
        </div>
      {/each}
    </div>
    <div class="foot dim">Backup, Patch, Output configuration, Input mapping, Network and Configure display are in the Menu, not windows.</div>
  </div>
{:else if p?.kind === 'settings' && win}
  {@const beside = def?.panel || def?.settings?.some((d) => d.slider) ? screens.screen.grid.cols - win.x - win.w - win.x : null}
  <!-- A window with a panel or sliders is seen changing: the pop-up opens beside it. -->
  <div class="pop" class:right={beside !== null && beside > 0} class:left={beside !== null && beside <= 0} role="dialog" aria-label="Window settings">
    <div class="ph">Settings · {def?.title?.(win, engine.show) ?? def?.name ?? win.type}<span style="flex:1"></span>
      <button type="button" class="btn red" onclick={() => screens.deleteWindow(win.id)}>Delete window</button>
      <button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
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
  </div>
{:else if p?.kind === 'executor'}
  <div class="pop ex" role="dialog" aria-label="Executor settings">
    <ExecutorConfig onClose={close} />
  </div>
{:else if p?.kind === 'phaser'}
  <div class="pop big" role="dialog" aria-label="Phaser editor">
    <div class="ph">Phaser editor<span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body" use:scrollbar><PhaserEditor settings={{ pool: false }} /></div>
  </div>
{:else if p?.kind === 'matricks'}
  <div class="pop mx" role="dialog" aria-label="MAtricks">
    <div class="ph">MAtricks<span class="dim">on the selection</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body"><MatricksWindow /></div>
  </div>
{:else if p?.kind === 'help'}
  <div class="pop hlp" role="dialog" aria-label="Help">
    <div class="ph">Help<span class="dim">the Pult manual · tap a command to put it on the command line</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body"><Help autofocus /></div>
  </div>
{:else if p?.kind === 'sequence'}
  {@const q = engine.show?.sequences.find((x) => x.id === p.id)}
  <div class="pop sq" role="dialog" aria-label="Sequence settings">
    <div class="ph">Sequence settings<span class="dim">{p.id} {q?.name ?? ''} · Edit Sequence {p.id}</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body"><SequenceSettings id={p.id} /></div>
  </div>
{:else if p?.kind === 'pages'}
  <div class="pop pg" role="dialog" aria-label="Pages">
    <div class="ph">Pages<span class="dim">tap a page to go there · Label / Delete / Copy first to edit it</span><span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body"><PagesPool onPicked={close} /></div>
  </div>
{:else if p?.kind === 'color'}
  <div class="pop cpk" role="dialog" aria-label="Color picker">
    <div class="ph">Color picker
      <span class="cpm">{#each PICKER_MODES as m (m.id)}<button type="button" class="tile c" class:sel={picker.popupMode === m.id} onclick={() => (picker.popupMode = m.id)}>{m.name}</button>{/each}</span>
      <span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <div class="body"><ColorPicker mode={picker.popupMode} /></div>
  </div>
{:else if p?.kind === 'macro'}
  <MacroEditor id={p.id} />
{:else if p?.kind === 'appearance'}
  {#key p.id}<AppearanceEditor id={p.id} onClose={close} />{/key}
{:else if p?.kind === 'store'}
  <form class="pop store" aria-label="Store view" onsubmit={(e) => { e.preventDefault(); doStore(); }}>
    <div class="ph">Store view<span style="flex:1"></span>
      {#if overwriting}<button type="button" class="btn" onclick={() => (screens.popup = { kind: 'view', id: storeId })}>View {storeId} settings</button>{/if}
      <button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <label class="row"><span class="k">View number</span><input class="m num" type="number" min="1" bind:value={storeId} /></label>
    <label class="row"><span class="k">Name</span><!-- svelte-ignore a11y_autofocus --><input type="text" bind:value={name} placeholder="View {storeId}" autofocus /></label>
    <div class="row"><span class="k">From</span><span>Screen {screens.number}, {screens.screen.windows.length} window{screens.screen.windows.length === 1 ? '' : 's'}</span></div>
    {#if p.button !== undefined}<div class="row"><span class="k">View button</span><span class="m">{screens.number}.{p.button + 1}</span></div>{/if}
    {#if storeLocked}<div class="row warn"><span class="k">🔒</span><span>View {storeId} is locked and can't be overwritten.</span><button type="button" class="btn" onclick={() => screens.lockViews([storeId], false)}>Unlock</button></div>
    {:else if overwriting}<div class="row warn"><span class="k"></span><span>View {storeId} exists and will be overwritten.</span></div>{/if}
    <div class="acts"><button type="button" class="btn" onclick={close}>Cancel</button><button type="submit" class="btn on" disabled={storeLocked}>{overwriting ? 'Overwrite' : 'Store'}</button></div>
  </form>
{:else if p?.kind === 'view' && vw}
  <div class="pop store" role="dialog" aria-label="View settings">
    <div class="ph">View {vw.id} settings<span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close">✕</button></div>
    <label class="row"><span class="k">Name</span><input type="text" bind:value={vName} placeholder="View {vw.id}" onchange={saveName} onkeydown={(e) => { if (e.key === 'Enter') saveName(); }} /></label>
    <div class="row"><span class="k">Lock<small>MA3 Lock: no Delete, Store over it or Move. Delete + tap on its view button just switches to it.</small></span>
      <div class="opts">
        <button type="button" class="btn" class:on={!vw.lock} onclick={() => screens.lockViews([vw.id], false)}>Unlocked</button>
        <button type="button" class="btn" class:on={!!vw.lock} onclick={() => screens.lockViews([vw.id], true)}>🔒 Locked</button>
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
  .veil { position: fixed; inset: 0; z-index: 20; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 21; left: 50%; top: 12%; transform: translateX(-50%); width: min(720px, 94vw); max-height: 80vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  /* One fixed size: switching tabs never resizes it. */
  .pop.add { height: min(560px, 80vh); max-height: none; overflow: hidden; }
  .pop.right { left: auto; right: 1%; transform: none; }
  .pop.left { left: 1%; transform: none; }
  .pop.store { width: min(520px, 94vw); }
  /* One fixed size: opening a key list or a master grid never resizes it. */
  .pop.ex { width: min(820px, 96vw); height: min(560px, 88vh); max-height: none; overflow: hidden; }
  .pop.big { width: min(1180px, 96vw); height: min(720px, 84vh); max-height: none; overflow: hidden; top: 6%; }
  .pop.big .body { flex: 1; min-height: 0; }
  .pop.cpk { width: min(760px, 94vw); height: min(440px, 72vh); max-height: none; overflow: hidden; }
  .pop.cpk .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .cpm { display: flex; gap: 2px; margin-left: 12px; }
  .cpm .tile { padding: 0 10px; height: 24px; min-height: 0; font-size: 12px; }
  .pop.mx { width: min(560px, 94vw); height: min(560px, 80vh); max-height: none; overflow: hidden; }
  .pop.sq { width: min(620px, 94vw); }
  .pop.pg { width: min(760px, 94vw); height: min(420px, 70vh); max-height: none; overflow: hidden; }
  .pop.pg .body { flex: 1; min-height: 0; }
  .pop.hlp { width: min(1000px, 96vw); height: min(680px, 82vh); max-height: none; overflow: hidden; }
  .pop.hlp .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .pop.mx .body { flex: 1; min-height: 0; overflow: auto; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .row .btn { height: 40px; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  .tabs { display: flex; border-bottom: 1px solid #333; padding: 0 6px; }
  .tab { height: 38px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 12px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .items { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 4px; padding: 8px; }
  .items .tile { height: 56px; }
  .items .tile.pult .n { color: #7d8fa8; }
  .items-wrap { flex: 1; min-height: 0; overflow: auto; }
  .items-wrap .sec { padding: 10px 12px 0; border-bottom: 0; }
  .tabs input.find { flex: none; width: 160px; height: 30px; align-self: center; }
  .items-wrap .items + .sec { padding-top: 6px; }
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
