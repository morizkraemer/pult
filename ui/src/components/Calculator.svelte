<script lang="ts">
  // MA3 Calculator pop-up (boards A and C on the calculator canvas): title
  // [layer] Edit <name> [range], the input with the value selected, the
  // number pad, MA3's function keys, Please, a readout button and the
  // Specials / Presets / Channel sets tabs. It sizes to the screen: large has
  // the tabs beside the pad, medium under it, small behind More.
  import { clearCloses } from '../lib/popups.svelte';
  import { calc, type CalcKey } from '../lib/calc.svelte';
  import { untrack } from 'svelte';
  import { flipSign, formatTime, numberAt, parseCalc, TIME_READOUTS, type TimeReadout } from '../lib/calcParse';
  import { stepper } from '../lib/focus.svelte';
  import GoboDisc from './GoboDisc.svelte';
  import Icon from './Icon.svelte';

  const r = $derived(calc.req);
  let input = $state<HTMLInputElement | null>(null);
  let text = $state('');
  let ro = $state(0);
  let timeRo = $state<TimeReadout>('s');
  let tab = $state<'specials' | 'presets' | 'sets'>('specials');
  let more = $state(false);
  let W = $state(typeof window === 'undefined' ? 1200 : window.innerWidth);
  let H = $state(typeof window === 'undefined' ? 800 : window.innerHeight);
  const size = $derived(W >= 900 && H >= 600 ? 'large' : W >= 480 && H >= 480 ? 'medium' : 'small');

  const tabs = $derived(r ? ([
    ['specials', 'Specials', r.specials],
    ['presets', 'Presets', r.presets],
    ['sets', 'Channel sets', r.channelSets],
  ] as const).filter(([, , l]) => l && l.length) : []);
  const keysOf = (t: string): CalcKey[] => (t === 'specials' ? r?.specials : t === 'presets' ? r?.presets : r?.channelSets) ?? [];

  const trim = (v: number) => String(+v.toFixed(3));
  function shown(v: number | null): string {
    if (v === null || !r) return '';
    if (r.kind === 'time') return formatTime(v, timeRo);
    const R = r.readouts?.[ro];
    return trim(R ? R.to(v) : v);
  }

  // Opened on a tap's release, that tap's own click lands on the veil: only a press that began there closes.
  let veilDown = false;

  // A new request: fresh text with the value selected, first tab.
  $effect(() => {
    const q = r;
    if (!q) return;
    untrack(() => {
      veilDown = false;
      ro = 0; timeRo = 's'; more = false;
      tab = tabs[0]?.[0] ?? 'specials';
      text = q.text ?? shown(q.value);
    });
    queueMicrotask(() => { input?.focus(); input?.select(); });
  });

  function readout() {
    if (!r) return;
    // What is typed so far, each number of it, in the next readout.
    const was = r.readouts?.[ro];
    if (r.kind === 'time') timeRo = TIME_READOUTS[(TIME_READOUTS.indexOf(timeRo) + 1) % TIME_READOUTS.length];
    else if (r.readouts?.length) ro = (ro + 1) % r.readouts.length;
    const parts = text.split(/(\s*thru\s*|\/)/i).map((s, i) => {
      if (i % 2 || !s.trim()) return s;
      const p = parseCalc(s, { kind: r.kind });
      // "% 50" scales the old value, the same in every readout.
      if (/^\s*%/.test(s) || !p.ok) return s;
      return shown(was ? was.from(p.value) : p.value);
    });
    text = parts.join('');
    calc.error = '';
    queueMicrotask(() => { input?.focus(); input?.select(); });
  }
  const roLabel = $derived(r?.kind === 'time' ? timeRo : r?.readouts?.[ro]?.label ?? r?.unit ?? '');

  // Key presses edit at the cursor, like MA3's keys.
  function sel(): [number, number] {
    const a = input?.selectionStart ?? text.length, b = input?.selectionEnd ?? text.length;
    return [a, b];
  }
  function put(s: string) {
    const [a, b] = sel();
    text = text.slice(0, a) + s + text.slice(b);
    calc.error = '';
    caret(a + s.length);
  }
  function caret(p: number) {
    queueMicrotask(() => { input?.focus(); input?.setSelectionRange(p, p); });
  }
  function back() {
    calc.error = '';
    const [a, b] = sel();
    if (a !== b) { text = text.slice(0, a) + text.slice(b); caret(a); }
    else if (a > 0) { text = text.slice(0, a - 1) + text.slice(a); caret(a - 1); }
  }
  function del() {
    calc.error = '';
    const [a, b] = sel();
    if (a !== b) { text = text.slice(0, a) + text.slice(b); caret(a); }
    else { text = text.slice(0, a) + text.slice(a + 1); caret(a); }
  }
  function move(d: number) { const [a] = sel(); caret(Math.max(0, Math.min(text.length, a + d))); }
  function clear() { text = ''; calc.error = ''; caret(0); }
  function sign() {
    if (r?.typed) return; // an address has no sign
    const f = flipSign(text, sel()[1]);
    text = f.text; caret(f.at);
    calc.error = '';
  }
  // With the whole value selected (as it opens) Thru goes on from it: 50 Thru …
  const thru = () => { const [a, b] = sel(); if (a === 0 && b === text.length) input?.setSelectionRange(b, b); put(' Thru '); };
  function please() { calc.submit(text, ro); }
  // A controller (browse encoder) steps the typed number; its push is Please.
  const steps = stepper(0.01);
  function nudge(d: number) {
    if (!r) return;
    const n = steps(d);
    if (!n) return;
    if (r.typed) { text = r.typed.step(text, n); calc.error = ''; return; }
    // The number the cursor is in: one side of a Thru or an in/out split.
    const { from, to } = numberAt(text, sel()[0]);
    const old = text.slice(from, to), res = parseCalc(old, { kind: r.kind });
    if (old && !res.ok) return; // half typed: leave it
    const by = r.kind === 'time' ? 0.1 : 1;
    const v = Math.round(((res.ok ? res.value : 0) + n * by) * 1000) / 1000;
    const now = r.kind === 'time' ? formatTime(Math.max(0, v), timeRo) : String(v);
    text = text.slice(0, from) + now + text.slice(to);
    calc.error = '';
    // Selected, so typing replaces it and the next step finds it again.
    queueMicrotask(() => { input?.focus(); input?.setSelectionRange(from, from + now.length); });
  }
  $effect(() => {
    calc.please = please; calc.nudge = nudge;
    return () => { calc.please = null; calc.nudge = null; };
  });

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); please(); }
    else if (e.key === 'Escape') { e.preventDefault(); calc.close(); }
    // MA3: keyboard shortcuts are off in the calculator, except T = Thru.
    else if ((e.key === 't' || e.key === 'T') && !e.metaKey && !e.ctrlKey) { e.preventDefault(); if (r?.thru) thru(); }
    // - after a number flips it like the +/- key; over a selected value it starts a new one.
    else if (e.key === '-' && !e.metaKey && !e.ctrlKey && !r?.typed && sel()[0] === sel()[1]) { e.preventDefault(); sign(); }
    // The decimal key of a German keyboard.
    else if (e.key === ',') { e.preventDefault(); put('.'); }
    else if (r?.kind === 'time' && /^[dhmsf]$/i.test(e.key) && !e.metaKey && !e.ctrlKey) { e.preventDefault(); put(e.key.toUpperCase()); }
  }
  function special(k: CalcKey) { calc.close(); k.run(); }

  // Placement: next to what opened it, inside the screen.
  let el = $state<HTMLDivElement | null>(null);
  let pos = $state({ left: 0, top: 0 });
  $effect(() => {
    void r; void size; void more;
    if (!el || !r) return;
    const w = el.offsetWidth, h = el.offsetHeight, a = r.anchor;
    let left = (W - w) / 2, top = (H - h) / 2;
    if (a && size !== 'small') {
      left = a.left + a.width / 2 - w / 2;
      top = a.top - h - 8 >= 0 ? a.top - h - 8 : a.bottom + 8;
      if (top + h > H) top = H - h - 8;
    }
    pos = { left: Math.max(8, Math.min(W - w - 8, left)), top: Math.max(8, top) };
  });

  const u = $derived(r?.unit ? ` ${r.unit}` : '');
  // The limits in the readout that is typed in (DMX: 0 … 255).
  const lim = (v: number) => { const R = r?.readouts?.[ro]; return R ? trim(R.to(v)) : v; };
  const u2 = $derived(r?.readouts?.[ro] ? '' : u);
  const range = $derived(!r ? '' : r.min !== undefined && r.max !== undefined ? `[${lim(r.min)} … ${lim(r.max)}${u2}]`
    : r.max !== undefined ? `[up to ${lim(r.max)}${u2}]` : r.unit ? `[${r.unit}]` : '');
  const NUM = ['7', '8', '9', '4', '5', '6', '1', '2', '3', '0', '.'];
  clearCloses(() => !!r, () => calc.close(), true);
