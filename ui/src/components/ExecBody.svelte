<script lang="ts">
  // The lower part of an executor's label for the Display modes other than
  // Name (Executor settings > This executor > Display): cue stack, next cue
  // with its timing, the level big, or the name big.
  import { engine } from '../lib/engine.svelte';
  import { cueNum, nextInfo, secs, type ExecDisplay } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  import CueStack from './CueStack.svelte';
  let { x, mode, small = false }: { x: ExecView; mode: ExecDisplay; small?: boolean } = $props();
  const nx = $derived(mode === 'next' ? nextInfo(engine.show, x) : null);
</script>

{#if mode === 'cues'}<CueStack {x} {small} />
{:else if mode === 'next'}
  <div class="nx" class:small>
    <div class="r now" class:off={!nx?.cur}><span class="lb">Now</span><span class="m n">{nx?.cur ? cueNum(nx.cur.number) : ''}</span><span class="t">{nx?.cur ? nx.cur.name || `Cue ${cueNum(nx.cur.number)}` : 'off'}</span></div>
    {#if nx?.next}
      <div class="r"><span class="lb">Next</span><span class="m n">{cueNum(nx.next.number)}</span><span class="t">{nx.next.name || `Cue ${cueNum(nx.next.number)}`}</span></div>
      <div class="m tm">{secs(nx.next.fade)}{#if nx.next.delay} · delay {secs(nx.next.delay)}{/if}</div>
    {/if}
  </div>
{:else if mode === 'value'}<div class="m val" class:small>{Math.round(x.level * 100)}<span>%</span></div>
{/if}

<style>
  .nx { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 3px; padding-top: 2px; }
  .r { display: flex; align-items: baseline; gap: 6px; flex: none; min-width: 0; font-size: 12px; color: #d8d8d8; white-space: nowrap; overflow: hidden; }
  .r.now { color: #fff; font-weight: 600; }
  .r.now .lb { color: var(--run); }
  .r.off { color: #777; font-weight: 400; }
  .r.off .lb { color: #666; }
  .lb { flex: none; width: 30px; font-size: 9px; font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: #8a8a8a; }
  .n { flex: none; font-size: 11px; color: #bdbdbd; }
  .t { overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .tm { flex: none; margin-left: 36px; font-size: 10px; color: #c9b36a; white-space: nowrap; overflow: hidden; }
  .small .r { font-size: 11px; }
  .small .lb { width: 26px; font-size: 8px; }
  .small .tm { margin-left: 32px; font-size: 9px; }
  .val { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; font-size: 28px; font-weight: 600; color: #e8e8e8; line-height: 1; }
  .val span { font-size: 12px; color: #999; margin-left: 2px; }
  .val.small { font-size: 18px; }
</style>
