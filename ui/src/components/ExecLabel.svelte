<script lang="ts">
  // The executor's display text, shared by every executor style (lib/execLabel):
  // two rows (name + level, then cue / state), or one row when short.
  // The executor number shows only while a command is typed.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execLabel } from '../lib/execLabel';
  import { exclusiveGroup, type ExecView } from '../lib/executors';

  // level: show the level (off where a fader or dial right next to it shows it).
  // one: one row (short tiles); otherwise two.
  // kind: a tiny mark of the control (fader, knob or key) at the end of
  // row 1 (Display-only tiles, where no fader or dial shows it).
  // compact: two small rows for short tiles (30-44 px). proto: the label-rules prototype (pult.labelProto).
  let { x, page, level = true, one = false, kind, compact = false, proto = false }: { x: ExecView; page: number; level?: boolean; one?: boolean; kind?: 'fader' | 'knob' | 'key'; compact?: boolean; proto?: boolean } = $props();
  const L = $derived(execLabel(engine.show, engine.snap, x));
  const e = $derived(x.exec);
  const xg = $derived(exclusiveGroup(engine.show, e));
  const typing = $derived(!!ui.line.trim() || !!ui.pick);
  let w = $state(0);
  const narrow = $derived(w > 0 && w < 90);
  const wide = $derived(w >= 200);
  const num = $derived(`${e?.fixed ? e.page : page}.${x.slot}`);
  // Prototype: a Master at full shows no level (nothing to look at). Narrower than 120 px:
  // tags, the control mark and › next go, then the name and cue text ellipsize.
  const tight = $derived(proto && w > 0 && w < 120);
  const lv = $derived(level && L.level !== '' && !(narrow && one) && !(proto && L.full));
  // Two rows (prototype): row 1 is the name, the level goes to the end of row 2.
  const lvDown = $derived(proto && !one && lv && !!L.line);
  const showNext = $derived(!narrow && !(proto ? tight : false));
  const p = $derived(L.line?.progress != null ? `${Math.round(L.line.progress * 100)}%` : null);
</script>

<div class="el" class:one class:narrow class:compact class:proto bind:clientWidth={w}>
  <div class="r1">
    {#if typing || !e}<span class="m num" class:lit={typing}>{narrow ? x.slot : num}</span>{/if}
    <span class="nm">{L.name}</span>
    {#if one && L.line && !(L.line.tone === 'dim' && L.line.text !== 'off')}{@render line(true)}{/if}
    {#if e?.fixed && !narrow && !tight}<span class="tag fx">FIX</span>{/if}
    {#if xg && !narrow && !tight}<span class="tag xg" title="Exclusive group {xg}">X{xg}</span>{/if}
    {#if lv && !lvDown}<span class="m lv" class:full={L.full}>{#if L.fn}<span class="fn">{L.fn}</span>{/if}{L.level}</span>{/if}
    {#if kind && !tight}<span class="mkb" class:solo={!lv || lvDown}>{@render mark()}</span>{/if}
  </div>
  {#if !one && !(proto && !e)}
    {#if L.line}{@render line(false)}{:else}<div class="r2 empty"></div>{/if}
  {/if}
</div>

{#snippet line(inline: boolean)}
  <div class="r2 {L.line?.tone ?? ''}" class:inline class:fading={p != null} style:--p={p}>
    {#if L.line?.num}<span class="m cn">{L.line.num}</span>{/if}
    {#if !(inline && narrow && L.line?.num)}<span class="ct">{L.line?.text}</span>{/if}
    {#if L.line?.next && showNext}<span class="nx"><span class="m">› {L.line.next}</span>{#if wide && !inline && L.line.nextName}<span class="nn">{L.line.nextName}</span>{/if}</span>{/if}
    {#if !inline && lvDown}{@render lvl()}{/if}
  </div>
{/snippet}

{#snippet lvl()}<span class="m lv" class:full={L.full}>{#if L.fn}<span class="fn">{L.fn}</span>{/if}{L.level}</span>{/snippet}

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
  .mkb { flex: none; display: flex; align-self: center; margin-left: 2px; }
  .mkb.solo { margin-left: auto; }
  .el { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: none; }
  .r1 { display: flex; align-items: baseline; gap: 5px; min-width: 0; height: 17px; }
  .one .r1 { align-items: center; height: auto; }
  .num { flex: none; font-size: 9px; color: var(--dim); }
  .num.lit { color: #111; background: #c9b36a; padding: 0 3px; border-radius: 1px; align-self: center; }
  .nm { flex: 0 1 auto; min-width: 2.5em; font-size: 13px; font-weight: 600; color: #f2f2f2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .narrow .nm { font-size: 11px; }
  .lv { flex: none; margin-left: auto; font-size: 11px; color: #e2b93b; }
  .lv.full { color: #6f6f6f; }
  .fn { font-size: 8px; color: #c9b36a; margin-right: 3px; letter-spacing: .03em; }
  .tag { flex: none; padding: 0 3px; font-size: 8px; border-radius: 1px; align-self: center; }
  .fx { color: #111; background: #9a9a9a; }
  .xg { color: #9fc4e8; border: 1px solid #4a6a8a; }
  .r2 { display: flex; align-items: baseline; gap: 5px; min-width: 0; height: 16px; font-size: 11px; color: #d6d6d6; padding: 0 4px; margin: 0 -4px; border-radius: 2px; }
  .r2.empty { height: 16px; }
  .r2.inline { flex: 0 4 auto; height: auto; margin: 0 0 0 auto; padding: 1px 5px; background: color-mix(in srgb, var(--run) 16%, transparent); }
  .r2.inline ~ .lv, .r2.inline ~ .tag { margin-left: 2px; }
  .r2.inline.dim { background: none; }
  .cn { flex: none; font-size: 10px; color: var(--run); }
  .ct { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .nx { flex: none; margin-left: auto; font-size: 10px; color: #8a8a8a; white-space: nowrap; }
  .inline .nx { margin-left: 2px; }
  .nn { margin-left: 5px; font-size: 11px; color: #777; }
  .r2.dim { color: #707070; }
  .r2.load .cn, .r2.load .ct { color: #e2b93b; }
  .r2.warn .ct { color: #e8775a; }
  .r2.value .ct { color: #e2b93b; font-family: var(--mono); }
  .compact { gap: 1px; }
  .compact .r1 { height: 15px; }
  .compact .nm { font-size: 12px; }
  .compact .r2 { height: 13px; font-size: 10px; }
  .compact .cn, .compact .nx { font-size: 9px; }
  .compact .lv { font-size: 10px; }
  /* One row (prototype): the name keeps its width, the cue chip gives way first. */
  .proto.one .nm { flex: 0 0 auto; max-width: 100%; }
  .proto.one .r2.inline { flex: 0 1 auto; min-width: 0; overflow: hidden; }
  .nx ~ .lv { margin-left: 6px; }
  .r2.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 45%, transparent) var(--p), color-mix(in srgb, var(--run) 8%, transparent) var(--p)); }
</style>
