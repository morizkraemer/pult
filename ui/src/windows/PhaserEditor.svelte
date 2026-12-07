<script lang="ts">
  // Phaser editor, built from the v4 "Phaser editor" board: phaser pool,
  // the curve with draggable steps, a live preview of the spread across the
  // group, the step list and the phaser's settings. Edits go live through
  // lib/phaserEdit (the encoder bar's Phaser layer edits the same phaser).
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { phaserEdit } from '../lib/phaserEdit.svelte';
  import { attributes, cyclePosition, isIntensity, lengthsFromStarts, stepStarts, value, wave } from '../lib/phaser';
  import { fixtureAttributes, orderAttributes, SHORT } from '../lib/attributes';
  import type { WindowSettings } from '../lib/layout';
  import type { Phaser, Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const p = $derived(phaserEdit.phaser);
  const attrs = $derived(p ? attributes(p) : []);
  const relative = $derived(p?.mode === 'relative');

  // ---------------------------------------------------------- attribute
  let chosenAttr = $state<string | null>(null);
  const attr = $derived.by(() => {
    if (chosenAttr && attrs.includes(chosenAttr)) return chosenAttr;
    return attrs.find((a) => ui.featureGroup.attributes.includes(a)) ?? attrs[0] ?? 'Dimmer';
  });

  // ---------------------------------------------------------- fixtures for the preview
  // 'auto' = the selection, else the group this phaser runs on in the programmer, else group 1.
  let source = $state<'auto' | 'selection' | number>('auto');
  const usedGroup = $derived.by(() => {
    for (const l of prog?.lines ?? []) if (p && 'phaser' in l.content && l.content.phaser === p.id && 'group' in l.target) return l.target.group;
    return null;
  });
  const target = $derived.by<{ label: string; fixtures: number[] }>(() => {
    const sel = prog?.selection ?? [];
    const group = (id: number) => {
      const g = show?.groups.find((x) => x.id === id);
      return { label: g ? `Group ${g.id} ${g.name}` : `Group ${id}`, fixtures: g?.fixtures ?? [] };
    };
    if (source === 'selection' || (source === 'auto' && sel.length)) return { label: 'Selection', fixtures: sel };
    if (typeof source === 'number') return group(source);
    const gid = usedGroup ?? show?.groups[0]?.id;
    return gid !== undefined ? group(gid) : { label: 'Nothing', fixtures: [] };
  });
  function nextSource() {
    const opts: ('selection' | number)[] = ['selection', ...(show?.groups ?? []).map((g) => g.id)];
    const cur = source === 'auto' ? (target.label === 'Selection' ? 'selection' : usedGroup ?? show?.groups[0]?.id) : source;
    source = opts[(opts.indexOf(cur as 'selection' | number) + 1) % opts.length] ?? 'auto';
  }

  // ---------------------------------------------------------- value range
  let frozenRange = $state<number | null>(null);
  const range = $derived.by(() => {
    if (!relative) return 1;
    if (frozenRange !== null) return frozenRange;
    const m = Math.max(0, ...(p?.steps ?? []).map((s) => Math.abs(s.values[attr] ?? 0)));
    return Math.max(0.25, Math.ceil(m * 1.25 * 20) / 20);
  });
  // Value -> 0..1 on screen and back.
  const norm = (v: number) => (relative ? (v / range + 1) / 2 : v);
  const denorm = (u: number) => (relative ? (u * 2 - 1) * range : u);
  const clampV = (v: number) => (relative ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v)));
  const pct = (v: number | undefined) => (v === undefined ? '–' : `${relative && v > 0 ? '+' : ''}${Math.round(v * 100)}`);

  // ---------------------------------------------------------- steps
  let sel = $state(0);
  const starts = $derived(p ? stepStarts(p) : []);
  const stepVals = $derived.by(() => {
    if (!p) return [] as number[];
    let last = p.steps.find((s) => s.values[attr] !== undefined)?.values[attr] ?? 0;
    return p.steps.map((s) => (last = s.values[attr] ?? last));
  });
  $effect(() => { if (p && sel >= p.steps.length) sel = p.steps.length - 1; });

  const setStepValue = (i: number, v: number) => phaserEdit.update((q) => { q.steps[i].values[attr] = clampV(v); });
  function setStart(i: number, x: number) {
    if (i === 0) return;
    phaserEdit.update((q) => {
      const st = stepStarts(q);
      st[i] = Math.max(st[i - 1] + 0.01, Math.min((st[i + 1] ?? 1) - 0.01, x));
      lengthsFromStarts(st).forEach((l, k) => (q.steps[k].length = l));
    });
  }
  function addStep() {
    phaserEdit.update((q) => {
      const s = q.steps[sel];
      const half = (s.length ?? 1) / 2;
      s.length = half;
      const next = q.steps[(sel + 1) % q.steps.length];
      const copy = structuredClone($state.snapshot(s));
      const a = stepVals[sel], b = next.values[attr] ?? stepVals[(sel + 1) % stepVals.length];
      copy.values[attr] = (a + b) / 2;
      copy.length = half;
      q.steps.splice(sel + 1, 0, copy);
    });
    sel += 1;
  }
  function deleteStep() {
    if (!p || p.steps.length <= 1) return;
    const i = sel;
    phaserEdit.update((q) => {
      const gone = q.steps.splice(i, 1)[0];
      const heir = q.steps[Math.max(0, i - 1)];
      heir.length = (heir.length ?? 1) + (gone.length ?? 1);
    });
    sel = Math.max(0, i - 1);
  }
  function reset() {
    if (!p) return;
    const lo = relative ? -0.1 : isIntensity(attr) ? 0 : 0.25, hi = relative ? 0.1 : isIntensity(attr) ? 1 : 0.75;
    const fresh = wave(p.id, p.name, attr, lo, hi);
    phaserEdit.update((q) => Object.assign(q, fresh, { mode: q.mode, bpm: q.bpm, speed_master: q.speed_master }));
    sel = 0;
  }
  const toggleCurve = (i: number, k: 'curve_in' | 'curve_out') =>
    phaserEdit.update((q) => { q.steps[i][k] = (q.steps[i][k] ?? 'sine') === 'sine' ? 'linear' : 'sine'; });

  // ---------------------------------------------------------- curve drawing and dragging
  let cw = $state(0), ch = $state(0);
  const PAD = 14;
  const X = (x: number) => PAD + x * Math.max(1, cw - 2 * PAD);
  const Y = (u: number) => PAD + (1 - u) * Math.max(1, ch - 2 * PAD);
  const curve = $derived.by(() => {
    if (!p || !cw) return '';
    const flat = { ...p, size: 1 } as Phaser;
    const N = 400;
    let d = '';
    for (let k = 0; k <= N; k++) {
      const v = value(flat, attr, k / N) ?? 0;
      d += `${k ? 'L' : 'M'}${X(k / N).toFixed(1)} ${Y(norm(v)).toFixed(1)}`;
    }
    return d;
  });
  let svg = $state<SVGSVGElement>();
  let drag: { i: number; id: number; end: boolean } | null = null;
  function grab(e: PointerEvent, i: number, end = false) {
    e.stopPropagation();
    sel = i;
    frozenRange = range;
    drag = { i, id: e.pointerId, end };
    svg?.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id || !svg) return;
    const r = svg.getBoundingClientRect();
    const x = (e.clientX - r.left - PAD) / Math.max(1, r.width - 2 * PAD);
    const u = 1 - (e.clientY - r.top - PAD) / Math.max(1, r.height - 2 * PAD);
    const v = Math.round(denorm(Math.max(0, Math.min(1, u))) * 100) / 100;
    const { i, end } = drag;
    phaserEdit.update((q) => {
      q.steps[i].values[attr] = clampV(v);
      if (!end && i > 0) {
        const st = stepStarts(q);
        st[i] = Math.max(st[i - 1] + 0.01, Math.min((st[i + 1] ?? 1) - 0.01, Math.round(x * 200) / 200));
        lengthsFromStarts(st).forEach((l, k) => (q.steps[k].length = l));
      }
    });
  }
  function release(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    drag = null;
    frozenRange = null;
    phaserEdit.flush();
  }

  // ---------------------------------------------------------- live preview
  let now = $state(performance.now() / 1000);
  $effect(() => {
    let id = requestAnimationFrame(function tick() { now = performance.now() / 1000; id = requestAnimationFrame(tick); });
    return () => cancelAnimationFrame(id);
  });
  const speed = $derived.by(() => {
    if (!p || !show) return 1;
    const m = p.speed_master ?? show.executors.find((e) => e.assignment === 'fx_speed')?.id;
    const f = m !== undefined && m !== null ? engine.snap?.state.faders[String(m)] : undefined;
    return f === undefined ? 1 : f * 2;
  });
  const bars = $derived.by(() => {
    if (!p) return [];
    const fx = target.fixtures;
    return fx.map((id, k) => {
      const v = value(p, attr, cyclePosition(p, now, speed, k, fx.length)) ?? 0;
      return { id, h: Math.max(0, Math.min(1, norm(v))) };
    });
  });

  // ---------------------------------------------------------- settings
  let editing = $state<{ key: string; text: string } | null>(null);
  const fxMasters = $derived((show?.executors ?? []).filter((e) => e.assignment === 'fx_speed'));
  const masterLabel = $derived.by(() => {
    if (!p) return '';
    const m = p.speed_master ?? fxMasters[0]?.id;
    const e = show?.executors.find((x) => x.id === m);
    const f = m != null ? engine.snap?.state.faders[String(m)] : undefined;
    const where = e ? `Exec ${e.page}.${e.slot}` : 'none';
    return `${p.speed_master == null ? 'Auto · ' : ''}${where}${f !== undefined ? ` · ${Math.round(f * 200)} %` : ''}`;
  });
  const cycleNum = (cur: number, opts: number[]) => opts[(opts.indexOf(cur) + 1) % opts.length] ?? opts[0];
  type Setting = { k: string; v: string; edit?: { get: () => number; set: (n: number) => void; unit: string }; tap?: () => void };
  const settingsTiles = $derived.by<Setting[]>(() => {
    if (!p) return [];
    const from = p.phase_from ?? 0, to = p.phase_to ?? 0;
    return [
      { k: 'ATTRIBUTE', v: attr, tap: () => (picker = !picker) },
      { k: 'APPLIES TO', v: target.label, tap: nextSource },
      { k: 'SPEED', v: `${+p.bpm.toFixed(1)} BPM`, edit: { get: () => p.bpm, set: (n) => phaserEdit.update((q) => { q.bpm = Math.max(0, n); }), unit: 'BPM' } },
      { k: 'SPEED MASTER', v: masterLabel, tap: () => phaserEdit.update((q) => {
        const ids = [null, ...fxMasters.map((e) => e.id)];
        q.speed_master = ids[(ids.indexOf(q.speed_master ?? null) + 1) % ids.length];
        if (q.speed_master === null) delete q.speed_master;
      }) },
      { k: 'PHASE', v: `${Math.round(from)} → ${Math.round(to)}`, edit: { get: () => to, set: (n) => phaserEdit.update((q) => { q.phase_to = n; }), unit: '° to' } },
      { k: 'DIRECTION', v: to >= from ? 'Left to right' : 'Right to left', tap: () => phaserEdit.update((q) => { [q.phase_from, q.phase_to] = [q.phase_to ?? 0, q.phase_from ?? 0]; }) },
      { k: 'WIDTH', v: `${Math.round((p.width ?? 1) * 100)} %`, edit: { get: () => (p.width ?? 1) * 100, set: (n) => phaserEdit.update((q) => { q.width = Math.max(0, Math.min(1, n / 100)); }), unit: '%' } },
      { k: 'TRANSITION', v: `${Math.round((p.transition ?? 1) * 100)} %`, edit: { get: () => (p.transition ?? 1) * 100, set: (n) => phaserEdit.update((q) => { q.transition = Math.max(0, Math.min(1, n / 100)); }), unit: '%' } },
      { k: 'SIZE', v: `${Math.round((p.size ?? 1) * 100)} %`, edit: { get: () => (p.size ?? 1) * 100, set: (n) => phaserEdit.update((q) => { q.size = Math.max(0, Math.min(2, n / 100)); }), unit: '%' } },
      { k: 'WINGS', v: (p.wings ?? 0) > 1 ? String(p.wings) : 'Off', tap: () => phaserEdit.update((q) => { q.wings = cycleNum(q.wings ?? 0, [0, 2, 3, 4]); }) },
      { k: 'BLOCKS', v: String(Math.max(1, p.blocks ?? 0)), tap: () => phaserEdit.update((q) => { q.blocks = cycleNum(q.blocks ?? 0, [0, 2, 3, 4]); }) },
      { k: 'BASE VALUE', v: relative ? 'From cue (relative)' : 'Fixed (absolute)', tap: toggleMode },
    ];
  });
  function toggleMode() {
    phaserEdit.update((q) => {
      const toRel = q.mode !== 'relative';
      for (const s of q.steps) for (const a of Object.keys(s.values)) {
        const v = s.values[a] + (toRel ? -0.5 : 0.5);
        s.values[a] = toRel ? Math.max(-1, Math.min(1, v)) : Math.max(0, Math.min(1, v));
      }
      q.mode = toRel ? 'relative' : 'absolute';
    });
  }
  function startEdit(s: Setting) {
    if (s.edit) editing = { key: s.k, text: String(+s.edit.get().toFixed(2)) };
    else s.tap?.();
  }
  function commitEdit(s: Setting) {
    const n = parseFloat(editing?.text ?? '');
    if (s.edit && Number.isFinite(n)) { s.edit.set(n); phaserEdit.flush(); }
    editing = null;
  }

  // ---------------------------------------------------------- attribute picker
  let picker = $state(false);
  const addable = $derived.by(() => {
    if (!show) return [];
    const have = new Set(attrs);
    const pool = new Set<string>([...ui.featureGroup.attributes, ...(prog?.selection ?? []).flatMap((id) => fixtureAttributes(show, id))]);
    return orderAttributes(pool).filter((a) => !have.has(a));
  });
  function addAttr(a: string) {
    phaserEdit.update((q) => {
      const lo = q.mode === 'relative' ? -0.1 : isIntensity(a) ? 0 : 0.25, hi = q.mode === 'relative' ? 0.1 : isIntensity(a) ? 1 : 0.75;
      q.steps.forEach((s, i) => (s.values[a] = i % 2 ? hi : lo));
    });
    chosenAttr = a;
    picker = false;
  }
  function removeAttr(a: string) {
    if (attrs.length <= 1) return;
    phaserEdit.update((q) => q.steps.forEach((s) => delete s.values[a]));
    chosenAttr = null;
    picker = false;
  }

  // ---------------------------------------------------------- pool
  const poolTiles = $derived<Tile[]>((show?.phasers ?? []).map((x) => ({ id: x.id, label: x.name, state: x.id === p?.id ? 'sel' : '' })));
  // Tap = run the phaser on the selection (as a pool tile does everywhere)
  // and open it here. An empty tile makes a new phaser.
  function tapPool(n: number, empty: boolean) {
    ui.object(`Phaser ${n}`, async () => {
      const hasSel = (prog?.selection.length ?? 0) > 0;
      if (empty) {
        const a = ui.featureGroup.attributes[0] ?? 'Dimmer';
        const lo = isIntensity(a) ? 0 : 0.25, hi = isIntensity(a) ? 1 : 0.75;
        try { await phaserEdit.create(wave(n, `${SHORT[a] ?? a} wave`, a, lo, hi)); }
        catch (e) { ui.echo = { text: (e as Error).message, error: true }; return; }
        chosenAttr = a;
      } else {
        phaserEdit.chosen = n;
      }
      sel = 0;
      if (hasSel) await ui.run(`Phaser ${n}`);
      else ui.echo = { text: `Phaser ${n} open in the editor. Select fixtures, then tap it again to run it.`, error: false };
    });
  }
