<script lang="ts">
  // A knob in a controller strip (Menu > Surfaces, Playbacks window):
  // either its own executor (a knob that does the fader function: Master,
  // X-Fade, Rate, Speed, Temp, and its key) or a second function of the
  // strip's executor (`second`: Speed / Rate of its sequence, or its
  // master). Drag up/down or the wheel turns it.
  // look 'dial': MA3 look, round knob with the value arc, key under it.
  // look 'tile': encoder-bar look, small ring left, number / name / value
  // right, the key as a strip at the bottom.
  import { engine } from '../lib/engine.svelte';
  import { execKeys, keyLabel, type ExecView } from '../lib/executors';
  import { screenKey } from '../lib/cueList.svelte';
  import { startDrag, type Drag } from '../lib/drag';
  import { latest } from '../lib/frame';
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  import ExecBody from './ExecBody.svelte';
  import { modeFor } from '../lib/execDisplay';
  import { executorMenu, isMenuPress, openExecutor } from '../lib/executorPopup';
  import { holdAction } from '../lib/swipey.svelte';
  import { displayTap, holdsTap } from '../lib/execTap';
  // MA3: with a command typed (Delete, Store, Edit …) touching the knob or its key completes it with this executor.
  const typing = () => !!ui.line.trim() || !!ui.pick;
  const words = () => `Executor ${x.exec?.fixed ? x.exec.page : page}.${x.slot}`;

  // second: the knob is a second function of the same executor: no key,
  // the function name instead of the executor's number and name.
  // fader: a fader shown as a tile (Labels display): the little icon is a fader, not a knob.
  let { x, page, look = 'dial', size = 'L', second, noKey = false, fader = false, bare = false }: { x: ExecView; page: number; look?: 'dial' | 'tile'; size?: 'L' | 'M' | 'S'; noKey?: boolean; fader?: boolean; bare?: boolean;
    second?: { fn: string; value: number; text: (v: number) => string; set: (v: number) => void } } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty' && (!second || x.isSequence));
  const FN: Record<string, string> = { master: 'MST', crossfade: 'XF', rate: 'RATE', speed: 'SPD', temp: 'TMP' };
  const fn = $derived(!e ? '' : typeof e.assignment === 'object' && 'speed_master' in e.assignment ? 'SPEED' : FN[e.fader] ?? 'MST');
  const key = $derived(keyLabel(execKeys(e)[0]));
  let held = $state<number | null>(null);
  let pressed = $state(false);
  const v = $derived(held ?? (second ? second.value : x.level));
  const out = latest((val: number) => (second ? second.set(val) : engine.fire({ cmd: 'fader', page, slot: x.slot, value: val })));
  let drag: Drag | null = null;
  let start = { y: 0, v: 0 };
  // Turns (Executor settings): turning fires key functions per step
  // (e.g. Go- / Go+), or with the key held the hold layer.
  const layer = $derived(second || !e?.turns ? null : pressed && e.turns.hold ? e.turns.hold : e.turns.turn ?? null);
  const stepping = $derived(layer?.kind === 'keys');
  // Touch: hold the knob still (no drag) to open its settings, like holding
  // a fader's label (MA3 long-press = editor). A mouse right-clicks.
  // Display tap (Executor settings > Display > Tap): a tap that does not
  // move the knob fires it (Select by default). Flash / Temp / Swap act
  // while held, so the body then neither drags nor opens the settings.
  const tap = displayTap(() => (second ? null : e), words);
  const tapHolds = $derived(!second && holdsTap(engine.show, e));
  const settings = $derived(e && !second && rights.canProgram && !tapHolds ? () => openExecutor(e.id) : null);
  let t0 = 0, moved = false;
  const isTap = (ev: PointerEvent | null, cancelled: boolean) => !second && !cancelled && !!ev && !moved && performance.now() - t0 < 450;
  const turn = (steps: number) => e && engine.fire({ cmd: 'exec_turn', executor: e.id, steps });
  function down(ev: PointerEvent) {
    if (isMenuPress(ev)) return;
    if (typing() && !second) { ui.object(words()); return; }
    if (!on || drag || ev.button !== 0) return;
    t0 = performance.now(); moved = false;
    const y00 = ev.clientY;
    if (tapHolds) {
      tap.down(ev);
      drag = startDrag(ev.currentTarget as Element, ev, { end: () => { tap.up(); drag = null; } });
      return;
    }
    if (stepping) {
      let done = 0;
      const y0 = ev.clientY;
      drag = startDrag(ev.currentTarget as Element, ev, {
        move: (m) => { if (Math.abs(m.clientY - y00) > 4) moved = true; const n = Math.trunc((y0 - m.clientY) / 28); if (n !== done) { turn(n - done); done = n; } },
        end: (m, c) => { drag = null; if (isTap(m, c)) tap.click(); },
      });
      return;
    }
    if (pressed && e?.turns?.hold) turn(0); // moving the value with the key held uses up its tap
    start = { y: ev.clientY, v }; held = v;
    drag = startDrag(ev.currentTarget as Element, ev, {
      move: (m) => { if (Math.abs(m.clientY - y00) > 4) moved = true; if (!moved) return; held = Math.max(0, Math.min(1, start.v + (start.y - m.clientY) / 160)); out.push(held); },
      end: (m, c) => { out.flush(); held = null; drag = null; if (isTap(m, c)) tap.click(); },
    });
  }
  function wheel(ev: WheelEvent) {
    if (!on) return;
    ev.preventDefault();
    if (stepping) { turn(ev.deltaY < 0 ? 1 : -1); return; }
    const n = Math.max(0, Math.min(1, v - Math.sign(ev.deltaY) * 0.02));
    if (second) second.set(n); else engine.fire({ cmd: 'fader', page, slot: x.slot, value: n });
  }
  function kdown(ev: PointerEvent) { if (isMenuPress(ev)) return; if (typing()) { ui.object(words()); return; } if (!e || !on) return; if (screenKey(e, execKeys(e)[0], (ev.currentTarget as Element).getBoundingClientRect())) return; pressed = true; engine.fire({ cmd: 'executor_key', executor: e.id, key: 0, pressed: true }); }
  function kup() { if (!e || !pressed) return; pressed = false; engine.fire({ cmd: 'executor_key', executor: e.id, key: 0, pressed: false }); }

  // PROTOTYPE: look variant for the screenshot round (localStorage pult.faderLook).
  const flat = (() => { try { return localStorage.getItem('pult.faderLook') ?? ''; } catch { return ''; } })();
  const endDot = (r: number, frac: number) => { const a = (225 * Math.PI) / 180 - frac * 1.5 * Math.PI; return { x: 50 + r * Math.cos(a), y: 50 - r * Math.sin(a) }; };
  // Pie from 12 o'clock clockwise (look C).
  function pie(r: number, frac: number) {
    if (frac >= 0.999) return `M 50 ${50 - r} A ${r} ${r} 0 1 1 49.99 ${50 - r} Z`;
    const a = frac * 2 * Math.PI;
    return `M 50 50 L 50 ${50 - r} A ${r} ${r} 0 ${frac > 0.5 ? 1 : 0} 1 ${50 + r * Math.sin(a)} ${50 - r * Math.cos(a)} Z`;
  }
  // Arc from 225° (7 o'clock) clockwise to -45° (5 o'clock): 270° sweep.
  function arc(r: number, frac: number) {
    const a0 = (225 * Math.PI) / 180, a1 = a0 - frac * 1.5 * Math.PI;
    const p = (a: number) => `${50 + r * Math.cos(a)} ${50 - r * Math.sin(a)}`;
    return `M ${p(a0)} A ${r} ${r} 0 ${frac > 2 / 3 ? 1 : 0} 1 ${p(a1)}`;
  }
  // A dial needs room for the number, the dial and the key: shorter tiles draw as a tile.
  let h = $state(0);
  let kw = $state(0);
  // Narrow tiles: the icon gets its own row at the bottom.
  const slim = $derived(kw > 0 && kw < 70 && !(h > 0 && h < 40));
  // bare: in a spread whose display is on another executor: number, function, value and the control only.
  const mode = $derived(second || bare ? 'name' : modeFor(engine.show, x));
  const stack = $derived(mode !== 'name');
  const pct = $derived(second ? second.text(v) : `${Math.round(v * 100)}%`);
  const col = $derived(x.running ? 'var(--run)' : '#e2b93b');
