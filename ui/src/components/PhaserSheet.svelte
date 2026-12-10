<script lang="ts">
  // MA3 Phaser Editor Sheet view: a spreadsheet of the steps (columns) and
  // layers (rows): Absolute and Relative per attribute, then Accel, Decel,
  // Transition, Width. Several values in one cell (a fan kept per fixture,
  // or Accel differing per attribute) show as "low..high". Tap a cell to
  // type a value (it goes to every fixture / attribute of that cell).
  // Transpose swaps rows and columns (MA3 window setting).
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { stepWidth } from '../lib/phaser';
  import { SHORT } from '../lib/attributes';
  import type { Phaser, PhaserStep } from '../lib/types';

  let { transpose = false, compact = false }: { transpose?: boolean; compact?: boolean } = $props();
  const p = $derived(pe.phaser);

  type Kind = { k: 'abs' | 'rel'; a: string } | { k: 'accel' | 'decel'; a?: string } | { k: 'transition' | 'width' };
  type Line = { id: string; label: string; kind: Kind; cells: { text: string; own: boolean; edit: number }[] };
  const pct = (v: number, sign = false) => `${sign && v > 0 ? '+' : ''}${Math.round(v * 100)}`;
  const span = (vs: number[], sign = false) => {
    const lo = Math.min(...vs), hi = Math.max(...vs);
    return Math.abs(hi - lo) < 0.005 ? pct(lo, sign) : `${pct(lo, sign)}..${pct(hi, sign)}`;
  };

  const lines = $derived.by<Line[]>(() => {
    if (!p) return [];
    const out: Line[] = [];
    for (const a of pe.attrs) {
      for (const rel of [false, true]) {
        const has = p.steps.some((s) => layerHas(p, s, a, rel));
        if (!has) continue;
        const vals = pe.valuesIn(a, rel);
        out.push({
          id: `${a}:${rel}`, label: `${SHORT[a] ?? a} ${rel ? 'Rel' : 'Abs'}`, kind: { k: rel ? 'rel' : 'abs', a },
          cells: p.steps.map((s, i) => {
            const own = layerHas(p, s, a, rel);
            const fx = !rel ? Object.values(s.fixtures ?? {}).map((x) => x[a]).filter((x): x is number => x !== undefined) : [];
            return { text: fx.length ? span(fx) : pct(vals[i], rel), own, edit: Math.round(vals[i] * 100) };
          }),
        });
      }
    }
    // Accel / Decel: one row, or a row per attribute once a step has its own per attribute (MA3 Accel X / Y).
    const perAttr = pe.attrs.filter((a) => p.steps.some((s) => s.ease?.[a]));
    for (const k of ['accel', 'decel'] as const) {
      const j = k === 'accel' ? 0 : 1, name = k === 'accel' ? 'Accel' : 'Decel';
      const free = (s: PhaserStep, a?: string) => !!(a ? s.free?.[a] ?? s.free_rel?.[a] : Object.keys({ ...s.free, ...s.free_rel }).length);
      if (!perAttr.length) out.push({ id: k, label: name, kind: { k }, cells: p.steps.map((s) => ({ text: (free(s) ? 'F ' : '') + pct(s[k] ?? -1), own: s[k] != null, edit: Math.round((s[k] ?? -1) * 100) })) });
      else for (const a of pe.attrs) out.push({ id: `${k}:${a}`, label: `${name} ${SHORT[a] ?? a}`, kind: { k, a }, cells: p.steps.map((s) => {
        const v = s.ease?.[a]?.[j] ?? s[k] ?? -1;
        return { text: (free(s, a) ? 'F ' : '') + pct(v), own: !!s.ease?.[a] || s[k] != null, edit: Math.round(v * 100) };
      }) });
    }
    out.push({ id: 'transition', label: 'Transition', kind: { k: 'transition' }, cells: p.steps.map((s) => ({ text: pct(s.transition ?? p.transition ?? 1), own: s.transition != null, edit: Math.round((s.transition ?? p.transition ?? 1) * 100) })) });
    out.push({ id: 'width', label: 'Width', kind: { k: 'width' }, cells: p.steps.map((s, i) => ({ text: pct(stepWidth(p, i)), own: s.width != null, edit: Math.round(stepWidth(p, i) * 100) })) });
    return out;
  });
  function layerHas(q: Phaser, s: PhaserStep, a: string, rel: boolean) {
    if (q.mode === 'relative') return rel && s.values[a] !== undefined;
    return (rel ? s.relative?.[a] : s.values[a]) !== undefined || (!rel && Object.values(s.fixtures ?? {}).some((x) => x[a] !== undefined));
  }

  let editing = $state<{ id: string; i: number; text: string } | null>(null);
  function commit(l: Line, i: number) {
    const n = parseFloat(editing?.text ?? '');
    editing = null;
    if (!Number.isFinite(n)) return;
    const k = l.kind, v = n / 100;
    pe.update((q) => {
      const s = q.steps[i];
      if (k.k === 'abs' || k.k === 'rel') pe.putAt(q, i, k.a, k.k === 'rel', v);
      else if (k.k === 'accel' || k.k === 'decel') {
        const e = Math.max(-1, Math.min(2, v)), j = k.k === 'accel' ? 0 : 1;
        if (k.a) { s.ease ??= {}; s.ease[k.a] ??= [s.accel ?? -1, s.decel ?? -1]; s.ease[k.a][j] = e; }
        else { s[k.k] = e; for (const x of Object.values(s.ease ?? {})) x[j] = e; }
      } else if (k.k === 'transition') s.transition = Math.max(0, Math.min(1, v));
      else s.width = Math.max(0.01, Math.min(16, v));
    });
    pe.flush();
  }
  const steps = $derived(p ? p.steps.map((_, i) => i) : []);
