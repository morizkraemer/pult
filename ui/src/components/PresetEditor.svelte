<script lang="ts">
  // Preset editor (Edit Preset n): values left, MAtricks right.
  // Values are its own, another preset's, or a phaser built right here.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { presetAddress, presetNumber, NO_MATRICKS, type Matricks, type Phaser, type Preset } from '../lib/types';
  import { presetMode } from '../lib/presetSteps';
  import { presetPhaser } from '../lib/phaser';
  import { presetPicture } from '../lib/presetPicture';
  import { phaserEdit } from '../lib/phaserEdit.svelte';
  import { FEATURE_GROUPS } from '../lib/attributes';
  import { setMatricks, withMatricks } from '../lib/presetMatricks';
  import type { MatricksSource } from '../lib/matricksState.svelte';
  import MatricksWindow from '../windows/MatricksWindow.svelte';
  import PhaserEditor from '../windows/PhaserEditor.svelte';
  import PresetPicture from './PresetPicture.svelte';
  import PresetValues from './PresetValues.svelte';
  import PhaserSteps from './PhaserSteps.svelte';
  import { references, refSpec, refText } from '../lib/references';
  import { actionLabel, poolActions } from '../lib/poolAction';
  import { staticContent } from '../lib/presetSteps';
  import { isRange, startRange } from '../lib/presetRange';
  import { linkName, sourcesOf } from '../lib/presetLinks';
  import PresetRange from './PresetRange.svelte';
  import { POOL_COLOR } from '../lib/poolColors';
  import BigPop, { type PopCell } from './BigPop.svelte';

  let { p, onClose }: { p: Preset; onClose: () => void } = $props();
  const show = $derived(engine.show!);
  const src = $derived(show.presets.find((x) => x.id === p.follows));
  let picking = $state(false); // From a preset tapped, none picked yet: its values stay until then
  const ph = $derived(presetPhaser(p));
  const kind = $derived(src || picking ? 'preset' : isRange(p) ? 'range' : ph ? 'phaser' : 'own');
  const others = $derived(show.presets.filter((x) => x.kind === p.kind && x.id !== p.id && !x.follows).sort((a, b) => presetNumber(a) - presetNumber(b)));
  const m = $derived(setMatricks(p));
  const put = (f: Partial<Preset>) => engine.send({ cmd: 'edit', op: 'put_preset', preset: { ...$state.snapshot(p), ...f } } as never).catch((e: Error) => (ui.echo = { text: e.message, error: true }));
  const follow = (x: Preset) => { picking = false; void put({ follows: x.id }); };
  const putMx = (x: Matricks | null) => void put(withMatricks($state.snapshot(p) as Preset, x));
  const plain = () => structuredClone(NO_MATRICKS);
  // Nothing saved shows as Inactive; the first thing set switches them on.
  const source: MatricksSource = { get m() { return m ?? { ...plain(), active: false }; }, set: (x) => putMx(m ? x : { ...x, active: true }), reset: () => putMx(null) };
  // The points stay for later; what plays then is the first one's values.
  const off = () => (p.range ? { ...$state.snapshot(p.range), on: false } : null) as Preset['range'];
  function toRange() { picking = false; void put({ follows: null, range: startRange($state.snapshot(p) as Preset, src && ($state.snapshot(src) as Preset)) }); }
  async function toPhaser() {
    picking = false;
    if (ph) { if (src) await put({ follows: null }); }
    else {
      const a = p.kind === 'position' ? 'Tilt' : FEATURE_GROUPS.find((g) => g.kind === p.kind)?.attributes[0] ?? 'Dimmer';
      const step = (v: number) => ({ values: { [a]: v }, accel: -1, decel: -1 });
      await put({ follows: null, range: off(), content: { id: 0, name: p.name, steps: [step(1), step(0)], mode: 'absolute', bpm: 60, phase_from: 0, phase_to: 360, width: 0.5, measure: 1, transition: 1, size: 1, timing: 2 } as Phaser });
    }
    phaserEdit.choose({ preset: p.id }, true);
  }
  $effect(() => { if (kind === 'phaser') phaserEdit.choose({ preset: p.id }, true); });
  const MODES = ['selective', 'global', 'universal'] as const;
  const nextMode = () => void put({ mode: MODES[(MODES.indexOf(presetMode(p) as never) + 1) % 3] });
  const lock = () => void engine.send({ cmd: 'edit', op: 'lock', pool: 'preset', id: p.id, lock: !p.lock } as never);
  const slim = innerWidth < 860;
  let part = $state<'values' | 'matricks'>('values'); // narrow screens: one half at a time
  // Back from a phaser: step 1 becomes the fixed values.
  function toOwn() { picking = false; if (ph || src || isRange(p)) void put({ follows: null, range: off(), ...(ph ? { content: staticContent($state.snapshot(p.content.steps[0].values)) } : {}) }); }
  let full = $state(false); // Phaser: the whole Phaser editor instead of the step blocks
  const act = $derived(p.action ?? undefined);
  const actName = (a?: string) => (a ? actionLabel('presets', a as never) : 'As the pool');
  const actSpec = () => ({ title: 'A tap on its tile', none: true, noneLabel: 'As the pool is set', noneOn: !act, numbers: false,
    choices: poolActions('presets').map((a) => ({ words: a, no: '', name: actionLabel('presets', a), on: act === a })), onpick: (w: string | null) => void put({ action: w }) });
  const refs = $derived(references(show, { preset: p.id }));
  const srcs = $derived(sourcesOf(p).flatMap((id) => show.presets.find((x) => x.id === id) ?? []));
  const srcSpec = () => ({ title: 'Takes values from', numbers: false, choices: srcs.map((x) => ({ words: String(x.id), no: '', name: linkName(x), on: false })), onpick: (w: string | null) => w && (ui.poolSettings = { pool: 'preset', id: Number(w) }) });
  const mName = $derived(presetMode(p)[0].toUpperCase() + presetMode(p).slice(1));
  const cells = $derived<PopCell[]>([{ k: 'Tap does', v: actName(act), dd: actSpec }, { k: 'Preset Mode', v: mName, run: nextMode }, { k: 'Lock', v: p.lock ? 'Locked' : 'Off', on: p.lock, run: lock }, { k: 'Takes from', v: srcs.length === 1 ? linkName(srcs[0]) : srcs.length ? `${srcs.length} presets` : 'Nothing', off: !srcs.length, dd: srcSpec }, { k: 'Used in', v: refText(refs.length), off: !refs.length, dd: () => refSpec(refs) }]);