</script>

<div class="pe" class:nopool={settings.pool === false}>
  {#if settings.pool !== false}
    <section class="pool" aria-label="Phaser pool">
      <div class="sub"><b>Phasers</b><span>pool</span></div>
      <div class="scroll"><Pool title="Phasers" bare tiles={poolTiles} columns={3} minSlots={18} onTap={tapPool} /></div>
    </section>
  {/if}

  {#if !p}
    <div class="empty dim">No phaser yet. Tap an empty tile in the pool to make one{settings.pool === false ? ' (turn the pool on in this window’s settings)' : ''}.</div>
  {:else}
    <section class="curve" aria-label="Phaser curve">
      <div class="sub"><b>{p.id} {p.name}</b><span>{attr} · {target.label}</span><span style="flex:1"></span><span class="hint">drag a step up or down; drag sideways to move it in time</span></div>
      <div class="plot" bind:clientWidth={cw} bind:clientHeight={ch}>
        <svg bind:this={svg} width={cw} height={ch} role="img" aria-label="Phaser curve with {p.steps.length} steps"
          onpointermove={move} onpointerup={release} onpointercancel={release}>
          {#each [0.25, 0.5, 0.75] as g}
            <line x1={X(0)} x2={X(1)} y1={Y(g)} y2={Y(g)} class="grid" />
            <line x1={X(g)} x2={X(g)} y1={Y(0)} y2={Y(1)} class="grid" />
          {/each}
          <rect x={X(0)} y={Y(1)} width={Math.max(0, X(1) - X(0))} height={Math.max(0, Y(0) - Y(1))} class="frame" />
          <path d={curve} class="line" />
          {#each starts as s, i}
            <circle cx={X(s)} cy={Y(norm(stepVals[i]))} r="16" class="hit" role="slider" tabindex="-1" aria-label="Step {i + 1}"
              aria-valuenow={Math.round(stepVals[i] * 100)} onpointerdown={(e) => grab(e, i)} />
            <circle cx={X(s)} cy={Y(norm(stepVals[i]))} r="7" class="pt" class:on={sel === i} pointer-events="none" />
          {/each}
          {#if stepVals.length}
            <circle cx={X(1)} cy={Y(norm(stepVals[0]))} r="16" class="hit" role="slider" tabindex="-1" aria-label="Step 1 (cycle end)"
              aria-valuenow={Math.round(stepVals[0] * 100)} onpointerdown={(e) => grab(e, 0, true)} />
            <circle cx={X(1)} cy={Y(norm(stepVals[0]))} r="7" class="pt" pointer-events="none" />
          {/if}
        </svg>
      </div>
    </section>

    <section class="group" aria-label="Across the group">
      <div class="sub"><b>Across the group</b><span>{target.fixtures.length} fixture{target.fixtures.length === 1 ? '' : 's'} · phase {Math.round(p.phase_from ?? 0)} to {Math.round(p.phase_to ?? 0)} · live</span></div>
      {#if bars.length}
        <div class="bars" style="grid-template-columns:repeat({bars.length},minmax(0,1fr))">
          {#each bars as b (b.id)}
            <div class="bar"><div class="well"><span style="height:{b.h * 100}%"></span></div><span class="m dim">{b.id}</span></div>
          {/each}
        </div>
      {:else}
        <div class="dim pad">Select fixtures or pick a group under Applies to.</div>
      {/if}
    </section>

    <div class="side">
      <section aria-label="Steps">
        <div class="sub"><b>Steps</b><span>{p.steps.length}</span></div>
        <table>
          <thead><tr><th>Step</th><th>Value</th><th>At</th><th>Curve in</th><th>Curve out</th></tr></thead>
          <tbody>
            {#each p.steps as s, i}
              <tr class:lrn={sel === i} onclick={() => (sel = i)}>
                <td class="m">{i + 1}</td>
                <td class="m">
                  {#if sel === i}
                    <input class="m cell" type="number" step="1" value={Math.round(stepVals[i] * 100)} aria-label="Step {i + 1} value"
                      onchange={(e) => { setStepValue(i, +e.currentTarget.value / 100); phaserEdit.flush(); }} />
                  {:else}{pct(stepVals[i])}{/if}
                </td>
                <td class="m">
                  {#if sel === i && i > 0}
                    <input class="m cell" type="number" step="1" min="1" max="99" value={Math.round(starts[i] * 100)} aria-label="Step {i + 1} at"
                      onchange={(e) => { setStart(i, +e.currentTarget.value / 100); phaserEdit.flush(); }} />
                  {:else}{Math.round(starts[i] * 100)} %{/if}
                </td>
                <td><button type="button" class="cv" onclick={(e) => { e.stopPropagation(); toggleCurve(i, 'curve_in'); }}>{(s.curve_in ?? 'sine') === 'sine' ? 'Sine' : 'Linear'}</button></td>
                <td><button type="button" class="cv" onclick={(e) => { e.stopPropagation(); toggleCurve(i, 'curve_out'); }}>{(s.curve_out ?? 'sine') === 'sine' ? 'Sine' : 'Linear'}</button></td>
              </tr>
            {/each}
          </tbody>
        </table>
        <div class="btns">
          <button type="button" class="tile c" onclick={addStep}>Add step</button>
          <button type="button" class="tile c" class:emp={p.steps.length <= 1} onclick={deleteStep}>Delete step</button>
          <button type="button" class="tile c" onclick={reset}>Reset</button>
        </div>
      </section>

      <section class="set" aria-label="Phaser settings">
        <div class="sub"><b>Settings</b><span>phaser {p.id}</span></div>
        <div class="tiles">
          {#each settingsTiles as s (s.k)}
            {#if editing?.key === s.k}
              <form class="tile ed" onsubmit={(e) => { e.preventDefault(); commitEdit(s); }}>
                <span class="n">{s.k} · {s.edit?.unit}</span>
                <!-- svelte-ignore a11y_autofocus -->
                <input class="m" type="number" step="any" bind:value={editing.text} autofocus onblur={() => commitEdit(s)} aria-label={s.k} />
              </form>
            {:else}
              <button type="button" class="tile" class:sel={s.k === 'ATTRIBUTE' && picker} onclick={() => startEdit(s)}><span class="n">{s.k}</span><span class="l">{s.v}</span></button>
            {/if}
          {/each}
        </div>
        {#if picker}
          <div class="picker">
            <div class="row"><span class="dim">In this phaser</span>
              {#each attrs as a}<button type="button" class="chip" class:on={a === attr} onclick={() => { chosenAttr = a; picker = false; }}>{a}</button>{/each}
            </div>
            {#if addable.length}
              <div class="row"><span class="dim">Add</span>
                {#each addable as a}<button type="button" class="chip" onclick={() => addAttr(a)}>+ {a}</button>{/each}
              </div>
            {/if}
            {#if attrs.length > 1}<div class="row"><button type="button" class="chip red" onclick={() => removeAttr(attr)}>Remove {attr} from this phaser</button></div>{/if}
          </div>
        {/if}
        <div class="note">A phaser sits in the pool like a preset: cues and the programmer use it with <span class="m">Phaser {p.id}</span>, and <span class="m">Edit Phaser {p.id}</span> opens it here. The encoder bar's Phaser layer edits it too.</div>
      </section>
    </div>
  {/if}
</div>

<style>
  .pe { height: 100%; container-type: size; display: grid; gap: 2px; background: #000;
    grid-template-columns: 210px minmax(0, 1fr) 340px; grid-template-rows: minmax(0, 1fr) 160px;
    grid-template-areas: 'pool curve side' 'pool group side'; }
  .pe.nopool { grid-template-columns: 0 minmax(0, 1fr) 340px; }
  @container (max-width: 860px) {
    .pe, .pe.nopool { grid-template-columns: 0 minmax(0, 1fr) 300px; }
    .pool { display: none; }
  }
  @container (max-width: 560px) {
    .pe, .pe.nopool { grid-template-columns: minmax(0, 1fr); grid-template-rows: 220px 120px auto; grid-template-areas: 'curve' 'group' 'side'; overflow: auto; }
  }
  section, .side { background: var(--win); min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .pool { grid-area: pool; }
  .curve { grid-area: curve; }
  .group { grid-area: group; }
  .side { grid-area: side; overflow: auto; overscroll-behavior: contain; gap: 2px; background: #000; }
  .side > section { flex: none; }
  .side > .set { flex: 1; }
  .empty { grid-area: curve / curve / side / side; padding: 16px; background: var(--win); }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  .sub { height: var(--bar-h); flex: none; display: flex; align-items: center; gap: 8px; padding: 0 8px; background: #171717;
    border-bottom: 1px solid var(--line); font-size: 11px; color: #a8a8a8; white-space: nowrap; overflow: hidden; }
  .sub b { color: #d6d6d6; font-weight: 600; }
  .hint { color: var(--dim); overflow: hidden; text-overflow: ellipsis; }
  .plot { flex: 1; min-height: 0; margin: 8px; background: #0d0d0d; border: 1px solid #262626; touch-action: none; position: relative; }
  .plot svg { position: absolute; inset: 0; display: block; }
  .grid { stroke: #1f1f1f; }
  .frame { fill: none; stroke: #1a1a1a; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .pt { fill: #0d0d0d; stroke: var(--sel); stroke-width: 2; }
  .pt.on { fill: var(--sel); }
  .hit { fill: transparent; cursor: grab; touch-action: none; outline: none; }
  .bars { flex: 1; min-height: 0; display: grid; gap: 6px; padding: 10px 10px 6px; }
  .bar { display: flex; flex-direction: column; gap: 4px; min-height: 0; min-width: 0; }
  .well { flex: 1; position: relative; background: #1b1b1b; }
  .well span { position: absolute; left: 0; right: 0; bottom: 0; background: var(--prog); }
  .bar .m { font-size: 10px; text-align: center; overflow: hidden; }
  .pad { padding: 10px; }
  tr { cursor: pointer; }
  tr.lrn td { background: var(--sel-bg); color: var(--sel); }
  .cell { width: 54px; height: 26px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 4px; font-size: 12px; }
  .cv { height: 26px; padding: 0 8px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: inherit; font-size: 11px; }
  .btns { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .btns .tile { height: 46px; }
  .tiles { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .tiles .tile { height: 50px; }
  .tile.ed { border-color: var(--sel); }
  .tile.ed input { height: 24px; width: 100%; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font-size: 13px; }
  .picker { margin: 0 3px 3px; padding: 6px; border: 1px solid var(--sel); background: #151510; display: flex; flex-direction: column; gap: 6px; }
  .picker .row { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
  .picker .dim { width: 90px; font-size: 11px; }
  .chip { height: var(--chip-h); padding: 0 10px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; font-size: 11px; }
  .chip.on { border-color: var(--sel); color: var(--sel); }
  .chip.red { border-color: #5a2a2a; color: #f0a49a; }
  .note { padding: 6px 10px; font-size: 11px; line-height: 1.5; color: #a8a8a8; }
</style>
