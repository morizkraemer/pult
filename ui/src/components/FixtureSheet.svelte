<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { fixtureAttributes, orderAttributes, pct, programmerAttributes, SHORT } from '../lib/attributes';
  import { ui } from '../lib/ui.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const selection = $derived(new Set(snap?.state.programmer.selection ?? []));
  const pr = $derived(snap?.state.programmer);
  const prog = $derived(show && pr ? programmerAttributes(show, pr.lines, pr.values) : new Map());
  const inactive = $derived(show && pr ? programmerAttributes(show, pr.inactive_lines ?? [], pr.inactive_values ?? {}) : new Map());
  // Next / Prev stepping: one fixture of the selection is active.
  const stepped = $derived(pr?.step != null ? pr.selection[pr.step] : null);
  const columns = $derived(show ? orderAttributes(show.fixtures.flatMap((f) => fixtureAttributes(show, f.id))) : []);
  const has = $derived(new Map((show?.fixtures ?? []).map((f) => [f.id, new Set(fixtureAttributes(show!, f.id))])));

  // By fixture id: added or renumbered fixtures sit at the end of show.fixtures.
  const sorted = $derived([...(show?.fixtures ?? [])].sort((a, b) => a.id - b.id));
  // Channel defaults, shown greyed where nothing plays on an attribute (as MA3 does).
  const defaults = $derived(new Map((show?.fixtures ?? []).map((f) => {
    const m = show!.fixture_types.find((t) => t.id === f.fixture_type)?.modes.find((x) => x.name === f.mode);
    return [f.id, new Map((m?.channels ?? []).map((c) => [c.attribute, c.default]))];
  })));
  const tap = (id: number) => engine.fire({ cmd: 'select', fixtures: [id], mode: 'toggle' });
  // Phaser layer (MA3 shows phaser data in the sheet): which fixtures run the
  // edited phaser, their phase, and the selected step's value, in purple.
  const phOn = $derived(ui.encoderLayer === 'phaser' && !!pe.phaser);
  const phases = $derived(phOn ? pe.phases : new Map<number, number>());
  const phAttrs = $derived(new Set(phOn ? pe.attrs : []));
  const stepText = $derived.by(() => {
    if (!phOn) return '';
    const s = pe.selStep, v = pe.stepValues;
    return s === null ? v.map((x) => pe.pct(x)).join(' ') : pe.pct(v[s]);
  });
  function cls(id: number, a: string) {
    if (!has.get(id)?.has(a)) return '';
    if (phases.has(id) && phAttrs.has(a)) return 'phc';
    if (prog.get(id)?.has(a)) return 'pg';
    if (inactive.get(id)?.has(a)) return 'pgi';
    const v = snap?.fixtures?.[id]?.[a];
    return v !== undefined && v > 0 ? 'pb' : 'dim';
  }
</script>

<table class="m">
  <thead><tr><th>FID</th><th class="sans">Name</th>{#if phOn}<th class="phc">Phaser</th><th class="phc">Phase</th><th class="phc">{SHORT[pe.attr] ?? pe.attr} {pe.selStep === null ? 'All' : `${pe.selStep + 1}/${pe.phaser?.steps.length}`}</th>{/if}{#each columns as a}<th>{SHORT[a] ?? a}</th>{/each}</tr></thead>
  <tbody>
    {#each sorted as f (f.id)}
      {@const sel = selection.has(f.id)}
      {@const off = sel && stepped != null && stepped !== f.id}
      <tr class={sel && !off ? 'hl' : ''} onclick={() => tap(f.id)}>
        <td class={sel ? (off ? 'yl-dim' : 'yl') : 'dim'}>{f.id}</td>
        <td class="sans {sel ? (off ? 'yl-dim' : 'yl') : ''}">{f.name}</td>
        {#if phOn}
          {@const ph = phases.get(f.id)}
          {#if ph !== undefined}<td class="phc">{pe.id}</td><td class="phc">{Math.round(ph)}°</td><td class="phc">{stepText}</td>
          {:else}<td></td><td></td><td></td>{/if}
        {/if}
        {#each columns as a}
          {@const v = snap?.fixtures?.[f.id]?.[a]}
          <td class={v === undefined && has.get(f.id)?.has(a) ? 'df' : cls(f.id, a)}>{has.get(f.id)?.has(a) ? pct(v ?? defaults.get(f.id)?.get(a)) : ''}</td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .sans { font-family: system-ui, sans-serif; }
  .df { color: #4a4a4a; }
  .yl-dim { color: #8a7530; }
  tr { cursor: pointer; }
  td { padding: 7px 6px; }
</style>