</script>

{#snippet cell(l: Line, i: number)}
  {@const c = l.cells[i]}
  <td class="m" class:own={c.own} class:pick={pe.picked(i)} onclick={() => { if (!pe.picked(i) || pe.selStep === null) pe.step = i; editing = { id: l.id, i, text: String(c.edit) }; }}>
    {#if editing && editing.id === l.id && editing.i === i}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="m" type="number" step="any" bind:value={editing.text} autofocus aria-label="{l.label} step {i + 1}"
        onblur={() => commit(l, i)} onkeydown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); if (e.key === 'Escape') editing = null; }} />
    {:else}{c.text}{/if}
  </td>
{/snippet}

<div class="sheet" class:compact>
  {#if !transpose}
    <table>
      <thead><tr><th class="lab">Layer</th>{#each steps as i}<th class:pick={pe.picked(i)}><button type="button" onclick={() => (pe.step = i)}>{i + 1}</button></th>{/each}</tr></thead>
      <tbody>
        {#each lines as l (l.id)}
          <tr class={l.kind.k}><th class="lab">{l.label}</th>{#each steps as i}{@render cell(l, i)}{/each}</tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <table>
      <thead><tr><th class="lab">Step</th>{#each lines as l (l.id)}<th class={l.kind.k}>{l.label}</th>{/each}</tr></thead>
      <tbody>
        {#each steps as i}
          <tr class:pick={pe.picked(i)}><th class="lab"><button type="button" onclick={() => (pe.step = i)}>{i + 1}</button></th>{#each lines as l (l.id)}{@render cell(l, i)}{/each}</tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p class="dim note">Bright = set in that step, grey = carried on from the step before. "a..b" = several values (a fan, or Accel per attribute).</p>
</div>

<style>
  .sheet { flex: 1; min-height: 0; overflow: auto; }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  th, td { border-bottom: 1px solid #222; padding: 0 8px; height: 30px; text-align: right; white-space: nowrap; }
  .compact th, .compact td { height: 26px; padding: 0 6px; }
  thead th { color: #8f8f8f; font-weight: 600; position: sticky; top: 0; background: #151515; z-index: 1; }
  th.lab { text-align: left; color: #cfcfcf; font-weight: 600; position: sticky; left: 0; background: #151515; }
  th button { background: none; border: 0; color: inherit; font: inherit; cursor: pointer; padding: 0 4px; }
  th.pick, td.pick, tr.pick th { color: var(--sel); }
  td { color: #7a7a7a; cursor: pointer; }
  td.own { color: #e8e8e8; }
  td.pick { background: #1d1a0c; }
  tr.abs th.lab, th.abs { box-shadow: inset 3px 0 0 #e58b7f; }
  tr.rel th.lab, th.rel { box-shadow: inset 3px 0 0 #e58b7f80; }
  tr.accel th.lab, tr.decel th.lab, tr.transition th.lab, tr.width th.lab, th.accel, th.decel, th.transition, th.width { box-shadow: inset 3px 0 0 #5fc4d8; }
  input { width: 64px; background: #0d0d0d; color: var(--sel); border: 1px solid var(--sel); text-align: right; font-size: 12px; }
  .note { font-size: 11px; padding: 6px 8px; margin: 0; }
  .dim { color: #8f8f8f; }
</style>
