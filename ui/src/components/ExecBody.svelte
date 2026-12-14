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
    <div class="ln cur" class:off={!nx?.cur}><span class="m n">{nx?.cur ? cueNum(nx.cur.number) : '–'}</span><span class="t">{nx?.cur ? nx.cur.name : 'off'}</span></div>
    {#if nx?.next}
      <div class="ln"><span class="m n">{cueNum(nx.next.number)}</span><span class="t">{nx.next.name}</span></div>
      <div class="m tm">▲ {secs(nx.next.fade)}{#if nx.next.delay} · ◷ {secs(nx.next.delay)}{/if}</div>
    {/if}
  </div>
{:else if mode === 'value'}<div class="m val" class:small>{Math.round(x.level * 100)}<span>%</span></div>
{:else if mode === 'big'}<div class="big" class:small>{x.name}</div>
{/if}

<style>
  .nx { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 1px; }
  .ln { display: flex; gap: 5px; align-items: baseline; height: 14px; flex: none; padding: 0 3px; font-size: 10px; color: #a8a8a8; white-space: nowrap; overflow: hidden; }
  .ln.cur { background: color-mix(in srgb, var(--run) 22%, transparent); color: #fff; border-radius: 1px; }
  .ln.cur.off { background: none; color: #777; }
  .n { flex: none; min-width: 16px; text-align: right; font-size: 9px; opacity: .8; }
  .t { overflow: hidden; text-overflow: ellipsis; }
  .tm { font-size: 9px; color: #c9b36a; padding: 0 3px; white-space: nowrap; overflow: hidden; }
  .small .ln { height: 12px; font-size: 9px; }
  .val { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; font-size: 28px; font-weight: 600; color: #e8e8e8; line-height: 1; }
  .val span { font-size: 12px; color: #999; margin-left: 2px; }
  .val.small { font-size: 18px; }
  .big { flex: 1; min-height: 0; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; font-size: 17px; font-weight: 600; line-height: 1.15; color: #fff; word-break: break-word; }
  .big.small { font-size: 13px; -webkit-line-clamp: 2; line-clamp: 2; }
</style>
