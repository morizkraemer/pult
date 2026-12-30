<script lang="ts">
  // A phaser the way MA3's recipe editor shows it: the curve on top, below it
  // one block per step with Accel, Decel, Transition, Width, Absolute and
  // Relative, each with - and + and the calculator on the value.
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { shownOf, stepWidth } from '../lib/phaser';
  import { FEATURE_GROUPS, SHORT } from '../lib/attributes';
  import { calc } from '../lib/calc.svelte';
  import type { Phaser, PresetKind } from '../lib/types';
  import PhaserCurves from './PhaserCurves.svelte';
  import PickDropdown from './PickDropdown.svelte';

  let { kind, onfull }: { kind: PresetKind; onfull: () => void } = $props();
  const p = $derived(pe.phaser);
  const a = $derived(pe.attr);
  let linked = $state(false);
  let add = $state<DOMRect | null>(null);
  const every = FEATURE_GROUPS.flatMap((g) => g.attributes);
  const free = $derived((kind === 'all' ? every : FEATURE_GROUPS.find((g) => g.kind === kind)?.attributes ?? every).filter((x) => !pe.attrs.includes(x)));
  type F = { k: string; v: number; dim?: boolean; min: number; max: number; set: (q: Phaser, i: number, v: number) => void };
  const r2 = (v: number) => Math.round(v * 1000) / 1000;
  function ease(q: Phaser, i: number, j: 0 | 1, v: number) { const s = q.steps[i]; if (s.ease?.[a]) s.ease[a][j] = v; else s[j ? 'decel' : 'accel'] = v; }
  const fields = (i: number): F[] => {
    const s = p!.steps[i], rel = shownOf(p!, s, a, true), abs = shownOf(p!, s, a, false);
    return [
      { k: 'Accel', v: pe.easeOf(i, a, 'accel'), min: -1, max: 2, set: (q, n, v) => ease(q, n, 0, v) }, { k: 'Decel', v: pe.easeOf(i, a, 'decel'), min: -1, max: 2, set: (q, n, v) => ease(q, n, 1, v) },
      { k: 'Transition', v: s.transition ?? p!.transition ?? 1, dim: s.transition == null, min: 0, max: 1, set: (q, n, v) => (q.steps[n].transition = v) }, { k: 'Width', v: stepWidth(p!, i), dim: s.width == null, min: 0, max: 4, set: (q, n, v) => (q.steps[n].width = v) },
      { k: 'Absolute', v: pe.valuesIn(a, false)[i], dim: abs === undefined, min: 0, max: 1, set: (q, n, v) => pe.putAt(q, n, a, false, v) }, { k: 'Relative', v: rel ?? 0, dim: rel === undefined, min: -1, max: 1, set: (q, n, v) => pe.putAt(q, n, a, true, v) },
    ];
  };
  const put = (f: F, i: number, v: number) => pe.update((q) => q.steps.forEach((_, n) => { if (linked || n === i) f.set(q, n, r2(Math.max(f.min, Math.min(f.max, v)))); }));
  const type = (f: F, i: number, el: Element) => calc.open({ title: `Step ${i + 1} ${f.k}`, context: a, value: Math.round(f.v * 100), min: f.min * 100, max: f.max * 100, unit: '%', anchor: el.getBoundingClientRect(), apply: (v) => put(f, i, v / 100) });
</script>