</script>

{#if look === 'dial' && !(h > 0 && h < (stack && mode !== 'value' ? 150 : 100))}
  <div class="kd" class:sel={!second && !!e && ui.selectedExecutor === e.id} bind:clientHeight={h} class:s={size === 'S'} class:off={!on} data-kslot={x.slot} role="group" oncontextmenu={(ev) => executorMenu(ev, e && !second && rights.canProgram ? e.id : null)}>
    <div class="lab" role="button" tabindex="-1" use:holdAction={settings} onclick={() => !second && tap.click()} onpointerdown={(ev) => !second && tap.down(ev)} onpointerup={tap.up} onpointerleave={tap.up} onpointercancel={tap.up} onkeydown={() => {}}>{#if second}<div class="top"><span class="m fn2">{on ? second.fn : ''}</span>{#if on}<span class="m pc2">{pct}</span>{/if}</div>
    {:else}<div class="top"><span class="m num">{page}.{x.slot}</span>{#if on && size !== 'S'}<span class="m fnk">{fn}</span><span class="m pc2">{pct}</span>{/if}</div>
      {#if size !== 'S' && !bare}<div class="nmr">{x.name}</div>{/if}
      {#if stack && mode !== 'value'}<div class="stk"><ExecBody {x} {mode} small /></div>{/if}{/if}</div>
    <div class="dial" role="slider" tabindex="-1" aria-label="Knob {page}.{x.slot}" aria-valuenow={Math.round(v * 100)} onpointerdown={down} onwheel={wheel} use:holdAction={settings}>
      <svg viewBox="0 0 100 100">
        <path d={arc(40, 1)} class="track" />
        {#if on}<path d={arc(40, Math.max(0.001, v))} style="stroke:{col}" class="val" />{/if}
        {#if !flat}<circle cx="50" cy="50" r="29" class="cap" />
        {#if on}<line x1="50" y1="50" x2={50 + 26 * Math.cos((225 - v * 270) * Math.PI / 180)} y2={50 - 26 * Math.sin((225 - v * 270) * Math.PI / 180)} class="ptr" />{/if}
        {:else if on}{#if flat === 'B'}{@const d = endDot(40, v)}<circle cx={d.x} cy={d.y} r="7" class="dot" />{/if}<text x="50" y="57" class="vt">{Math.round(v * 100)}</text>{/if}
      </svg>
    </div>
    {#if !second && !noKey}<button type="button" class="tile c key" class:sel={pressed} class:run={x.running && key === 'Go+'} class:dis={!on}
      onpointerdown={kdown} onpointerup={kup} onpointerleave={kup} onpointercancel={kup}>{key}</button>{/if}
  </div>
{:else}
  <!-- Tile: header (number, function, value), name, a level bar; the key
       only when there is room. Works from one slim row up. -->
  <div class="kt" bind:clientHeight={h} bind:clientWidth={kw} class:tiny={h > 0 && h < 40} class:off={!on} class:run={x.running} class:sel={!second && !!e && ui.selectedExecutor === e.id} data-kslot={x.slot} role="group" oncontextmenu={(ev) => executorMenu(ev, e && !second && rights.canProgram ? e.id : null)}>
    <div class="body" role="slider" tabindex="-1" aria-label="Knob {page}.{x.slot}" aria-valuenow={Math.round(v * 100)} onpointerdown={down} onwheel={wheel} use:holdAction={settings}>
      <div class="hd">
        {#if second}<span class="m fn2">{on ? second.fn : ''}</span>
        {:else}<span class="m num">{kw > 0 && kw < 70 ? x.slot : `${page}.${x.slot}`}</span>{#if h > 0 && h < 40 && !bare}<span class="nm1">{x.name}</span>{:else if on}<span class="m fn">{fn}</span>{/if}{/if}
        {#if !slim && !(mode === 'value' && !(h > 0 && h < 40))}{@render icon()}{/if}
      </div>
      {#if !second && !bare && !(h > 0 && h < 40)}
        <span class="name">{x.name || ' '}</span>
        {#if mode === 'value' && !fader && !slim}<div class="bigk"><svg viewBox="0 0 100 100"><path d={arc(40, 1)} class="track" />{#if on}<path d={arc(40, Math.max(0.001, v))} style="stroke:{col}" class="val" />{/if}</svg><span class="m bp">{on ? pct : ''}</span></div>
        {:else if mode === 'value' && !slim}<ExecBody {x} {mode} small />
        {:else if mode === 'value'}<span class="m inf">{on ? pct : ''}</span>
        {:else if stack}<ExecBody {x} {mode} small />{:else if x.info && x.isSequence}<span class="inf">{x.info}</span>{/if}
      {/if}
      {#if slim}<div class="iconrow">{@render icon()}</div>{/if}
    </div>
    {#if !second && !noKey && !(h > 0 && h < 64)}<button type="button" class="key" class:sel={pressed} class:dis={!on}
      onpointerdown={kdown} onpointerup={kup} onpointerleave={kup} onpointercancel={kup}>{key}</button>{/if}
  </div>
{/if}

{#snippet icon()}
        <!-- The value as a little knob (or fader): drag the tile up / down (or the wheel) moves it. -->
        {#if fader}
          <svg viewBox="0 0 40 100" class="mini mf" role="img" aria-label={on ? pct : 'empty'}><title>{on ? pct : ''}</title><rect x="17" y="6" width="6" height="88" rx="3" class="ft" />{#if on}<rect x="17" y={94 - v * 88} width="6" height={v * 88} rx="3" style="fill:{col}" /><rect x="6" y={88 - v * 76} width="28" height="12" rx="2" class="fk" />{/if}</svg>
        {:else if flat === 'C'}<svg viewBox="0 0 100 100" class="mini fl" role="img" aria-label={on ? pct : 'empty'}><title>{on ? pct : ''}</title>
          <circle cx="50" cy="50" r="42" class="pt" />{#if on}<path d={pie(42, v)} style="fill:{col}" />{/if}</svg>
        {:else if flat}<svg viewBox="0 0 100 100" class="mini fl" role="img" aria-label={on ? pct : 'empty'}><title>{on ? pct : ''}</title>
          <path d={arc(38, 1)} class="track" />
          {#if on}<path d={arc(38, Math.max(0.001, v))} style="stroke:{col}" class="val" />{#if flat === 'B'}{@const d = endDot(38, v)}<circle cx={d.x} cy={d.y} r="11" style="fill:#eee" />{/if}{/if}</svg>
        {:else}<svg viewBox="0 0 100 100" class="mini" role="img" aria-label={on ? pct : 'empty'}><title>{on ? pct : ''}</title>
          <path d={arc(40, 1)} class="track" />
          {#if on}<path d={arc(40, Math.max(0.001, v))} style="stroke:{col}" class="val" />{/if}
          <circle cx="50" cy="50" r="24" class="cap" />
          {#if on}<line x1="50" y1="50" x2={50 + 20 * Math.cos((225 - v * 270) * Math.PI / 180)} y2={50 - 20 * Math.sin((225 - v * 270) * Math.PI / 180)} class="ptr" />{/if}
        </svg>{/if}
{/snippet}

<style>
  .num { font-size: 9px; color: var(--dim); }
  .name { font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: #e0e0e0; }
  .track { fill: none; stroke: #2c2c2c; stroke-width: 9; stroke-linecap: round; }
  .val { fill: none; stroke-width: 9; stroke-linecap: round; }
  /* dial */
  .kd { flex: 1; min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 2px; background: #141414; border: 1px solid var(--tile-line); border-radius: 2px; padding: 2px; }
  .kd.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .kd .lab { flex: none; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .kd .top { display: flex; gap: 6px; align-items: baseline; min-width: 0; padding: 0 3px; height: 14px; }
  .kd .dial { position: relative; flex: 1 1 0; min-height: 0; overflow: hidden; display: flex; justify-content: center; align-items: center; touch-action: none; cursor: ns-resize; }
  .kd svg { height: 100%; max-height: 92px; max-width: 100%; aspect-ratio: 1; }
  .kd .key { flex: none; }
  .kd .fnk { font-size: 9px; color: #c9b36a; }
  .kd .nmr { flex: none; padding: 0 3px; font-size: 13px; font-weight: 600; color: #eee; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; line-height: 1.2; }
  .pc2 { font-size: 10px; color: #e2b93b; margin-left: auto; }
  .fn2 { font-size: 10px; color: #c9b36a; letter-spacing: .02em; }
  .kd .cap { fill: #262626; stroke: #333; stroke-width: 1.5; }
  .kd .ptr { stroke: #ddd; stroke-width: 4; stroke-linecap: round; }
  .kd .key { height: 46px; font-size: 11px; touch-action: none; } /* as tall as a fader's key */
  .kd .key.dis { color: #8a8a8a; }
  .kd.off .dial { cursor: default; }
  .kd.off .top, .kd.off .dial { opacity: .55; }
  .kd.s .top { height: 12px; }
  .kd.s .key { height: 22px; font-size: 9px; }
  .kd.s .num { font-size: 8px; }
  /* tile */
  .kt { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: #1b1b1b; border: 1px solid var(--tile-line); border-radius: 2px; overflow: hidden; }
  .kt.run { border-top: 2px solid var(--run); }
  .kt.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .kt .body { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; padding: 3px 5px 4px; touch-action: none; cursor: ns-resize; overflow: hidden; }
  .kt .hd { display: flex; align-items: center; gap: 5px; min-width: 0; line-height: 1.2; flex: none; }
  .kt .mini { margin-left: auto; width: 22px; height: 22px; flex: none; align-self: center; }
  .kt .mini .val, .kt .mini .track { stroke-width: 12; }
  .kt .mini .cap { fill: #262626; stroke: #3a3a3a; stroke-width: 3; }
  .kt .mini .ptr { stroke: #ddd; stroke-width: 9; stroke-linecap: round; }
  .kt.tiny .mini { width: 18px; height: 18px; }
  .kt .mini.mf { width: 12px; }
  .kt .mini.fl .val, .kt .mini.fl .track { stroke-width: 16; stroke-linecap: butt; }
  .kt .mini .pt { fill: #2c2c2c; }
  .kd .dot { fill: #eee; }
  .kd .vt { fill: #e8e8e8; font-size: 20px; text-anchor: middle; font-family: var(--mono); }
  .kt .mf .ft { fill: #2c2c2c; }
  .kt .mf .fk { fill: #cfcfcf; }
  .kt .bigk { flex: 1; min-height: 0; position: relative; display: flex; justify-content: center; align-items: center; }
  .kt .bigk svg { height: 100%; max-height: 90px; max-width: 100%; aspect-ratio: 1; }
  .kt .bigk .bp { position: absolute; font-size: 12px; color: #e8e8e8; }
  .kt .iconrow { margin-top: auto; display: flex; justify-content: center; flex: none; }
  .kt .iconrow .mini { margin: 0; }
  .kt .nm1 { font-size: 11px; color: #e0e0e0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .kt .name { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; white-space: normal; font-size: 12px; line-height: 1.2; flex: none; overflow: hidden; }
  .kt .inf { font-size: 9px; color: #a8a8a8; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: none; }
  .kt.tiny .body { justify-content: center; padding: 1px 5px 3px; }
  .kt .fn { color: #c9b36a; font-size: 9px; }
  .kt .key { height: 26px; flex: none; border: 0; border-top: 1px solid #2a2a2a; background: #232323; color: #ddd; font-size: 11px; touch-action: none; }
  .kt .key.sel { background: var(--sel-bg); }
  .kt .key.dis { color: #888; }
  .kt.off .hd, .kt.off .name { opacity: .55; }
  .kt.off .body { cursor: default; }
</style>
