<script lang="ts">
  // Settings as lit tiles (the Sequence settings look), for every list of
  // settings: on/off = one tile, green when on; a choice = its value under the
  // name, tap opens Pult's Dropdown; a slider = a wide row with its track.
  import type { SettingDef } from '../windows/registry';
  import { engine } from '../lib/engine.svelte';
  import { calc } from '../lib/calc.svelte';
  import PickDropdown, { type PickSpec } from './PickDropdown.svelte';
  import Icon from './Icon.svelte';

  type Value = string | number | boolean;
  let { sections, value, set, slide, done }: { sections: { name: string; defs: SettingDef[] }[]; value: (d: SettingDef) => Value; set: (key: string, v: Value) => void;
    /** While a slider is dragged, and when it is let go. */ slide?: (key: string, v: number) => void; done?: () => void } = $props();
  // Mock-up: ?st=a shows the list look.
  const look = new URLSearchParams(location.search).get('st') ?? 'b';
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
    list = { at, spec: { title: d.hint ? `${d.label}: ${d.hint}` : d.label, numbers: false, choices: o.map((c, i) => ({ words: String(i), no: '', name: c.label, on: c.value === value(d) })),
      actions: d.number ? [{ label: 'Type a number', run: () => type(d, at) }] : undefined, onpick: (w) => w != null && set(d.key, o[Number(w)].value) } };
  }
</script>

<div class="sts" class:cells={look === 'b'}>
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
          <button type="button" class="st" title={d.hint} aria-haspopup="listbox" onclick={(e) => open(d, e.currentTarget)}><span class="nm">{d.label}</span><span class="v">{text(d)}</span><span class="ch"><Icon n="right" /></span></button>
        {/if}
      {/each}
    </div>
  {/each}
</div>
{#if list}<PickDropdown at={list.at} spec={list.spec} onclose={() => (list = null)} />{/if}

<style>
  .sts { padding: 0 20px 2px; }
  .sh { padding: 12px 0 6px; font-size: 12px; font-weight: 600; color: #a8a8a8; }
  .g { display: flex; flex-direction: column; gap: 2px; }
  /* A list: names in one column, values in the next, so the eye runs down the values. */
  .st { height: 48px; display: grid; grid-template-columns: minmax(110px, 2fr) 3fr 20px; align-items: center; gap: 12px; padding: 0 14px; border: 0; border-radius: 0; background: #232323; color: #b8b8b8; font: inherit; font-size: 14px; text-align: left; }
  .v { min-width: 0; font-size: 17px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ch { color: var(--dim); font-size: 14px; }
  .tg .v { color: #8a8a8a; } .tg.on .v { color: #8fd69a; } .tg.on { box-shadow: inset 3px 0 0 #57a864; }
  .wide { grid-template-columns: minmax(110px, 2fr) 3fr auto; }
  .num { height: 48px; border: 0; background: none; padding: 0; font-family: inherit; }
  input { appearance: none; width: 100%; height: 34px; margin: 0; background: none; }
  input::-webkit-slider-runnable-track { height: 10px; background: linear-gradient(90deg, var(--sel) var(--at), #101010 var(--at)); border: 1px solid #444; }
  input::-webkit-slider-thumb { appearance: none; width: 26px; height: 30px; margin-top: -11px; background: #d8d8d8; border: 0; border-radius: 2px; }
  /* Cells like the pop-up's top row: small name, big value. */
  .cells .g { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 4px; }
  .cells .st { position: relative; height: 72px; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 6px; font-size: 12.5px; }
  .cells .st .ch { position: absolute; right: 12px; bottom: 14px; } .cells .v { font-size: 18px; max-width: 100%; }
  .cells .tg.on { background: #1d3322; box-shadow: inset 0 0 0 1px #3d6e45; }
  .cells .wide { grid-column: 1 / -1; height: 84px; } .cells .wide .num { position: absolute; right: 14px; top: 0; height: 44px; }
</style>
