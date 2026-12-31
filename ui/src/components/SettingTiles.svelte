<script lang="ts">
  // Settings as lit tiles (the Sequence settings look), for every list of
  // settings: on/off = one tile, green when on; a choice = its value under the
  // name, tap opens Pult's Dropdown; a slider = a wide row with its track.
  import type { SettingDef } from '../windows/registry';
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import PickDropdown, { canPick, tapPick, type PickSpec } from './PickDropdown.svelte';
  import Icon from './Icon.svelte';

  type Value = string | number | boolean;
  let { sections, value, set, slide, done }: { sections: { name: string; defs: SettingDef[] }[]; value: (d: SettingDef) => Value; set: (key: string, v: Value) => void;
    /** While a slider is dragged, and when it is let go. */ slide?: (key: string, v: number) => void; done?: () => void } = $props();
  let list = $state<{ spec: PickSpec; at: DOMRect } | null>(null);
  const opts = (d: SettingDef) => d.choices(engine.show);
  const isToggle = (d: SettingDef) => { const o = opts(d); return o.length === 2 && o.every((c) => typeof c.value === 'boolean'); };
  const text = (d: SettingDef) => opts(d).find((c) => c.value === value(d))?.label ?? String(value(d));
  function type(d: SettingDef, at: DOMRect) {
    const r = d.number ?? d.slider!;
    calc.open({ title: d.label, unit: d.slider ? '%' : undefined, value: Number(value(d)), min: r.min, max: r.max, integer: true, anchor: at, apply: (v) => set(d.key, Math.min(r.max, Math.max(r.min, Math.round(v)))) });
  }
  let holdAt: DOMRect | null = null;
  const spec = (d: SettingDef): PickSpec => {
    const o = opts(d);
    return { title: d.label, hint: d.hint, numbers: false, fixed: !d.objects, choices: o.map((c, i) => ({ words: String(i), no: '', name: c.label, on: c.value === value(d) })),
      onpick: (w) => w != null && set(d.key, o[Number(w)].value) };
  };
  const open = (d: SettingDef, at: DOMRect) => (d.number ? type(d, at) : (list = { at, spec: spec(d) }));
</script>

<div class="sts">
  {#each sections as s, i (s.name)}
    <div class="sh">{s.name || (i ? 'Settings' : 'This window')}</div>
    <div class="g">
      {#each s.defs as d (d.key)}
        {#if d.slider}
          {@const v = Number(value(d))}
          <div class="st wide" title={d.hint}><span class="nm">{d.label}</span>
            <input type="range" min={d.slider.min} max={d.slider.max} step="5" value={v} aria-label={d.label} style="--at:{((v - d.slider.min) / (d.slider.max - d.slider.min)) * 100}%"
              oninput={(e) => (slide ?? set)(d.key, +e.currentTarget.value)} onchange={() => done?.()} />
            <button type="button" class="v num" onclick={(e) => type(d, e.currentTarget.getBoundingClientRect())}>{v} %</button></div>
        {:else if isToggle(d)}
          {@const on = value(d) === true}
          <button type="button" class="st tg" class:on title={d.hint} aria-pressed={on} onclick={() => set(d.key, !on)}><span class="nm">{d.label}</span><span class="v">{on ? 'On' : 'Off'}</span><span class="ch"></span></button>
        {:else}
          {@const two = !d.objects && !d.number && opts(d).length === 2}
          {@const dead = !d.number && !canPick(spec(d))}
          <button type="button" class="st" title={d.hint} disabled={dead} aria-haspopup={d.number ? 'dialog' : two ? undefined : 'listbox'}
            onpointerdown={(e) => (holdAt = e.currentTarget.getBoundingClientRect())} use:holdAction={two ? () => holdAt && open(d, holdAt) : null}
            onclick={(e) => { const at = e.currentTarget.getBoundingClientRect(); if (d.number) type(d, at); else tapPick(spec(d), () => open(d, at)); }}><span class="nm">{d.label}</span><span class="v">{text(d)}</span><span class="ch">{#if !dead}<Icon n={two ? 'swap' : 'right'} />{/if}</span></button>
        {/if}
      {/each}
    </div>
  {/each}
</div>
{#if list}<PickDropdown at={list.at} spec={list.spec} onclose={() => (list = null)} />{/if}

<style>
  .sts { padding: 0 20px 2px; }
  .sh { padding: 12px 0 6px; font-size: 12px; font-weight: 600; color: #a8a8a8; }
  /* Cells like the pop-up's top row: small name, big value. */
  .g { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 4px; }
  .st { position: relative; height: 72px; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 6px; padding: 0 14px; border: 0; border-radius: 0; background: #232323; color: #b8b8b8; font: inherit; font-size: 12.5px; text-align: left; }
  .v { max-width: 100%; font-size: 18px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ch { position: absolute; right: 12px; bottom: 14px; color: var(--dim); font-size: 14px; }
  .tg .v { color: #8a8a8a; } .tg.on .v { color: #8fd69a; } .tg.on { background: #1d3322; box-shadow: inset 0 0 0 1px #3d6e45; }
  .wide { grid-column: 1 / -1; height: 84px; }
  .num { position: absolute; right: 14px; top: 0; height: 44px; border: 0; background: none; padding: 0; font-family: inherit; }
  input { appearance: none; width: 100%; height: 34px; margin: 0; background: none; }
  input::-webkit-slider-runnable-track { height: 10px; background: linear-gradient(90deg, var(--sel) var(--at), #101010 var(--at)); border: 1px solid #444; }
  input::-webkit-slider-thumb { appearance: none; width: 26px; height: 30px; margin-top: -11px; background: #d8d8d8; border: 0; border-radius: 2px; }
</style>
