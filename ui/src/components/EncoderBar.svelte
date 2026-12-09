<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FEATURE_GROUPS, fixtureAttributes, groupOf, orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import Encoder from './Encoder.svelte';
  import { expandUnits, unitDefault } from '../lib/fixtureId';
  import { channelOf, valueText } from '../lib/channels';
  import { phaserEdit } from '../lib/phaserEdit.svelte';
  import { speedText, stepWidth } from '../lib/phaser';
  import { controller } from '../lib/controller.svelte';
  import { screens } from '../lib/screen.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const selection = $derived(prog?.selection ?? []);
  const selAttrs = $derived(show ? new Set(selection.flatMap((id) => fixtureAttributes(show, id))) : new Set<string>());
  const encoders = $derived(orderAttributes(selAttrs).filter((a) => groupOf(a) === ui.featureGroup));
  // Six encoders at a time; tapping the lit feature group again shows the
  // next six (MA3 steps through a feature's attributes the same way).
  // As a small window (board 15C) fewer encoders fit, and feature groups and
  // layers fold into two menus.
  let W = $state(0);
  let { inWindow = false }: { inWindow?: boolean } = $props();
  const compact = $derived(inWindow && W > 0 && W < 760);
  const PER_PAGE = $derived(compact ? Math.max(2, Math.min(6, Math.floor((W - 6) / 150))) : 6);
  let menu = $state<'fg' | 'layer' | null>(null);
  $effect(() => { if (!compact) menu = null; });
  let encPage = $state(0);
  const pages = $derived(Math.max(1, Math.ceil(encoders.length / PER_PAGE)));
  const page = $derived(Math.min(encPage, pages - 1));
  function pickGroup(g: (typeof FEATURE_GROUPS)[number]) {
    if (ui.featureGroup === g) encPage = (page + 1) % pages;
    else { ui.featureGroup = g; encPage = 0; }
  }
  const touched = $derived(show && prog ? programmerAttributes(show, prog.lines, prog.values) : new Map());
  const parked = $derived(show && prog ? programmerAttributes(show, prog.inactive_lines ?? [], prog.inactive_values ?? {}) : new Map());

  // First selected unit that has the attribute stands for the selection, as
  // on MA3 (a fixture with cells hands its cell attributes to the cells).
  function valueOf(a: string): number | undefined {
    if (!show) return undefined;
    const id = expandUnits(show, selection, a)[0];
    if (id === undefined) return undefined;
    // Nothing playing on it: the fixture outputs its channel default.
    return engine.seen?.[String(id)]?.[a] ?? prog?.values[String(id)]?.[a] ?? unitDefault(show, id, a);
  }
  // Slot names and degrees of the unit that stands for the selection.
  function formatOf(a: string): ((v: number) => string) | undefined {
    const id = show ? expandUnits(show, selection, a)[0] : undefined;
    const ch = show && id !== undefined ? channelOf(show, id, a) : undefined;
    return ch?.ranges?.length || ch?.physical ? (v: number) => valueText(ch, v) : undefined;
  }
  const unitsWith = (a: string) => (show ? expandUnits(show, selection, a) : []);
  const isActive = (a: string) => unitsWith(a).some((id) => touched.get(id)?.has(a));
  const isParked = (a: string) => unitsWith(a).some((id) => parked.get(id)?.has(a));
  // As a window it fills its grid cells; as the screen's bar it has a fixed height.
  const nudge = (a: string) => (delta: number) => engine.fire({ cmd: 'nudge_attribute', attribute: a, delta });

  // Phaser layer: the encoders edit the phaser in the phaser editor (MA3's Phaser layer).
  const ph = $derived(ui.encoderLayer === 'phaser' ? phaserEdit.phaser : null);

  // The Phaser layer is where phasers are made, as on MA3: turning it on
  // edits the programmer's phaser for the current feature (Position →
  // its Pan/Tilt phaser). With none there and fixtures selected, a new
  // phaser starts on the feature; it lives in the programmer until Store.
  async function phaserLayer() {
    ui.encoderLayer = 'phaser';
    if (phaserEdit.hasFeaturePhaser) { phaserEdit.chosen = null; return; }
    if (!selection.length) { ui.echo = { text: 'Select fixtures, then tap Phaser to start a phaser on them', error: false }; return; }
    try { await phaserEdit.startNew(); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  // ◀ ▶ step through the phaser presets; the picked one runs on the selection.
  async function stepPhaser(dir: number) {
    const next = phaserEdit.cycle(dir);
    if (next !== null && selection.length) engine.fire({ cmd: 'apply_preset', preset: next });
  }
  const pe = phaserEdit;
  // Fade / Delay layers (MA3): individual times per fixture. The first
  // encoder moves every selected fixture (Align shapes it), the second fans
  // the time across the selection by MAtricks so it ripples.
  const timeLayer = $derived(ui.encoderLayer === 'fade' || ui.encoderLayer === 'delay' ? ui.encoderLayer : null);
  const timeRange = $derived.by(() => {
    if (!timeLayer) return null;
    const t = prog?.timing ?? {};
    const vs = selection.map((f) => t[String(f)]?.[timeLayer] ?? 0);
    return vs.length ? { lo: Math.min(...vs), hi: Math.max(...vs), first: vs[0], last: vs[vs.length - 1] } : null;
  });
  const secs = (v: number) => `${+v.toFixed(2)} s`;
  const SECONDS = 5; // a full encoder turn (250 px) = 5 s
  const timeNudge = (fan: boolean) => (d: number) =>
    engine.fire({ cmd: 'nudge_timing', delay: timeLayer === 'delay', delta: d * SECONDS, fan });
  // Turns collected until one shape step (the Shape encoder).
  let shapeTurn = 0;
  const phEncoders = $derived.by(() => {
    if (!ph) return [];
    const from = ph.phase_from ?? 0, to = ph.phase_to ?? 0;
    const pct = (v: number) => `${Math.round(v * 100)} %`;
    const sel = pe.selStep, vals = pe.stepValues, pick = pe.pickedSteps, lab = pe.pickLabel, one = pick.length === 1 ? pick[0] : null;
    const avg = (v: number[]) => pick.reduce((a, i) => a + v[i], 0) / Math.max(1, pick.length);
    const shownV = avg(vals);
    // 2D: Pan and Tilt of the step side by side (board 19A); Transition leaves the bar.
    const twoD = pe.view === '2d' && pe.panTilt;
    const valueEnc = (a: string) => {
      const v = pe.valuesOf(a), x = avg(v);
      return { name: `${SHORT[a] ?? a} ${lab}`, value: pe.norm(x ?? 0), text: one === null ? `${pick.length} steps` : pe.pct(x),
        nudge: (d: number) => pe.nudgeStepValue(pe.relative ? d * pe.range * 2 : d, a) };
    };
    return [
      ...(twoD ? [valueEnc('Pan'), valueEnc('Tilt')] : [{ name: `${SHORT[pe.attr] ?? pe.attr} ${lab}`, value: pe.norm(shownV ?? 0), text: one === null ? `${pick.length} steps` : pe.pct(shownV),
        nudge: (d: number) => pe.nudgeStepValue(pe.relative ? d * pe.range * 2 : d) }]),
      { name: `Speed · ${speedText(ph, pe.speed).sec}`, value: Math.min(1, ph.bpm / 240), text: `${+ph.bpm.toFixed(1)} BPM`,
        nudge: (d: number) => phaserEdit.update((q) => { q.bpm = Math.max(0, Math.round((q.bpm + d * 120) * 2) / 2); }) },
      { name: 'Phase', value: Math.min(1, Math.abs(to - from) / 720), text: `${Math.round(from)} → ${Math.round(to)}`,
        nudge: (d: number) => phaserEdit.update((q) => { q.phase_to = Math.round((q.phase_to ?? 0) + d * 360); }) },
      // MA3 Width: % of a beat per step (200 % = two beats); All sets every step.
      { name: `Width ${lab}`, value: Math.min(1, (sel === null ? ph.width ?? 1 : stepWidth(ph, pick[0] ?? 0)) / 4),
        text: pct(sel === null ? ph.width ?? 1 : stepWidth(ph, pick[0] ?? 0)),
        nudge: (d: number) => phaserEdit.update((q) => {
          const r = (v: number) => Math.max(0.01, Math.min(16, Math.round((v + d) * 100) / 100));
          if (sel === null) { q.width = r(q.width ?? 1); for (const s of q.steps) delete s.width; }
          else for (const i of pick) q.steps[i].width = r(stepWidth(q, i));
        }) },
      ...(twoD ? [] : [{ name: 'Transition', value: ph.transition ?? 1, text: pct(ph.transition ?? 1),
        nudge: (d: number) => phaserEdit.update((q) => { q.transition = Math.max(0, Math.min(1, (q.transition ?? 1) + d)); }) }]),
      // MA3 Accel / Decel of the selected step (or All): -100 % smooth … 200 % abrupt.
      ...(['accel', 'decel'] as const).map((k) => {
        const v = pe.ease(k);
        return { name: `${k === 'accel' ? 'Accel' : 'Decel'} ${lab}`, value: (v + 1) / 3, text: `${Math.round(v * 100)} %`,
          nudge: (d: number) => pe.nudgeEase(k, d * 3) };
      }),
      // MA3 2.4 Shapes: turn to link the next / previous shape (all the way left = none).
      { name: 'Shape', value: pe.shape ? 0.5 : 0, text: pe.shape ? `${pe.shape.id} ${pe.shape.name}` : 'none',
        nudge: (d: number) => {
          const list = engine.show?.shapes ?? [];
          if (!list.length) return;
          shapeTurn += d;
          if (Math.abs(shapeTurn) < 0.05) return;
          const dir = Math.sign(shapeTurn); shapeTurn = 0;
          const at = list.findIndex((x) => x.id === pe.shape?.id);
          const next = at + dir;
          if (next < 0) { if (pe.shape) pe.unlinkShape(); return; }
          pe.linkShape(list[Math.min(list.length - 1, next)].id);
        } },
    ];
  });

  // This bar is the one controller encoders turn (not a window while the screen has its own bar).
  const turnedHere = $derived(!(inWindow && screens.screen.bars.encoderBar));
  // Controller encoders turn what is on the bar, left to right (lib/controller).
  // The screen's bar wins over an Encoder bar window.
  $effect(() => {
    const fns = ui.encoderLayer === 'phaser'
      ? phEncoders.map((e) => e.nudge)
      : encoders.slice(page * PER_PAGE, (page + 1) * PER_PAGE).map((a) => nudge(a));
    if (inWindow && screens.screen.bars.encoderBar) return;
    controller.encoders = fns;
    return () => { if (controller.encoders === fns) controller.encoders = []; };
  });
</script>

{#snippet fgButtons()}
  {#each FEATURE_GROUPS as g}
    {@const any = [...selAttrs].some((a) => groupOf(a) === g)}
    <button type="button" class="tile c {ui.featureGroup === g ? 'sel' : ''} {any || !selection.length ? '' : 'emp'}" onclick={() => { pickGroup(g); menu = null; }}>{g.name}{#if ui.featureGroup === g && pages > 1} <span class="pgn">{page + 1}/{pages}</span>{/if}</button>
  {/each}
{/snippet}
{#snippet layerButtons()}
  <button type="button" class="tile c {ui.encoderLayer === 'absolute' ? 'sel' : ''}" onclick={() => { ui.encoderLayer = 'absolute'; menu = null; }}>Absolute</button>
  <button type="button" class="tile c {ui.encoderLayer === 'phaser' ? 'sel' : ''}" onclick={() => { menu = null; phaserLayer(); }}>Phaser</button>
  <button type="button" class="tile c {ui.encoderLayer === 'fade' ? 'sel' : ''}" onclick={() => { ui.encoderLayer = 'fade'; menu = null; }}>Fade</button>
  <button type="button" class="tile c {ui.encoderLayer === 'delay' ? 'sel' : ''}" onclick={() => { ui.encoderLayer = 'delay'; menu = null; }}>Delay</button>
{/snippet}

<section class="win bar" class:inwin={inWindow} class:ph={!!ph} class:compact aria-label="Encoder bar" bind:clientWidth={W}>
  {#if ph}
    <!-- MA3 step bar: tap a step to pick it or drop it (several at once), ‹ › = one step, All; + adds one. -->
    <div class="stepbar">
      <button type="button" class="chip" aria-label="Previous phaser" onclick={() => stepPhaser(-1)}>◀</button>
      <span class="phn"><span class="m">Phaser {pe.label}</span> <span class="dim">{pe.name}</span></span>
      <button type="button" class="chip" aria-label="Next phaser" onclick={() => stepPhaser(1)}>▶</button>
      <span class="sep"></span>
      <button type="button" class="chip" aria-label="Previous step" onclick={() => pe.stepBy(-1)}>‹</button>
      <button type="button" class="chip st" class:on={pe.selStep === null} onclick={() => (pe.step = null)}>All</button>
      {#each ph.steps as _, i}
        <button type="button" class="chip st" class:on={pe.selStep !== null && pe.picked(i)} onclick={() => pe.togglePick(i)}>{i + 1}</button>
      {/each}
      <span class="m dim cnt">{pe.selStep === null ? '*' : pe.pickedSteps.length > 1 ? `${pe.selStep + 1}..` : pe.selStep + 1}/{ph.steps.length}</span>
      <button type="button" class="chip" aria-label="Next step" onclick={() => pe.stepBy(1)}>›</button>
      <button type="button" class="chip" aria-label="Add step" onclick={() => pe.addStep()}>+</button>
      <button type="button" class="chip" aria-label="Delete step" disabled={ph.steps.length <= 1 || pe.selStep === null} onclick={() => pe.deleteStep()}>−</button>
      <span class="sep"></span>
      <!-- MA3 Absolute / Relative layer: which layer the step value encoders edit. -->
      <button type="button" class="chip st" class:on={!pe.relative} onclick={() => (pe.layer = 'abs')}>Abs</button>
      <button type="button" class="chip st" class:on={pe.relative} onclick={() => (pe.layer = 'rel')}>Rel</button>
      <span class="sep"></span>
      <!-- MA3 Stomp: the selection's phasers stop and hold the value under them. -->
      <button type="button" class="chip" title="Stomp: stop the phasers on the selection, keep the static value" onclick={() => ui.run('Stomp')}>Stomp</button>
    </div>
  {/if}
  {#if compact}
    <div class="menus">
      <button type="button" class="tile c sel" aria-expanded={menu === 'fg'} onclick={() => (menu = menu === 'fg' ? null : 'fg')}>{ui.featureGroup.name}{#if pages > 1} <span class="pgn">{page + 1}/{pages}</span>{/if} ▾</button>
      <button type="button" class="tile c" class:sel={menu === 'layer'} aria-expanded={menu === 'layer'} onclick={() => (menu = menu === 'layer' ? null : 'layer')}>{ui.encoderLayer[0].toUpperCase() + ui.encoderLayer.slice(1)} ▾</button>
    </div>
    {#if menu === 'fg'}<div class="pick">{@render fgButtons()}</div>{/if}
    {#if menu === 'layer'}<div class="pick">{@render layerButtons()}</div>{/if}
  {/if}
  <div class="row" class:hide={compact && menu}>
  {#if !compact}<div class="fgs">{@render fgButtons()}</div>{/if}
  <div class="encs" class:seven={ui.encoderLayer === 'phaser' && !!ph} style={compact ? `grid-template-columns:repeat(${PER_PAGE},minmax(0,1fr))` : ''}>
    {#if timeLayer}
      {#if !selection.length}
        <div class="hint dim">Select fixtures to give them their own {timeLayer}.</div>
      {:else}
        {@const r = timeRange}
        {@const name = timeLayer === 'fade' ? 'Fade' : 'Delay'}
        <Encoder name={name} value={Math.min(1, (r?.hi ?? 0) / 10)} text={r && r.lo !== r.hi ? `${secs(r.lo)}–${secs(r.hi)}` : secs(r?.lo ?? 0)} active onNudge={timeNudge(false)} />
        <Encoder name="{name} fan" value={Math.min(1, Math.abs((r?.last ?? 0) - (r?.first ?? 0)) / 10)} text="{secs(r?.first ?? 0)} → {secs(r?.last ?? 0)}" active onNudge={timeNudge(true)} />
        <div class="hint dim tl">
          <button type="button" class="chip" onclick={() => engine.fire({ cmd: 'clear_timing', delay: timeLayer === 'delay' })}>Reset</button>
          Individual {timeLayer} per fixture: phasers ripple in by it, Store writes it into the cue. Align and MAtricks shape the fan.
        </div>
      {/if}
    {:else if ui.encoderLayer === 'phaser'}
      {#if !ph}
        <div class="hint dim">No phaser in the programmer. Select fixtures and tap Phaser to start a new one, or pick one with ◀ ▶ in the phaser pool.</div>
      {:else}
        {#each phEncoders as e, i (e.name)}
          <Encoder name={e.name} value={e.value} text={e.text} active onNudge={e.nudge} turned={turnedHere && controller.turned === i + 1} />
        {/each}
      {/if}
    {:else if !selection.length}
      <div class="hint dim">Select fixtures or a group to get encoders.</div>
    {:else if !encoders.length}
      <div class="hint dim">The selection has no {ui.featureGroup.name} attributes.</div>
    {:else}
      {#each encoders.slice(page * PER_PAGE, (page + 1) * PER_PAGE) as a, i (a)}
        <Encoder name={SHORT[a] ?? a} value={valueOf(a)} format={formatOf(a)} active={isActive(a)} inactive={isParked(a)} onNudge={nudge(a)} turned={turnedHere && controller.turned === i + 1} />
      {/each}
    {/if}
  </div>
  {#if !compact}<div class="layers">{@render layerButtons()}</div>{/if}
  </div>
</section>

<style>
  .bar { height: 92px; flex: none; flex-direction: column; gap: 2px; padding: 3px; }
  .bar.ph { height: calc(92px + var(--chip-h) + 4px); }
  .bar.inwin { height: 100%; border: 0; }
  .row { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .bar.inwin .row { flex-wrap: wrap; align-content: flex-start; }
  .stepbar { flex: none; display: flex; align-items: center; gap: 2px; overflow-x: auto; white-space: nowrap; }
  .stepbar .sep { width: 10px; flex: none; }
  .stepbar .cnt { font-size: 11px; padding: 0 4px; }
  .st.on { background: var(--phaser, #a070e0); color: #fff; border-color: transparent; }
  .fgs { width: 370px; flex: none; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 2px; }
  .fgs .tile { height: 41px; }
  .encs { flex: 1; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; }
  .encs.seven { grid-template-columns: repeat(7, minmax(0, 1fr)); }
  .layers { width: 170px; flex: none; display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 2px; }
  .tl { grid-column: 3 / -1; font-size: 11px; display: flex; align-items: center; gap: 8px; }
  .phn { padding: 0 6px; font-size: 11px; overflow: hidden; white-space: nowrap; max-width: 220px; text-overflow: ellipsis; }
  .chip { height: var(--chip-h); min-width: 30px; padding: 0 6px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; flex: none; }
  .pgn { font-family: var(--mono); font-size: 10px; opacity: .8; }
  .hint { grid-column: 1 / -1; align-self: center; padding: 0 12px; }
  .menus { flex: none; display: grid; grid-template-columns: 1fr 1fr; gap: 2px; }
  .menus .tile { height: 36px; }
  .pick { flex: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(90px, 1fr)); gap: 2px; }
  .pick .tile { height: 40px; }
  .bar.compact .row { flex-wrap: nowrap; }
  .bar.compact .encs { min-height: 60px; }
  .bar.compact .tl { grid-column: 1 / -1; }
  .row.hide { display: none; }
</style>
