<script lang="ts">
  // Settings as lit tiles (the Sequence settings look), for every list of
  // settings: on/off = one tile, green when on; a choice = its value under the
  // name, tap opens Pult's Dropdown; a slider = a wide tile with its track.
  import type { SettingDef } from '../windows/registry';
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import PickDropdown, { type PickSpec } from './PickDropdown.svelte';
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
  function open(d: SettingDef, el: Element) {
    const at = el.getBoundingClientRect(), o = opts(d);
    if (d.number && !o.length) return type(d, at);
    list = { at, spec: { title: d.label, numbers: false, choices: o.map((c, i) => ({ words: String(i), no: '', name: c.label, on: c.value === value(d) })),
      actions: d.number ? [{ label: 'Type a number', run: () => type(d, at) }] : undefined, onpick: (w) => w != null && set(d.key, o[Number(w)].value) } };
  }
</script>

<div class="sts">
  {#each sections as s, i (s.name)}
    <div class="sh">{s.name || (i ? 'Settings' : 'This window')}</div>
    <div class="g">
      {#each s.defs as d (d.key)}
        {#if d.slider}
          {@const v = Number(value(d))}
          <div class="st wide"><span class="big">{d.label}</span>{#if d.hint}<small>{d.hint}</small>{/if}
            <button type="button" class="num" onclick={(e) => type(d, e.currentTarget.getBoundingClientRect())}>{v} %</button>
            <input type="range" min={d.slider.min} max={d.slider.max} step="5" value={v} aria-label={d.label} style="--at:{((v - d.slider.min) / (d.slider.max - d.slider.min)) * 100}%"
              oninput={(e) => (slide ?? set)(d.key, +e.currentTarget.value)} onchange={() => done?.()} /></div>
        {:else if isToggle(d)}
          {@const on = value(d) === true}
          <button type="button" class="st tg" class:on aria-pressed={on} onclick={() => set(d.key, !on)}><span class="big">{d.label}</span>{#if d.hint}<small>{d.hint}</small>{/if}</button>
        {:else}
          <button type="button" class="st" aria-haspopup="listbox" onclick={(e) => open(d, e.currentTarget)}><span class="big">{d.label}</span>{#if d.hint}<small>{d.hint}</small>{/if}<span class="sv">{text(d)}</span><span class="ch"><Icon n="right" /></span></button>
        {/if}
      {/each}
    </div>
  {/each}
</div>
{#if list}<PickDropdown at={list.at} spec={list.spec} onclose={() => (list = null)} />{/if}

<style>
  .sts { padding: 4px 20px 10px; }
  .sh { padding: 18px 0 9px; font-size: 12px; font-weight: 600; color: #cfcfcf; }
  .g { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); grid-auto-rows: minmax(72px, auto); gap: 8px; }
  .st { position: relative; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); text-align: left; padding: 11px 14px; display: flex; flex-direction: column; font: inherit; border-radius: 0; }
  .big { font-size: 16px; font-weight: 600; color: var(--bright); line-height: 1.2; }
  small { margin-top: 3px; font-size: 11.5px; line-height: 1.3; color: #9a9a9a; }
  .sv { margin-top: auto; padding: 7px 16px 0 0; font-size: 13.5px; color: var(--sel); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ch { position: absolute; right: 13px; bottom: 12px; color: var(--dim); font-size: 15px; }
  .tg { justify-content: center; } .tg .big { color: #cfcfcf; }
  .tg.on { background: #1d3322; border-color: #3d6e45; } .tg.on .big { color: #d9f5dc; } .tg.on small { color: #9dbfa2; }
  .wide { grid-column: 1 / -1; }
  .num { position: absolute; right: 0; top: 0; height: 40px; min-width: 76px; border: 0; background: none; color: var(--sel); font: 600 15px var(--mono); text-align: right; padding: 0 14px; }
  input { appearance: none; width: 100%; height: 34px; margin: 4px 0 0; background: none; }
  input::-webkit-slider-runnable-track { height: 10px; background: linear-gradient(90deg, var(--sel) var(--at), #101010 var(--at)); border: 1px solid #444; }
  input::-webkit-slider-thumb { appearance: none; width: 26px; height: 30px; margin-top: -11px; background: #d8d8d8; border: 0; border-radius: 2px; }
</style>
