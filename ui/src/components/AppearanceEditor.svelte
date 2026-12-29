<script lang="ts">
  import { movable } from '../lib/movable';
  // MA3 Appearance editor (Edit Appearance n, or tap an empty Appearances pool
  // slot): name, image, image mode, then two colour sections, image colour and
  // background. Every change is stored at once; Revert goes back to how it was
  // when the editor opened. An empty slot becomes an appearance at the first change.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { IMAGE_MODES, SYMBOLS, SYMBOL_GROUPS, type SymbolGroup, joinColor, splitColor, symbolOf, symbolUrl, type Appearance, type Mirror } from '../lib/appearance';
  import Look from './Look.svelte';
  import Icon from './Icon.svelte';

  let { id, onClose }: { id: number; onClose: () => void } = $props();

  const stored = $derived(engine.show?.appearances?.find((a) => a.id === id));
  // svelte-ignore state_referenced_locally
  const opened: Appearance | undefined = stored ? structuredClone($state.snapshot(stored)) as Appearance : undefined;
  // svelte-ignore state_referenced_locally
  let a = $state<Appearance>(opened ? structuredClone(opened) : { id, name: '' });
  let side = $state<'image' | 'back' | 'symbols'>('back');

  async function put(next: Appearance) {
    a = next;
    try { await engine.send({ cmd: 'edit', op: 'put_appearance', appearance: next } as never); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  const set = (f: Partial<Appearance>) => put({ ...a, ...f });
  async function revert() {
    if (opened) await put(structuredClone(opened));
    else if (stored) { await engine.send({ cmd: 'edit', op: 'delete_appearances', ids: [id] } as never); a = { id, name: '' }; }
  }

  // The colour being edited: background or image tint.
  const key = $derived(side === 'image' ? 'image_color' : 'color');
  const cur = $derived(splitColor(side === 'image' ? (a.image_color ?? '#ffffffff') : a.color, side === 'image' ? 1 : 0));
  const rgb = $derived([1, 3, 5].map((i) => parseInt(cur.hex.slice(i, i + 2), 16)));
  const setColor = (hex: string, alpha = cur.a) => set({ [key]: joinColor(hex, side === 'back' && cur.a === 0 && alpha === 0 ? 1 : alpha) } as Partial<Appearance>);
  const setChan = (i: number, v: number) => { const c = [...rgb]; c[i] = v; setColor('#' + c.map((x) => x.toString(16).padStart(2, '0')).join(''), cur.a); };
  const SWATCHES = ['#ffffff', '#c8c8c8', '#808080', '#404040', '#000000', '#ff2020', '#ff7a00', '#ffc400', '#d8ff00', '#30d040', '#00c8a0', '#00c8ff', '#2060ff', '#6a30ff', '#c040ff', '#ff3aa0',
    '#7a1010', '#7a3a00', '#6a5200', '#1d5a24', '#0a5a5a', '#0a3a6a', '#2a1a6a', '#5a1a4a', '#ffd8a0', '#ffe8c8', '#d8ecff', '#a0c8ff'];
  const MIRRORS: Mirror[] = ['none', 'horizontal', 'vertical', 'both'];
  const sym = $derived(symbolOf(a.image));
  let symGroup = $state<SymbolGroup | 'All'>('Fixtures');
  let symFind = $state('');
  const symList = $derived.by(() => {
    const q = symFind.trim().toLowerCase();
    return SYMBOLS.filter((s) => (q ? s.name.toLowerCase().includes(q) || s.group.toLowerCase().includes(q) : symGroup === 'All' || s.group === symGroup));
  });
  function openSymbols() {
    if (side === 'symbols') { side = 'image'; return; }
    if (sym) symGroup = sym.group;
    side = 'symbols';
  }
  let naming = $state(false);
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };
</script>

<div use:movable class="pop ap" role="dialog" aria-label="Appearance editor">
  <div class="ph">Appearance editor<span class="dim">{id} {a.name} · Edit Appearance {id}</span><span style="flex:1"></span>
    <button type="button" class="btn" onclick={revert} disabled={!stored}>Revert</button>
    <button type="button" class="btn" onclick={onClose} aria-label="Close"><Icon n="close" /></button></div>
  <div class="body">
    <div class="left">
      <div class="prev">
        <!-- On an object the tile keeps the object's own name (MA3); the appearance name only labels it in the Appearances pool. -->
        <div class="pt big" title="How it looks on a group, preset, cue or layout element"><Look look={a} inset={3} below={14} /><span class="n">G 1</span><span class="l dim">Object name</span></div>
        <div class="pts">
          <div class="pt" title="Its tile in the Appearances pool"><Look look={a} inset={3} below={14} /><span class="n">{id}</span><span class="l">{a.name || 'Name'}</span></div>
          <div class="pt sel"><Look look={a} inset={3} below={14} /><span class="n">{id}</span><span class="l">Selected</span></div>
          <div class="pt run"><Look look={a} inset={3} below={14} /><span class="n">{id}</span><span class="l">Running</span></div>
        </div>
      </div>
      <div class="fields">
        {#if naming}
          <label class="f on"><span class="k">Name</span><input use:focus value={a.name} onkeydown={(e) => { if (e.key === 'Enter') { naming = false; set({ name: e.currentTarget.value }); } if (e.key === 'Escape') naming = false; }}
            onblur={(e) => { if (naming) { naming = false; if (e.currentTarget.value !== a.name) set({ name: e.currentTarget.value }); } }} /></label>
        {:else}
          <button type="button" class="f" onclick={() => (naming = true)}><span class="k">Name</span><span class="v">{a.name || '—'}</span><span class="dim hint" style="margin-left:auto">in the Appearances pool; objects keep their own name</span></button>
        {/if}
        <button type="button" class="f" class:on={side === 'symbols'} onclick={openSymbols}><span class="k">Image</span>
          <span class="v">{#if sym}<i class="sym" style="mask-image:{symbolUrl(sym.svg)};-webkit-mask-image:{symbolUrl(sym.svg)}"></i>{sym.name}{:else}None{/if}</span></button>
        <div class="f row"><span class="k">Image mode</span>
          <span class="seg">{#each IMAGE_MODES as m (m.mode)}<button type="button" class:on={(a.image_mode ?? 'bar') === m.mode} onclick={() => set({ image_mode: m.mode })}>{m.label}</button>{/each}</span></div>
        <div class="f row"><span class="k">Rotation</span>
          <span class="seg">{#each [0, 90, 180, 270] as r (r)}<button type="button" class:on={(a.rotation ?? 0) === r} onclick={() => set({ rotation: r })}>{r}°</button>{/each}</span></div>
        <div class="f row"><span class="k">Mirror</span>
          <span class="seg">{#each MIRRORS as m (m)}<button type="button" class:on={(a.mirror ?? 'none') === m} onclick={() => set({ mirror: m })}>{m === 'none' ? 'Off' : m === 'horizontal' ? 'Horiz.' : m === 'vertical' ? 'Vert.' : 'Both'}</button>{/each}</span></div>
      </div>
    </div>
    <div class="right">
      <div class="tabs">
        <button type="button" class="tab" class:on={side === 'back'} onclick={() => (side = 'back')}>Background</button>
        <button type="button" class="tab" class:on={side === 'image' || side === 'symbols'} onclick={() => (side = 'image')}>Image</button>
      </div>
      {#if side === 'symbols'}
        <div class="sgroups">
          {#each ['All', ...SYMBOL_GROUPS] as g (g)}<button type="button" class="sg" class:on={!symFind && symGroup === g} onclick={() => { symGroup = g as SymbolGroup | 'All'; symFind = ''; }}>{g}</button>{/each}
          <input class="sfind" placeholder="Find…" bind:value={symFind} />
        </div>
        <div class="syms">
          <button type="button" class="sy" class:on={!a.image} onclick={() => { set({ image: null }); side = 'image'; }}><span class="none">None</span></button>
          {#each symList as s (s.key)}
            <button type="button" class="sy" class:on={a.image === `symbol:${s.key}`} title={s.name} onclick={() => { set({ image: `symbol:${s.key}` }); side = 'image'; }}>
              <i style="mask-image:{symbolUrl(s.svg)};-webkit-mask-image:{symbolUrl(s.svg)}"></i><span>{s.name}</span></button>
          {/each}
        </div>
      {:else}
        <div class="col">
          {#if side === 'image' && !a.image}
            <p class="dim hint">No image yet: tap <b>Image</b> on the left to pick a symbol. Its colour is set here (white areas take the colour, black stays black).</p>
          {/if}
          <div class="sw">{#each SWATCHES as c (c)}<button type="button" style="background:{c}" class:on={cur.hex === c && cur.a > 0} aria-label={c} onclick={() => setColor(c, cur.a || 1)}></button>{/each}</div>
          {#each ['R', 'G', 'B'] as ch, i (ch)}
            <label class="fd"><span class="k">{ch}</span><input type="range" min="0" max="255" value={rgb[i]} oninput={(e) => setChan(i, +e.currentTarget.value)} style="--c:{['#e04040', '#40c040', '#4070ff'][i]}" /><span class="v">{Math.round(rgb[i] / 2.55)}%</span></label>
          {/each}
          <label class="fd"><span class="k">Alpha</span><input type="range" min="0" max="100" value={Math.round(cur.a * 100)} oninput={(e) => setColor(cur.hex, +e.currentTarget.value / 100)} style="--c:#bbb" /><span class="v">{Math.round(cur.a * 100)}%</span></label>
          <label class="fd"><span class="k">Hex</span><input class="hex" value={cur.hex.slice(1).toUpperCase()} maxlength="6"
            onchange={(e) => { const v = e.currentTarget.value.trim().replace('#', ''); if (/^[0-9a-f]{6}$/i.test(v)) setColor('#' + v.toLowerCase(), cur.a || 1); }} />
            {#if side === 'back'}<button type="button" class="btn sm" onclick={() => set({ color: null })}>Transparent</button>{/if}</label>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .pop { position: fixed; z-index: 21; left: 50%; top: 10%; transform: translateX(-50%); width: min(820px, 96vw); height: min(500px, 84vh);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { position: sticky; top: 0; z-index: 2; height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .btn:disabled { opacity: .4; }
  .btn.sm { height: 30px; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr); }
  .left { padding: 12px; border-right: 1px solid #2a2a2a; display: flex; flex-direction: column; gap: 10px; overflow: auto; }
  .right { display: flex; flex-direction: column; min-height: 0; }
  .prev { display: flex; gap: 8px; align-items: stretch; }
  .pt { position: relative; width: 66px; height: 46px; background: #363636; color: #fff; padding: 4px 5px; display: flex; flex-direction: column; justify-content: space-between; overflow: hidden; }
  .pt.big { width: 150px; height: 104px; }
  .pts { display: flex; flex-direction: column; gap: 2px; }
  .pts .pt { height: 33px; width: 96px; }
  .pt .n, .pt .l { position: relative; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .pt .n { font: 9px var(--mono); color: rgba(255, 255, 255, .8); }
  .pt .l { font-size: 11px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pt.big .l { font-size: 13px; }
  .pt.sel { box-shadow: inset 0 0 0 2px var(--sel); } .pt.sel .l, .pt.sel .n { color: var(--sel); }
  .pt.run { box-shadow: inset 0 0 0 2px var(--run); } .pt.run .l, .pt.run .n { color: var(--run); }
  .fields { display: flex; flex-direction: column; gap: 3px; }
  .f { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 10px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); text-align: left; font: inherit; }
  .f.on { border-color: var(--sel-line); background: var(--sel-bg); }
  .f .k { width: 82px; flex: none; color: #a8a8a8; }
  .f .v { color: var(--bright); font-size: 13px; display: flex; align-items: center; gap: 8px; }
  .f input { flex: 1; height: 30px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; }
  .sym { width: 20px; height: 20px; background: #fff; mask-size: contain; -webkit-mask-size: contain; mask-repeat: no-repeat; -webkit-mask-repeat: no-repeat; }
  .seg { display: flex; flex: 1; gap: 2px; }
  .seg button { flex: 1; height: 34px; background: #1f1f1f; border: 1px solid #333; color: #bdbdbd; font: inherit; font-size: 11px; padding: 0 2px; }
  .seg button.on { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .tabs { display: flex; border-bottom: 1px solid #333; padding: 0 6px; flex: none; }
  .tab { height: 38px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 14px; font: inherit; font-size: 12px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .col { padding: 12px; display: flex; flex-direction: column; gap: 8px; overflow: auto; }
  .hint { margin: 0; font-size: 11px; line-height: 1.4; }
  .sw { display: grid; grid-template-columns: repeat(8, minmax(0, 1fr)); gap: 3px; }
  .sw button { height: 28px; border: 1px solid #333; padding: 0; }
  .sw button.on { outline: 2px solid var(--sel); outline-offset: -2px; }
  .fd { display: flex; align-items: center; gap: 10px; height: 36px; }
  .fd .k { width: 40px; color: #a8a8a8; }
  .fd .v { width: 40px; text-align: right; font: 11px var(--mono); color: #bdbdbd; }
  .fd input[type='range'] { flex: 1; accent-color: var(--c); height: 28px; }
  .fd .hex { width: 90px; height: 30px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: 12px var(--mono); text-transform: uppercase; }
  .sgroups { display: flex; flex-wrap: wrap; gap: 3px; padding: 8px 8px 0; align-items: center; }
  .sg { height: 30px; padding: 0 10px; background: #262626; border: 1px solid #333; color: #bdbdbd; font: inherit; font-size: 12px; }
  .sg.on { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .sfind { height: 30px; flex: 1; min-width: 80px; background: #1b1b1b; border: 1px solid #333; color: #e8e8e8; padding: 0 8px; font: inherit; font-size: 12px; }
  .syms { flex: 1; min-height: 0; overflow: auto; padding: 8px; display: grid; grid-template-columns: repeat(auto-fill, minmax(64px, 1fr)); gap: 3px; align-content: start; }
  .sy { height: 58px; background: #262626; border: 1px solid #333; color: #bdbdbd; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; padding: 4px 2px; font: inherit; font-size: 10px; }
  .sy i { width: 24px; height: 24px; background: #e8e8e8; mask-size: contain; -webkit-mask-size: contain; mask-repeat: no-repeat; -webkit-mask-repeat: no-repeat; }
  .sy.on { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .sy.on i { background: var(--sel); }
  .sy .none { color: var(--dim); }
</style>
