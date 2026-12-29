<script lang="ts">
  import Icon from './Icon.svelte';
  // The executor's display text, shared by every executor style (lib/execLabel):
  // design C: small row (name or state + level, › next) over the headline
  // (cue when live, else the name), or one row when short.
  // The executor number shows only while a command is typed.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execLabel } from '../lib/execLabel';
  import { exclusiveGroup, type ExecView } from '../lib/executors';

  // level: show the level (off where a fader or dial right next to it shows it).
  // one: one row (short tiles); otherwise two.
  // kind: a tiny mark of the control (fader, knob or key) at the end of
  // row 1 (Display-only tiles, where no fader or dial shows it).
  let { x, page, level = true, one = false, kind }: { x: ExecView; page: number; level?: boolean; one?: boolean; kind?: 'fader' | 'knob' | 'key' } = $props();
  const L = $derived(execLabel(engine.show, engine.snap, x));
  const e = $derived(x.exec);
  const xg = $derived(exclusiveGroup(engine.show, e));
  const typing = $derived(!!ui.line.trim() || !!ui.pick);
  let w = $state(0);
  const narrow = $derived(w > 0 && w < 90);
  const wide = $derived(w >= 200);
  const num = $derived(`${e?.fixed ? e.page : page}.${x.slot}`);
  // Design C (canvas 5JpQ4S7mMz9wuDD2Wt44q3, Moriz 17 Dec): what the
  // executor is doing is the headline. Live (running, loaded, a value,
  // a warning): the cue number + cue name big, the executor name small above.
  // Off: the name big, "off" small above. Level (when not a Master at full),
  // › next and tags sit small at the end of the small row.
  // One row under 130 px: the name and the cue number only.
  const cramp = $derived(one && w > 0 && w < 130);
  const live = $derived(!!L.line && L.line.tone !== 'dim');
  const lv = $derived(level && L.level !== '' && !L.full && !(one && live && w > 0 && w < 130));
  const p = $derived(L.line?.progress != null ? `${Math.round(L.line.progress * 100)}%` : null);
</script>

