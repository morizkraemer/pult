<script lang="ts">
  // MA3 Appearance editor (Edit Appearance n, or tap an empty Appearances pool
  // slot): name, image, image mode, then two colour sections, image colour and
  // background. Every change is stored at once; Revert goes back to how it was
  // when the editor opened. An empty slot becomes an appearance at the first change.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { IMAGE_MODES, SYMBOLS, SYMBOL_GROUPS, type SymbolGroup, joinColor, splitColor, symbolOf, symbolUrl, type Appearance, type Mirror } from '../lib/appearance';
  import { POOL_COLOR } from '../lib/poolColors';
  import type { PickSpec } from './PickDropdown.svelte';
  import BigPop, { type PopCell } from './BigPop.svelte';
  import Look from './Look.svelte';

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
    if (sym) symGroup = sym.group;
    side = 'symbols';
  }
  const pick = <T,>(title: string, all: { id: T; name: string }[], now: T, to: (v: T) => void): PickSpec => ({ title, numbers: false,
    choices: all.map((x, i) => ({ words: String(i), no: '', name: x.name, on: x.id === now })), onpick: (w) => w != null && to(all[Number(w)].id) });
  const modes = IMAGE_MODES.map((m) => ({ id: m.mode, name: m.label }));
  const MIRROR_NAME: Record<Mirror, string> = { none: 'Off', horizontal: 'Horizontal', vertical: 'Vertical', both: 'Both' };
  const cells = $derived<PopCell[]>([
    { k: 'Image mode', v: modes.find((m) => m.id === (a.image_mode ?? 'bar'))?.name ?? '', dd: () => pick('Image mode', modes, a.image_mode ?? 'bar', (v) => void set({ image_mode: v })) },
    { k: 'Rotation', v: `${a.rotation ?? 0}°`, dd: () => pick('Rotation', [0, 90, 180, 270].map((r) => ({ id: r, name: `${r}°` })), a.rotation ?? 0, (v) => void set({ rotation: v })) },
    { k: 'Mirror', v: MIRROR_NAME[a.mirror ?? 'none'], dd: () => pick('Mirror', MIRRORS.map((m) => ({ id: m, name: MIRROR_NAME[m] })), a.mirror ?? 'none', (v) => void set({ mirror: v })) },
    { k: 'All changes', v: 'Revert', off: !stored, run: () => void revert() }]);
</script>

