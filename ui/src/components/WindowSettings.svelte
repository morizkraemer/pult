<script lang="ts">
  // Window settings as lit tiles, like the Sequence settings (Moriz, 14 Dec):
  // the setting's name is the big text. An on/off setting turns green when on;
  // a value setting shows its value under the name. Few values: tap = next,
  // hold or right-click = list. Many values: tap = list. A number: calculator.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { calc } from '../lib/calc.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import { COMMON_SETTINGS, settingValue, windowDef, type Choice, type SettingDef } from '../windows/registry';
  import type { WindowSpec } from '../lib/layout';
  import Dropdown from './Dropdown.svelte';

  let { win }: { win: WindowSpec } = $props();
  const def = $derived(windowDef(win.type));
  const CYCLE_MAX = 4;

  const set = (d: SettingDef, v: Choice['value']) => screens.setWindowSettings(win.id, { [d.key]: v });
  const isToggle = (cs: Choice[]) => cs.length === 2 && cs.every((c) => typeof c.value === 'boolean');

  type Tile = { d: SettingDef; choices: Choice[]; cur: Choice['value']; toggle: boolean; on: boolean; text: string };
  const sections = $derived.by(() => {
    const out: { name: string; tiles: Tile[] }[] = [];
    const own = def?.name ?? 'Window';
    for (const d of [...(def?.settings ?? []), ...COMMON_SETTINGS]) {
      const name = d.section ?? own;
      const sec = out.find((x) => x.name === name) ?? (out.push({ name, tiles: [] }), out[out.length - 1]);
      const choices = d.choices(engine.show);
      const cur = settingValue(win, d);
      const toggle = isToggle(choices);
      sec.tiles.push({ d, choices, cur, toggle, on: toggle && cur === true,
        text: choices.find((c) => c.value === cur)?.label ?? String(cur) });
    }
    return out;
  });

  let list = $state<{ t: Tile; at: DOMRect } | null>(null);
  let holdAt: DOMRect | null = null;
  const openList = (t: Tile, at: DOMRect) => (list = { t, at });
  const typeNumber = (t: Tile, el: Element) => {
    const nr = t.d.number!;
    calc.open({ title: t.d.label, value: Number(t.cur), min: nr.min, max: nr.max, integer: true, anchor: el.getBoundingClientRect(),
      apply: (v) => set(t.d, Math.min(nr.max, Math.max(nr.min, Math.round(v)))) });
  };
  function tap(t: Tile, el: Element) {
    if (t.toggle) return set(t.d, !t.cur);
    if (t.d.number) return typeNumber(t, el);
    if (t.choices.length <= CYCLE_MAX) {
      const i = t.choices.findIndex((c) => c.value === t.cur);
      return set(t.d, t.choices[(i + 1) % t.choices.length].value);
    }
    openList(t, el.getBoundingClientRect());
  }
  const cycles = (t: Tile) => !t.toggle && !t.d.number && t.choices.length > 1 && t.choices.length <= CYCLE_MAX;
  const hints = (s: { tiles: Tile[] }) => s.tiles.filter((t) => t.d.hint);
</script>

<div class="ws">
  {#each sections as s (s.name)}
    <div class="sh">{s.name}</div>
    <div class="tiles">
      {#each s.tiles as t (t.d.key)}
        <button type="button" class="st" class:tg={t.toggle} class:val={!t.toggle} class:on={t.on}
          aria-pressed={t.toggle ? t.on : undefined} onclick={(e) => tap(t, e.currentTarget)}
          use:holdAction={cycles(t) ? () => holdAt && openList(t, holdAt) : null}
          onpointerdown={(e) => { holdAt = e.currentTarget.getBoundingClientRect(); }}>
          <span class="big">{t.d.label}</span>
          {#if !t.toggle}<span class="sv">{t.text}</span><span class="ch">{t.d.number ? '#' : cycles(t) ? '⟳' : '›'}</span>{/if}
        </button>
      {/each}
      {#if s.name === 'Window'}
        <div class="st info"><span class="big">Place</span><span class="sv">{win.x + 1},{win.y + 1} · {win.w} × {win.h} cells</span></div>
      {/if}
    </div>
    {#each hints(s) as t (t.d.key)}<div class="hint"><b>{t.d.label}</b> {t.d.hint}</div>{/each}
  {/each}
  {#if list}
    {@const L = list}
    <Dropdown at={L.at} title={L.t.d.label} numbers={false} focus={false}
      choices={L.t.choices.map((c, i) => ({ words: String(i), no: '', name: c.label, on: c.value === L.t.cur }))}
      onpick={(w) => { if (w != null) set(L.t.d, L.t.choices[Number(w)].value); list = null; }} onclose={() => (list = null)} />
  {/if}
</div>

<style>
  .ws { padding: 0 12px 12px; }
  .sh { padding: 12px 0 5px; font-size: 12px; font-weight: 600; color: #cfcfcf; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 3px; }
  .st { position: relative; height: 66px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--text); text-align: left; padding: 8px 10px;
    display: flex; flex-direction: column; justify-content: space-between; font: inherit; border-radius: 0; min-width: 0; }
  .st .big { font-size: 16px; font-weight: 600; color: var(--bright); line-height: 1.2; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st.tg { justify-content: center; }
  .st.tg .big { color: #cfcfcf; }
  .st.tg.on { background: #1d3322; border-color: #3d6e45; }
  .st.tg.on .big { color: #d9f5dc; }
  .st .sv { font-size: 13px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding-right: 14px; }
  .st .ch { position: absolute; right: 9px; bottom: 8px; color: var(--dim); font-size: 13px; }
  .st.info { background: transparent; border-style: dashed; }
  .st.info .big { color: #a8a8a8; }
  .hint { padding: 4px 2px 0; font-size: 11px; line-height: 1.3; color: var(--dim); }
  .hint b { font-weight: 600; color: #a8a8a8; }
  @media (max-width: 620px) { .tiles { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