{#if p}
  <div class="top">
    {#each pe.attrs as x (x)}<button type="button" class:on={x === a} onclick={() => (pe.chosenAttr = x)}>{SHORT[x] ?? x}</button>{/each}
    <button type="button" class="q" disabled={pe.attrs.length < 2} aria-label="Take {a} out" onclick={() => pe.removeAttr(a)}>−</button>
    <button type="button" class="w" disabled={!free.length} onclick={(e) => (add = e.currentTarget.getBoundingClientRect())}>+ Attribute</button>
    <span class="sp"></span>
    <button type="button" class="two" onclick={(e) => calc.open({ title: 'Speed', value: p.bpm, min: 0, unit: 'BPM', anchor: e.currentTarget.getBoundingClientRect(), apply: (v) => pe.update((q) => (q.bpm = v)) })}><i>Speed</i>{+p.bpm.toFixed(1)} BPM</button>
    <button type="button" class="q" disabled={p.steps.length < 2} aria-label="Delete step" onclick={() => pe.deleteStep()}>−</button><span class="cn"><i>Steps</i>{p.steps.length}</span><button type="button" class="q" aria-label="Add step" onclick={() => pe.addStep()}>+</button>
  </div>
  <div class="cv"><PhaserCurves small /></div>
  <div class="steps">
    {#each p.steps as _, i (i)}
      <div class="s" class:on={pe.picked(i) && pe.selStep !== null}>
        <button type="button" class="n" aria-label="Step {i + 1}" onclick={() => (pe.step = i)}>{i + 1}</button>
        <div class="f">
          {#each fields(i) as f (f.k)}
            <div class="c" class:dim={f.dim}><button type="button" aria-label="{f.k} down" onclick={() => put(f, i, f.v - 0.05)}>−</button>
              <button type="button" class="v" onclick={(e) => type(f, i, e.currentTarget)}><i>{f.k}</i>{Math.round(f.v * 1000) / 10} %</button>
              <button type="button" aria-label="{f.k} up" onclick={() => put(f, i, f.v + 0.05)}>+</button></div>
          {/each}
        </div>
      </div>
    {/each}
  </div>
  <div class="bot"><button type="button" class:on={linked} aria-pressed={linked} onclick={() => (linked = !linked)}>Link steps</button><button type="button" onclick={onfull}>Full phaser editor</button></div>
{/if}
{#if add}<PickDropdown at={add} onclose={() => (add = null)} spec={{ title: 'Add attribute', numbers: false, choices: free.map((x) => ({ words: x, no: '', name: x, on: false })), onpick: (x) => x && pe.addAttr(x) }} />{/if}

<style>
  button { border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 14px; font-weight: 600; }
  button:disabled { color: #5a5a5a; }
  i { display: block; font-style: normal; font-weight: 400; font-size: 11px; color: #a0a0a0; }
  .top { flex: none; display: flex; gap: 2px; height: 44px; } .top button { min-width: 60px; padding: 0 12px; } .top .q { min-width: 44px; padding: 0; font-size: 18px; } .top .w { font-size: 12px; }
  .top .on, .bot .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .top .two { min-width: 92px; text-align: left; } .sp { flex: 1; background: #181818; }
  .cn { width: 52px; background: #1c1c1c; display: flex; flex-direction: column; align-items: center; justify-content: center; font-weight: 600; }
  .cv { flex: 1 1 90px; min-height: 84px; display: flex; flex-direction: column; background: #0d0d0d; }
  .steps { flex: 0 1 auto; min-height: 160px; overflow-y: auto; display: grid; grid-template-columns: repeat(auto-fit, minmax(330px, 1fr)); gap: 6px; }
  .s { display: flex; gap: 2px; min-width: 0; } .n { width: 40px; font-size: 26px; font-weight: 700; background: #1e1e1e; } .s.on .n { color: var(--sel); box-shadow: inset 0 3px 0 var(--sel); }
  .f { flex: 1; min-width: 0; display: grid; grid-template-columns: 1fr 1fr; grid-auto-rows: 52px; gap: 2px; }
  .c { display: grid; grid-template-columns: 38px 1fr 38px; gap: 1px; min-width: 0; } .c > button:not(.v) { font-size: 18px; } .c .v { padding: 0; background: #1f1f1f; color: var(--sel); line-height: 1.25; }
  .c.dim .v { color: #8c8c8c; }
  .bot { flex: none; display: grid; grid-template-columns: 1fr 1fr; gap: 2px; height: 44px; }
</style>