<BigPop no="Appearance {id}" name={a.name || `Appearance ${id}`} color={POOL_COLOR.appearances} {cells} onrename={(name) => void set({ name })} {onClose}>
  <div class="body">
    <section class="left">
      <h3>Preview</h3>
      <!-- On an object the tile keeps the object's own name (MA3); the appearance name only labels it in the Appearances pool. -->
      <div class="prev">
        <figure><div class="pt big"><Look look={a} inset={3} below={14} /><span class="n">1</span><span class="l">Name</span></div><figcaption>On a group, preset or cue</figcaption></figure>
        <figure><div class="pt"><Look look={a} inset={3} below={14} /><span class="n">{id}</span><span class="l">{a.name || 'Name'}</span></div><figcaption>In its pool</figcaption></figure>
        <figure><div class="pt sel"><Look look={a} inset={3} below={14} /><span class="n">1</span><span class="l">Name</span></div><figcaption>Selected</figcaption></figure>
        <figure><div class="pt run"><Look look={a} inset={3} below={14} /><span class="n">1</span><span class="l">Name</span></div><figcaption>Running</figcaption></figure>
      </div>
    </section>
    <section class="right">
      <h3><button type="button" class:on={side === 'back'} onclick={() => (side = 'back')}>Background</button>
        <button type="button" class:on={side === 'symbols'} onclick={openSymbols}>Image</button>
        <button type="button" class:on={side === 'image'} disabled={!a.image} onclick={() => (side = 'image')}>Image colour</button></h3>
      {#if side === 'symbols'}
        <div class="sgroups">
          {#each ['All', ...SYMBOL_GROUPS] as g (g)}<button type="button" class="sg" class:on={!symFind && symGroup === g} onclick={() => { symGroup = g as SymbolGroup | 'All'; symFind = ''; }}>{g}</button>{/each}
          <input class="sfind" placeholder="Find…" bind:value={symFind} />
        </div>
        <div class="syms">
          <button type="button" class="sy" class:on={!a.image} onclick={() => set({ image: null })}><span class="none">None</span></button>
          {#each symList as s (s.key)}
            <button type="button" class="sy" class:on={a.image === `symbol:${s.key}`} title={s.name} onclick={() => set({ image: `symbol:${s.key}` })}>
              <i style="mask-image:{symbolUrl(s.svg)};-webkit-mask-image:{symbolUrl(s.svg)}"></i><span>{s.name}</span></button>
          {/each}
        </div>
      {:else}
        <div class="col">
          <div class="sw">{#each SWATCHES as c (c)}<button type="button" style="background:{c}" class:on={cur.hex === c && cur.a > 0} aria-label={c} onclick={() => setColor(c, cur.a || 1)}></button>{/each}</div>
          {#each ['R', 'G', 'B'] as ch, i (ch)}
            <label class="fd"><span class="k">{ch}</span><input type="range" min="0" max="255" value={rgb[i]} oninput={(e) => setChan(i, +e.currentTarget.value)} style="--c:{['#e04040', '#40c040', '#4070ff'][i]}" /><span class="v">{Math.round(rgb[i] / 2.55)}%</span></label>
          {/each}
          <label class="fd"><span class="k">Alpha</span><input type="range" min="0" max="100" value={Math.round(cur.a * 100)} oninput={(e) => setColor(cur.hex, +e.currentTarget.value / 100)} style="--c:#bbb" /><span class="v">{Math.round(cur.a * 100)}%</span></label>
          <label class="fd"><span class="k">Hex</span><input class="hex" value={cur.hex.slice(1).toUpperCase()} maxlength="6"
            onchange={(e) => { const v = e.currentTarget.value.trim().replace('#', ''); if (/^[0-9a-f]{6}$/i.test(v)) setColor('#' + v.toLowerCase(), cur.a || 1); }} />
            {#if side === 'back'}<button type="button" class="btn" onclick={() => set({ color: null })}>Transparent</button>{/if}</label>
        </div>
      {/if}
    </section>
  </div>
</BigPop>

<style>
  .btn { height: 44px; background: #2a2a2a; border: 0; color: var(--bright); padding: 0 14px; font: inherit; font-size: 13px; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr); gap: 6px; background: #000; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; background: #0b0b0b; }
  h3 { margin: 0; flex: none; height: 51px; display: flex; align-items: center; justify-content: center; gap: 2px; background: #1e1e1e; border-top: 3px solid #4a4f57; font-size: 15px; font-weight: 700; color: #fff; }
  .left h3 { justify-content: flex-start; padding-left: 14px; }
  h3 button { align-self: stretch; min-width: 110px; padding: 0 14px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 13px; font-weight: 600; }
  h3 button:disabled { opacity: .4; }
  h3 .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .prev { padding: 20px; display: flex; flex-wrap: wrap; align-content: flex-start; gap: 18px; overflow: auto; }
  figure { margin: 0; } figure:first-child { flex-basis: 100%; } figcaption { margin-top: 6px; font-size: 12px; color: #a8a8a8; }
  .pt { position: relative; width: 92px; height: 66px; background: #363636; color: #fff; padding: 5px 6px; display: flex; flex-direction: column; justify-content: space-between; overflow: hidden; }
  .pt.big { width: 200px; height: 140px; }
  .pt .n, .pt .l { position: relative; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .pt .n { font: 9px var(--mono); color: rgba(255, 255, 255, .8); }
  .pt .l { font-size: 11px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pt.big .l { font-size: 13px; }
  .pt.sel { box-shadow: inset 0 0 0 2px var(--sel); } .pt.sel .l, .pt.sel .n { color: var(--sel); }
  .pt.run { box-shadow: inset 0 0 0 2px var(--run); } .pt.run .l, .pt.run .n { color: var(--run); }
  .col { padding: 16px 20px; display: flex; flex-direction: column; gap: 6px; overflow: auto; }
  .sw { display: grid; grid-template-columns: repeat(14, minmax(0, 1fr)); gap: 3px; }
  .sw button { height: 44px; border: 1px solid #333; padding: 0; }
  .sw button.on { outline: 2px solid var(--sel); outline-offset: -2px; }
  .fd { display: flex; align-items: center; gap: 10px; height: 44px; font-size: 13px; }
  .fd .k { width: 40px; color: #a8a8a8; }
  .fd .v { width: 40px; text-align: right; font: 11px var(--mono); color: #bdbdbd; }
  .fd input[type='range'] { flex: 1; accent-color: var(--c); height: 28px; }
  .fd .hex { width: 110px; height: 44px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: 12px var(--mono); text-transform: uppercase; }
  .sgroups { display: flex; flex-wrap: wrap; gap: 3px; padding: 8px 8px 0; align-items: center; }
  .sg { height: 44px; padding: 0 10px; background: #262626; border: 1px solid #333; color: #bdbdbd; font: inherit; font-size: 12px; }
  .sg.on { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .sfind { height: 44px; flex: 1; min-width: 80px; background: #1b1b1b; border: 1px solid #333; color: #e8e8e8; padding: 0 8px; font: inherit; font-size: 12px; }
  .syms { flex: 1; min-height: 0; overflow: auto; padding: 8px; display: grid; grid-template-columns: repeat(auto-fill, minmax(76px, 1fr)); gap: 3px; align-content: start; }
  .sy { height: 66px; background: #262626; border: 1px solid #333; color: #bdbdbd; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; padding: 4px 2px; font: inherit; font-size: 10px; }
  .sy i { width: 24px; height: 24px; background: #e8e8e8; mask-size: contain; -webkit-mask-size: contain; mask-repeat: no-repeat; -webkit-mask-repeat: no-repeat; }
  .sy.on { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .sy.on i { background: var(--sel); }
  .sy .none { color: var(--dim); }
  @media (max-width: 860px) { .body { grid-template-columns: 1fr; grid-template-rows: auto minmax(0, 1fr); } figure:first-child { display: none; } .prev { padding: 12px 14px; } }
</style>