</script>

{#snippet kinds()}
  <button type="button" class:on={kind === 'own'} onclick={toOwn}>Own values</button>
  <button type="button" class:on={kind === 'preset'} disabled={!others.length} onclick={() => (picking = true)}>From a preset</button>
  <button type="button" class:on={kind === 'range'} onclick={toRange}>Range</button>
  <button type="button" class="phz" class:on={kind === 'phaser'} onclick={toPhaser}>{ph && !src ? 'Phaser' : 'New phaser'}</button>
{/snippet}
{#snippet pool()}
  <div class="pl">
    {#each others as x (x.id)}
      {@const q = presetPicture(show, x)}
      <button type="button" class="pt" class:on={src?.id === x.id} onclick={() => follow(x)}>
        <span class="n">{presetNumber(x)}</span>{#if q}<span class="pp"><PresetPicture pic={q} uid="pe{x.id}" fill /></span>{/if}<span class="l">{x.name}</span></button>
    {/each}
    {#each Array(120) as _}<span class="pt e"></span>{/each}
  </div>
{/snippet}

<BigPop no="Preset {presetAddress(p)}" name={p.name} color={POOL_COLOR.presets} words="Preset {presetAddress(p)}" look={p.appearance ?? null} {cells} {onClose}>
  <div class="ed" class:slim>
    {#if slim}<div class="kinds tabs"><button type="button" class:on={part === 'values'} onclick={() => (part = 'values')}>Values</button><button type="button" class:on={part === 'matricks'} onclick={() => (part = 'matricks')}>MAtricks</button></div>{/if}
    <div class="body" class:wide={kind === 'phaser'} class:rg={kind === 'range'}>
      {#if !slim || part === 'values'}<section>
        <h3><i>{slim ? '' : 'Values'}</i>{@render kinds()}<i></i></h3>
        {#if kind === 'phaser' && full}<div class="grow"><PhaserEditor settings={{ pool: false }} /></div><button type="button" class="less" onclick={() => (full = false)}>Back to the steps</button>
        {:else if kind === 'phaser'}<PhaserSteps kind={p.kind} onfull={() => (full = true)} />
        {:else if kind === 'range'}<PresetRange {p} m={source.m} put={(range) => void put({ range })} />
        {:else if kind === 'own'}<PresetValues {p} put={(f) => void put(f)} />{:else}{@render pool()}{/if}
      </section>{/if}
      {#if !slim || part === 'matricks'}<section>
        <div class="grow">{#key kind === 'phaser'}<MatricksWindow {source} turns={false} title={slim ? '' : 'MAtricks'} plain={kind === 'phaser' || slim} />{/key}</div>
      </section>{/if}
    </div>
  </div>
</BigPop>

<style>
  .ed { --v: #55407a; flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #000; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1.3fr; gap: 6px; }
  .body.rg { grid-template-columns: 1.15fr 1fr; }
  .body.wide { grid-template-columns: 1.9fr 1fr; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #0b0b0b; }
  h3 { margin: 0; flex: none; height: 51px; display: flex; align-items: center; gap: 2px; padding: 0; background: #1e1e1e; border-top: 3px solid var(--v); font-size: 15px; font-weight: 700; color: #fff; }
  h3 i { flex: 1 1 0; font-style: normal; } h3 i:first-child:not(:empty) { padding-left: 14px; } h3 button { align-self: stretch; padding: 0 14px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 13px; font-weight: 600; white-space: nowrap; }
  .kinds { flex: none; display: grid; grid-template-columns: 1fr 1fr; gap: 2px; }
  .kinds button { height: 48px; border: 0; background: #2a2a2a; color: var(--bright); font: 600 14px inherit; font-family: inherit; }
  h3 .phz { color: var(--phaser); }
  .kinds .on, h3 .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  h3 .phz.on { background: #33264d; color: #d9c6f7; box-shadow: inset 0 0 0 1px var(--phaser); }
  .pl { flex: 1; min-height: 0; overflow: hidden; display: grid; grid-template-columns: repeat(auto-fill, minmax(88px, 1fr)); grid-auto-rows: 72px; gap: 2px; align-content: start; }
  .pt { position: relative; border: 0; background: #363636; color: var(--bright); text-align: left; padding: 6px 8px; display: flex; flex-direction: column; justify-content: space-between; font: 13px inherit; font-family: inherit; }
  .pt.e { background: #141414; }
  .pt .n { font: 10px var(--mono); color: #b0b0b0; }
  .pt .pp { position: absolute; inset: 6px 22px 24px; display: flex; justify-content: center; }
  .pt .l { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pt.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); }
  .less { flex: none; height: 44px; border: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 14px; font-weight: 600; }
  section :global(.mx .bar.big) { border-top-color: var(--v); }
  .grow { flex: 1; min-height: 0; overflow: hidden; }
  .slim .body { grid-template-columns: 1fr; }
</style>