<div class="el" class:one class:narrow class:live bind:clientWidth={w}>
  {#if one}
    <!-- One row: a running cue = small name, then cue number + name big (the name gives way first, never below ~3 letters); otherwise the name big, with a state like on / ×1.00 small after it. -->
    <div class="r1">
      {#if typing || !e}<span class="m num" class:lit={typing}>{narrow ? x.slot : num}</span>{/if}
      {#if cramp}<span class="nm">{L.name}</span>{#if live && L.line?.num}<span class="m cn ccn" class:ld={L.line.tone === 'load'}>{L.line.num}</span>{:else if L.line?.tone === 'value' || L.line?.tone === 'warn'}<span class="st {L.line.tone}">{L.line.text}</span>{/if}
      {:else if live && L.line?.num}<span class="sm">{L.name}</span>{@render head()}
      {:else}<span class="nm">{L.name}</span>{#if live}<span class="st {L.line?.tone ?? ''}">{L.line?.text}</span>{/if}{/if}
      {@render tail(false)}
    </div>
  {:else}
    <div class="r0">
      {#if typing || !e}<span class="m num" class:lit={typing}>{narrow ? x.slot : num}</span>{/if}
      <span class="sm">{live ? L.name : L.line?.text ?? ''}</span>
      {@render tail(true)}
    </div>
    <div class="r1">{#if live}{@render head()}{:else}<span class="nm">{L.name}</span>{/if}</div>
  {/if}
</div>

{#snippet head()}
  <span class="hd {L.line?.tone ?? ''}" class:fading={p != null} style:--p={p}>
    {#if L.line?.num}<span class="m cn">{L.line.num}</span>{/if}<span class="ct">{L.line?.text}</span>
  </span>
{/snippet}

{#snippet tail(next: boolean)}
  {#if e?.fixed && !narrow}<span class="tag fx">FIX</span>{/if}
  {#if xg && !narrow}<span class="tag xg" title="Exclusive group {xg}">X{xg}</span>{/if}
  {#if lv}<span class="m lv">{#if L.fn}<span class="fn">{L.fn}</span>{/if}{L.level}</span>{/if}
  {#if next && live && L.line?.next && !narrow}<span class="m nx"><Icon n="right" /> {L.line.next}{#if wide && L.line.nextName}<span class="nn">{L.line.nextName}</span>{/if}</span>{/if}
  {#if kind}<span class="mkb">{@render mark()}</span>{/if}
{/snippet}

{#snippet mark()}
  <svg class="mk" viewBox="0 0 10 12" aria-label={kind}>
    {#if kind === 'fader'}<rect x="4" y="0.5" width="2" height="11" rx="1" /><rect x="1" y="5" width="8" height="3" rx="1" class="cap" />
    {:else if kind === 'knob'}<path d="M2.2 9.3 A4 4 0 1 1 7.8 9.3" class="arc" /><line x1="5" y1="6" x2="5" y2="2.4" class="ptr" />
    {:else}<rect x="1" y="2" width="8" height="8" rx="1.5" class="sq" />{/if}
  </svg>
{/snippet}

<style>
  .mk { flex: none; width: 9px; height: 11px; align-self: center; fill: #5c5c5c; }
  .mk .cap { fill: #8a8a8a; }
  .mk .arc, .mk .ptr { fill: none; stroke: #7a7a7a; stroke-width: 1.6; stroke-linecap: round; }
  .mk .sq { fill: none; stroke: #7a7a7a; stroke-width: 1.4; }
  .mkb { flex: none; display: flex; align-self: center; }
  .el { display: flex; flex-direction: column; gap: 1px; min-width: 0; flex: none; }
  /* Small row: executor name (live) or state (off), then tags, level, › next, mark at the end. */
  .r0 { display: flex; align-items: center; gap: 5px; min-width: 0; height: 14px; overflow: hidden; }
  .sm { flex: 1 1 auto; min-width: 0; font-size: 10px; color: #8f8f8f; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* Big row: the cue (live) or the name (off). */
  .r1 { display: flex; align-items: center; gap: 5px; min-width: 0; height: 19px; overflow: hidden; }
  .one .r1 { height: auto; }
  .one .sm { flex: 0 100 auto; min-width: 3.2em; font-size: 11px; }
  .st { flex: 0 1 auto; min-width: 0; font-size: 11px; color: #cfcfcf; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .st.load, .st.value { color: #e2b93b; }
  .st.value { font-family: var(--mono); }
  .st.warn { color: #e8775a; }
  .one .nm { flex: 0 1 auto; }
  .one .st { margin-left: auto; }
  .ccn { font-size: 12px; }
  .one .mkb { margin-left: auto; }
  .one .lv ~ .mkb, .one .st ~ .mkb { margin-left: 0; }
  .ccn.ld { color: #e2b93b; }
  .nm { flex: 1 1 auto; min-width: 0; font-size: 14px; font-weight: 600; color: #f2f2f2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .one .nm, .narrow .nm { font-size: 13px; }
  .one.narrow .nm { font-size: 11px; }
  .hd { flex: 1 1 auto; min-width: 0; display: flex; align-items: baseline; gap: 4px; font-size: 14px; font-weight: 600; color: #f2f2f2;
    white-space: nowrap; overflow: hidden; padding: 0 3px; margin: 0 -3px; border-radius: 2px; }
  .one .hd { flex: 0 1 auto; font-size: 12px; }
  .narrow .hd { font-size: 12px; }
  .cn { flex: none; color: var(--run); font-weight: 700; }
  .ct { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .hd.load .cn, .hd.load .ct { color: #e2b93b; }
  .hd.warn .ct { color: #e8775a; }
  .hd.value .ct { color: #e2b93b; font-family: var(--mono); font-weight: 500; }
  .hd.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 40%, transparent) var(--p), transparent var(--p)); }
  .num { flex: none; font-size: 9px; color: var(--dim); }
  .num.lit { color: #111; background: #c9b36a; padding: 0 3px; border-radius: 1px; }
  .lv { flex: none; margin-left: auto; font-size: 10px; color: #e2b93b; }
  .one .lv { font-size: 11px; }
  .fn { font-size: 8px; color: #c9b36a; margin-right: 3px; letter-spacing: .03em; }
  .nx { flex: none; font-size: 10px; color: #8a8a8a; white-space: nowrap; }
  .nn { margin-left: 5px; color: #777; font-family: system-ui, sans-serif; }
  .tag { flex: none; padding: 0 3px; font-size: 8px; border-radius: 1px; }
  .fx { color: #111; background: #9a9a9a; }
  .xg { color: #9fc4e8; border: 1px solid #4a6a8a; }
</style>
