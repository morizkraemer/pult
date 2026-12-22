<script lang="ts">
  // The look of a locked console, shared by the screen lock and the
  // "output is off" screen: the live screen stays visible, dimmed, and every
  // touch lands here; one card in the middle. Each user blocks keys itself.
  import type { Snippet } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  let { icon = 'lock', title, subtitle = '', children }: { icon?: 'lock' | 'output'; title: string; subtitle?: string; children?: Snippet } = $props();
  let now = $state(new Date());
  $effect(() => { const t = setInterval(() => (now = new Date()), 1000); return () => clearInterval(t); });
</script>

<div class="veil" role="dialog" tabindex="-1" aria-label={title} oncontextmenu={(e) => e.preventDefault()}>
  <div class="card">
    {#if icon === 'lock'}
      <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><rect x="4.5" y="10.5" width="15" height="10" rx="1.5" /><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" /></svg>
    {:else}
      <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v8" /><path d="M7 6.2a7.5 7.5 0 1 0 10 0" /></svg>
    {/if}
    <b>{title}</b>
    {#if subtitle}<span class="sub">{subtitle}</span>{/if}
    <span class="show">{engine.snap?.show.name ?? ''} · {now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
    {#if children}<div class="act">{@render children()}</div>{/if}
  </div>
</div>

<style>
  /* Under the screen keyboard (z 1000), so a password can be typed on touch. */
  .veil { position: fixed; inset: 0; z-index: 900; background: rgba(0, 0, 0, .55); display: flex; align-items: center; justify-content: center;
    touch-action: none; user-select: none; -webkit-user-select: none; outline: none; }
  .card { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 22px 30px 24px; min-width: min(360px, 90vw); max-width: 92vw;
    background: rgba(23, 23, 23, .94); border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); text-align: center; }
  .ic { width: 40px; height: 40px; fill: none; stroke: #d6d6d6; stroke-width: 1.6; stroke-linecap: round; margin-bottom: 4px; }
  .card b { font-size: 22px; color: #e6e6e6; font-weight: 600; }
  .sub { font-size: 13px; color: var(--sel); }
  .show { font-size: 12px; color: var(--dim); }
  .act { margin-top: 14px; align-self: stretch; display: flex; flex-direction: column; align-items: center; gap: 8px; }
</style>