</script>

<svelte:window bind:innerWidth={W} bind:innerHeight={H} />

{#if r}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) calc.close(); }}></div>
  <!-- Keys leave the caret in the value, so a hardware keyboard keeps typing there. -->
  <div class="calc {size}" class:notabs={!tabs.length} bind:this={el} style="left:{pos.left}px;top:{pos.top}px" role="dialog" aria-label="Calculator: {r.title}"
    onmousedown={(e) => { if (e.target !== input) e.preventDefault(); }}>
    <div class="ct">
      {#if r.layer && size !== 'small'}<span class="dim">[{r.layer}]</span>{/if}
      <b>{size === 'small' ? r.title : `Edit ${r.title}`}</b>
      {#if range}<span class="dim m">{range}</span>{/if}
      {#if r.context && size === 'large'}<span class="dim m ctx">· {r.context}</span>{/if}
      <button type="button" class="x" aria-label="Close" onclick={() => calc.close()}><Icon n="close" /></button>
    </div>
    <div class="inrow">
      {#if r.kind === 'time' || (r.readouts?.length ?? 0) > 1}
        <button type="button" class="ro" onclick={readout} title="Readout: tap to change">{roLabel}{#if size === 'large'}<small>readout</small>{/if}</button>
      {/if}
      <input bind:this={input} class="in m" bind:value={text} inputmode="none" autocomplete="off" spellcheck="false"
        aria-label="Value" data-osk="off" onkeydown={key} oninput={() => (calc.error = '')} data-calc="off" />
    </div>
    {#if calc.error}<div class="err m">{calc.error}</div>{/if}
    <div class="body">
      {#if !(size === 'small' && more)}
        <div class="pad">
          <div class="np">
            {#each NUM as n}<button type="button" class="k" onclick={() => put(n)}>{n}</button>{/each}
            {#if size === 'small'}<button type="button" class="k f" onclick={back}>Back</button>
            {:else}<button type="button" class="k th" disabled={!r.thru} onclick={thru} title={r.thru ? 'Spread over the selection' : 'No spread here'}>Thru</button>{/if}
          </div>
          {#if r.kind === 'time'}
            <div class="units" class:split={!!r.split}>{#each ['D', 'H', 'M', 'S', 'F'] as u}<button type="button" class="k f" onclick={() => put(u)}>{u}</button>{/each}{#if r.split}<button type="button" class="k sl" onclick={() => put('/')} title="In/out split: 0/5 = in 0 s, out 5 s">/</button>{/if}</div>
          {/if}
        </div>
      {/if}
      {#if size === 'large'}
        <div class="fk">
          <button type="button" class="k f" onclick={back}>Back</button><button type="button" class="k f" onclick={del}>Del</button>
          <button type="button" class="k f" onclick={() => caret(0)}>Home</button><button type="button" class="k f" onclick={() => caret(text.length)}>End</button>
          <button type="button" class="k f" onclick={() => move(-1)} aria-label="Cursor left"><Icon n="left" /></button><button type="button" class="k f" onclick={() => move(1)} aria-label="Cursor right"><Icon n="right" /></button>
          <button type="button" class="k f" disabled={!!r.typed} onclick={sign}>+/−</button><button type="button" class="k f" onclick={() => put('%')}>%</button>
          <button type="button" class="k f" onclick={() => put('=')}>=</button><button type="button" class="k f" onclick={clear}>Clear</button>
          <button type="button" class="k pl" onclick={please}>Please</button>
        </div>
      {:else if size === 'medium'}
        <div class="fk med">
          <button type="button" class="k f" onclick={back}>Back</button>
          <button type="button" class="k f" onclick={clear}>Clear</button>
          <button type="button" class="k f" disabled={!!r.typed} onclick={sign}>+/−</button>
          <button type="button" class="k f" onclick={() => put('%')}>%</button>
          <button type="button" class="k pl" onclick={please}>Please</button>
        </div>
      {/if}
      {#if tabs.length && (size === 'large' || size === 'medium' || more)}
        <div class="side">
          <div class="tabs">{#each tabs as [id, name]}<button type="button" class="tab" class:on={tab === id} onclick={() => (tab = id)}>{name}</button>{/each}</div>
          <div class="tp">{#each keysOf(tab) as k}<button type="button" class="k sp" class:img={k.image} onclick={() => special(k)}>{#if k.image}<GoboDisc src={k.image} size={32} /><span class="st">{#if k.sub}<small>{k.sub}</small>{/if}{k.label}</span>{:else}{#if k.sub}<small>{k.sub}</small>{/if}{k.label}{/if}</button>{/each}</div>
        </div>
      {/if}
    </div>
    {#if size === 'small'}
      <div class="sm">
        {#if !more}<button type="button" class="k f" disabled={!!r.typed} onclick={sign}>+/−</button>{/if}
        {#if tabs.length || r.thru}<button type="button" class="k f" onclick={() => (more = !more)}>{more ? 'Pad' : 'More'}</button>{/if}
        {#if more && r.thru}<button type="button" class="k th" onclick={thru}>Thru</button>{/if}
        <button type="button" class="k pl" onclick={please}>Please</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 60; background: rgba(0, 0, 0, .25); }
  .calc { position: fixed; z-index: 61; background: #171717; border: 1px solid #5a5a5a; box-shadow: 0 10px 40px rgba(0, 0, 0, .8);
    display: flex; flex-direction: column; font-size: 12px; width: 680px; max-width: calc(100vw - 16px); }
  .calc.large.notabs { width: 400px; }
  .calc.medium { width: 380px; }
  .calc.small { width: min(300px, calc(100vw - 16px)); }
  .ct { height: 30px; flex: none; display: flex; align-items: center; gap: 8px; padding-left: 10px; background: #232323; border-bottom: 1px solid #3a3a3a;
    color: var(--bright); white-space: nowrap; overflow: hidden; }
  .ct b { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .ct .ctx { overflow: hidden; text-overflow: ellipsis; }
  .x { margin-left: auto; width: 36px; height: 29px; flex: none; border: 0; border-left: 1px solid #3a3a3a; background: #2a2a2a; color: var(--bright); }
  .inrow { display: flex; gap: 4px; padding: 6px; }
  .ro { width: 64px; flex: none; height: 42px; background: #1f1f1f; border: 1px solid #3a3a3a; color: var(--bright); border-radius: 2px;
    display: flex; flex-direction: column; align-items: center; justify-content: center; line-height: 1.1; font-size: 13px; }
  .ro small { font-size: 9px; color: var(--dim); }
  .in { flex: 1; min-width: 0; height: 42px; box-sizing: border-box; background: #0b0b0b; border: 1px solid var(--sel-edge); color: #f2f2f2;
    font-size: 20px; padding: 0 10px; border-radius: 2px; outline: none; }
  .in::selection { background: #5a4a14; }
  .err { padding: 0 8px 6px; color: var(--warn); font-size: 11px; }
  .body { display: flex; gap: 6px; padding: 0 6px 6px; }
  .medium .body { flex-wrap: wrap; }
  .pad { width: 190px; flex: none; display: flex; flex-direction: column; gap: 3px; }
  .medium .pad { flex: 1; width: auto; }
  .small .pad { flex: 1; width: auto; }
  .np { display: grid; grid-template-columns: repeat(3, 1fr); grid-auto-rows: 50px; gap: 3px; }
  .small .np { grid-auto-rows: 46px; }
  .units { display: grid; grid-template-columns: repeat(5, 1fr); grid-auto-rows: 38px; gap: 3px; }
  .units.split { grid-template-columns: repeat(6, 1fr); }
  .k.sl { color: #9fc3ff; font-size: 16px; }
  /* Rows stretch with the pad so Please ends level with 0 . Thru (it used
     to be a 46 px key in a 36 px row and stuck out of the pop-up). */
  .fk { width: 150px; flex: none; display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: repeat(5, minmax(32px, 1fr)) minmax(42px, 1.3fr); gap: 3px; }
  .fk .pl { grid-column: span 2; }
  .fk.med { width: 110px; grid-template-rows: repeat(4, 50px); }
  .fk.med .pl { grid-row: span 2; }
  .k { background: #222; border: 1px solid #3a3a3a; color: #ececec; font-size: 16px; border-radius: 2px; padding: 0; min-width: 0; }
  .k:active { filter: brightness(1.5); }
  .k.f { font-size: 12px; color: #cfcfcf; background: #1d1d1d; }
  .k.pl { background: #3a3212; border-color: var(--sel-line); color: #f0d77a; font-weight: 600; font-size: 14px; }
  .k.th { color: #9fc3ff; font-size: 14px; }
  .k:disabled { color: #555; background: #161616; border-color: #262626; }
  .side { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .medium .side { flex-basis: 100%; }
  /* Tabs are whole keys (full border) above a framed panel. */
  .tabs { display: flex; gap: 3px; margin-bottom: 3px; }
  .tab { flex: 1; min-width: 0; height: 30px; background: #1b1b1b; border: 1px solid #333; color: #b9b9b9; font-size: 11px; border-radius: 2px; padding: 0 4px; }
  .tab.on { background: #262626; color: var(--sel); border-color: var(--sel-line); }
  .tp { flex: 1; background: #202020; border: 1px solid #333; border-radius: 2px; padding: 4px; display: grid; gap: 3px; align-content: start;
    grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-rows: 42px; min-height: 96px; max-height: 280px; overflow: auto; }
  .medium .tp, .small .tp { grid-template-columns: repeat(4, minmax(0, 1fr)); max-height: 140px; }
  .sp { font-size: 11px; padding: 2px 4px; line-height: 1.15; text-align: left; display: flex; flex-direction: column; justify-content: center; overflow: hidden; }
  .sp small { font-family: var(--mono); font-size: 9px; color: var(--dim); }
  /* Gobo slot: picture left, text right. */
  .sp.img { flex-direction: row; align-items: center; justify-content: flex-start; gap: 5px; padding-left: 4px; }
  .sp.img .st { display: flex; flex-direction: column; min-width: 0; overflow: hidden; }
  .sm { display: grid; grid-template-columns: repeat(auto-fit, minmax(0, 1fr)); grid-auto-rows: 46px; gap: 3px; padding: 0 6px 6px; }
</style>
