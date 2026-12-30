<script lang="ts">
  // Mock-up, branch only: three looks for the preset editor (?pe=a|b|c).
  //   a  full:  fills the window area, values left, MAtricks right
  //   b  sheet: one MA3 recipe line, the tapped cell's editor below
  //   c  dock:  heavy panel on the right, the pools stay in reach
  import { engine } from '../lib/engine.svelte';
  import { presetAddress, presetNumber, NO_MATRICKS, type Matricks, type Phaser, type Preset } from '../lib/types';
  import { presetMode } from '../lib/presetSteps';
  import { presetPhaser } from '../lib/phaser';
  import { presetPicture } from '../lib/presetPicture';
  import { phaserEdit } from '../lib/phaserEdit.svelte';
  import { FEATURE_GROUPS } from '../lib/attributes';
  import { follow, followed, presetMatricks } from '../lib/presetMatricks';
  import type { MatricksSource } from '../lib/matricksState.svelte';
  import MatricksWindow from '../windows/MatricksWindow.svelte';
  import PhaserEditor from '../windows/PhaserEditor.svelte';
  import PresetPicture from './PresetPicture.svelte';
  import Icon from './Icon.svelte';

  let { p, look, onClose }: { p: Preset; look: string; onClose: () => void } = $props();
  const show = $derived(engine.show!);
  const src = $derived(followed(show, p));
  const ph = $derived(presetPhaser(p));
  const kind = $derived(src ? 'preset' : ph ? 'phaser' : 'own');
  const others = $derived(show.presets.filter((x) => x.kind === p.kind && x.id !== p.id && !followed(show, x)).sort((a, b) => presetNumber(a) - presetNumber(b)));
  const m = $derived(presetMatricks(p));
  const pic = $derived(presetPicture(show, src ?? p));
  const put = (f: Partial<Preset>) => engine.send({ cmd: 'edit', op: 'put_preset', preset: { ...$state.snapshot(p), ...f } } as never);
  const putMx = (x: Matricks) => void put({ spread: { ...$state.snapshot(p.spread), matricks: x } as never });
  const plain = () => structuredClone(NO_MATRICKS);
  const source: MatricksSource = { get m() { return m ?? plain(); }, set: putMx, reset: () => putMx(plain()) };
  async function toPhaser() {
    follow(p, null);
    if (!ph) {
      const a = p.kind === 'position' ? 'Tilt' : FEATURE_GROUPS.find((g) => g.kind === p.kind)?.attributes[0] ?? 'Dimmer';
      const step = (v: number) => ({ values: { [a]: v }, accel: -1, decel: -1 });
      await put({ content: { id: 0, name: p.name, steps: [step(1), step(0)], mode: 'absolute', bpm: 60, phase_from: 0, phase_to: 360, width: 0.5, measure: 1, transition: 1, size: 1, timing: 2 } as Phaser });
    }
    phaserEdit.choose({ preset: p.id }, true);
  }
  $effect(() => { if (kind === 'phaser') phaserEdit.choose({ preset: p.id }, true); });
  const MODES = ['selective', 'global', 'universal'] as const;
  const nextMode = () => void put({ mode: MODES[(MODES.indexOf(presetMode(p) as never) + 1) % 3] });
  const lock = () => void engine.send({ cmd: 'edit', op: 'lock', pool: 'preset', id: p.id, lock: !p.lock } as never);
  // The area the windows of the view fill.
  const g = document.querySelector('.gw')?.parentElement?.getBoundingClientRect() ?? new DOMRect(0, 36, innerWidth, innerHeight - 300);
  const dockW = Math.max(430, g.width * 0.4);
  const box = $derived(look === 'c' && g.width > 700 ? `left:${g.right - dockW}px;top:${g.top}px;width:${dockW}px;height:${g.height}px` : `left:${g.left}px;top:${g.top}px;width:${g.width}px;height:${g.height}px`);
  const slim = g.width < 700;
  const r = (v: [number, number] | null | undefined, u = '') => (v ? `${v[0]} → ${v[1]}${u}` : '');
  const n = (v: number | undefined) => (v && v > 1 ? String(v) : '');
  const cols = $derived([
    ['Block', n(m?.x.block)], ['Group', n(m?.x.group)], ['Wings', n(m?.x.wings)], ['Width', n(m?.x.width)],
    ['Fade', r(m?.x.fade, ' s')], ['Delay', r(m?.x.delay, ' s')], ['Speed', r(m?.x.speed)], ['Phase', r(m?.x.phase, '°')]] as [string, string][]);
  let cell = $state('Values');
  let part = $state<'values' | 'matricks'>('values'); // narrow screens: one half at a time
  const valName = $derived(src ? `${presetAddress(src)} ${src.name}` : ph ? 'Phaser' : 'Own values');
  const mName = $derived(presetMode(p)[0].toUpperCase() + presetMode(p).slice(1));
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape') onClose(); }} />

{#snippet head()}
  <div class="hd">
    <div class="ti"><span class="no">Preset {presetAddress(p)}</span><b>{p.name}</b></div>
    {#if !slim}<button type="button" class="hc" onclick={nextMode}><i>Preset Mode</i>{mName}</button>
    <button type="button" class="hc" class:on={p.lock} onclick={lock}><i>Lock</i>{p.lock ? 'Locked' : 'Off'}</button>{/if}
    <span class="fill"></span>
    <button type="button" class="hc x" onclick={onClose} aria-label="Close"><Icon n="close" /></button>
  </div>
{/snippet}
{#snippet kinds()}
  <div class="kinds">
    <button type="button" class:on={kind === 'own'} onclick={() => follow(p, null)}>Own values</button>
    <button type="button" class:on={kind === 'preset'} onclick={() => others[0] && !src && follow(p, others[0].id)}>From a preset</button>
    <button type="button" class="phz" class:on={kind === 'phaser'} onclick={toPhaser}>{ph && !src ? 'Phaser' : 'New phaser'}</button>
  </div>
{/snippet}
{#snippet pool()}
  <div class="pl">
    {#each others as x (x.id)}
      {@const q = presetPicture(show, x)}
      <button type="button" class="pt" class:on={src?.id === x.id} onclick={() => follow(p, x.id)}>
        <span class="n">{presetNumber(x)}</span>{#if q}<span class="pp"><PresetPicture pic={q} uid="pe{x.id}" fill /></span>{/if}<span class="l">{x.name}</span></button>
    {/each}
    {#each Array(120) as _}<span class="pt e"></span>{/each}
  </div>
{/snippet}

<div class="ed {look}" class:slim style={box} role="dialog" aria-label="Preset editor">
  {@render head()}
  {#if look === 'b'}
    <div class="sheet">
      <button type="button" class="cl w" class:cur={cell === 'Values'} class:set={kind !== 'own'} onclick={() => (cell = 'Values')}><i>Values</i><span>{#if pic}<em><PresetPicture {pic} uid="pes" fill /></em>{/if}{valName}</span></button>
      {#each cols as [k, v]}
        <button type="button" class="cl" class:cur={cell === k} class:set={!!v} onclick={() => (cell = k)}><i>{k}</i><span>{v || '–'}</span></button>
      {/each}
    </div>
    <div class="ctx">
      {#if cell === 'Values'}
        {@render kinds()}
        {#if kind === 'phaser'}<div class="grow"><PhaserEditor settings={{ pool: false }} /></div>{:else}{@render pool()}{/if}
      {:else}<div class="grow"><MatricksWindow {source} /></div>{/if}
    </div>
  {:else}
    {#if slim}<div class="kinds tabs"><button type="button" class:on={part === 'values'} onclick={() => (part = 'values')}>Values</button><button type="button" class:on={part === 'matricks'} onclick={() => (part = 'matricks')}>MAtricks</button></div>{/if}
    <div class="body" class:wide={kind === 'phaser'}>
      {#if !slim || part === 'values'}<section>
        {#if !slim}<h3>Values<span>{valName}</span></h3>{/if}
        {@render kinds()}
        {#if kind === 'phaser'}<div class="grow"><PhaserEditor settings={{ pool: false }} /></div>{:else}{@render pool()}{/if}
      </section>{/if}
      {#if !slim || part === 'matricks'}<section>
        {#if !slim}<h3>MAtricks</h3>{/if}
        <div class="grow">{#key kind === 'phaser'}<MatricksWindow {source} plain={look === 'c' || kind === 'phaser' || slim} />{/key}</div>
      </section>{/if}
    </div>
  {/if}
</div>

<style>
  .ed { --v: #55407a; position: fixed; z-index: 31; background: #000; display: flex; flex-direction: column; gap: 2px; overflow: hidden; color: var(--bright); font-size: 13px; }
  .hd { flex: none; height: 62px; display: flex; gap: 2px; }
  .ti { background: var(--v); min-width: 300px; padding: 9px 14px; display: flex; flex-direction: column; justify-content: space-between; color: #fff; }
  .ti .no { font: 12px var(--mono); opacity: .8; }
  .ti b { font-size: 21px; line-height: 1; letter-spacing: -.3px; white-space: nowrap; }
  .hc { width: 116px; border: 0; background: #262626; color: #fff; font: 600 14px inherit; font-family: inherit; text-align: left; padding: 9px 12px; display: flex; flex-direction: column; justify-content: space-between; }
  .hc i, .cl i { font-style: normal; font-weight: 400; font-size: 11px; color: #a0a0a0; }
  .hc.on { background: var(--sel-bg); color: var(--sel); }
  .hc.x { width: 62px; align-items: center; justify-content: center; font-size: 18px; padding: 0; }
  .fill { flex: 1; background: #161616; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .body.wide { grid-template-columns: 1.9fr 1fr; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #0b0b0b; }
  h3 { margin: 0; flex: none; height: 36px; display: flex; align-items: center; gap: 12px; padding: 0 14px; background: #1e1e1e; border-top: 3px solid var(--v); font-size: 15px; font-weight: 700; color: #fff; }
  h3 span { margin-left: auto; font-weight: 600; color: var(--sel); }
  .kinds { flex: none; display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; }
  .kinds.tabs { grid-template-columns: 1fr 1fr; }
  .kinds button { height: 48px; border: 0; background: #2a2a2a; color: var(--bright); font: 600 14px inherit; font-family: inherit; }
  .kinds .phz { color: var(--phaser); }
  .kinds .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .kinds .phz.on { background: #33264d; color: #d9c6f7; box-shadow: inset 0 0 0 1px var(--phaser); }
  .pl { flex: 1; min-height: 0; overflow: hidden; display: grid; grid-template-columns: repeat(auto-fill, minmax(88px, 1fr)); grid-auto-rows: 72px; gap: 2px; align-content: start; }
  .pt { position: relative; border: 0; background: #363636; color: var(--bright); text-align: left; padding: 6px 8px; display: flex; flex-direction: column; justify-content: space-between; font: 13px inherit; font-family: inherit; }
  .pt.e { background: #141414; }
  .pt .n { font: 10px var(--mono); color: #b0b0b0; }
  .pt .pp { position: absolute; inset: 6px 22px 24px; display: flex; justify-content: center; }
  .pt .l { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pt.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); }
  .grow { flex: 1; min-height: 0; overflow: hidden; }
  .sheet { flex: none; display: grid; grid-template-columns: 2fr repeat(8, 1fr); gap: 2px; height: 76px; }
  .cl { border: 0; background: #211a30; color: #8f8f8f; text-align: left; padding: 9px 11px; display: flex; flex-direction: column; justify-content: space-between; font: 15px inherit; font-family: inherit; min-width: 0; }
  .cl span { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .cl.w span { font-size: 19px; font-weight: 700; }
  .cl em { position: relative; width: 26px; height: 26px; }
  .cl.set { color: #fff; font-weight: 700; }
  .cl.set { background: #3d2f5a; }
  .cl.cur { box-shadow: inset 0 0 0 2px var(--sel); }
  .ctx { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #0b0b0b; margin-top: 4px; }
  .c { border-left: 6px solid var(--v); box-shadow: -18px 0 40px rgba(0, 0, 0, .85); }
  .c .ti { min-width: 0; flex: 1; } .c .hc { width: 92px; } .c .hc.x { width: 54px; } .c .fill { display: none; }
  .c .body { grid-template-columns: 1fr; grid-template-rows: 1fr 1.1fr; }
  .slim .ti { min-width: 0; flex: 1; } .slim .fill { display: none; } .slim .body { grid-template-columns: 1fr; }
  .slim .sheet { grid-template-columns: repeat(4, 1fr); height: auto; } .slim .cl { height: 48px; padding: 5px 8px; font-size: 13px; } .slim .cl.w { grid-column: 1 / -1; }
</style>
