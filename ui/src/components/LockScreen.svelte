<script lang="ts">
  // Lock pop-up (header padlock key, Menu > Lock, F9) and the lock itself.
  // MA3 desk lock locks everything and shows "The desk is locked"; Pult can
  // also lock only the screens (controllers keep playing) or only the
  // controllers (screens keep working). The locked screen stays see-through,
  // so executor displays still show what the controllers do.
  import { engine } from '../lib/engine.svelte';
  import { lock, CORNERS, type LockKind } from '../lib/lock.svelte';

  const KINDS: { id: LockKind; name: string; note: string }[] = [
    { id: 'all', name: 'Screens + controls', note: 'Everything, like MA3 desk lock.' },
    { id: 'screens', name: 'Screens', note: 'Touches and keys do nothing. Controllers still play.' },
    { id: 'controls', name: 'Controls', note: 'Controllers do nothing. Screens still work.' },
  ];
  const HINT = 'Tap the corners 1 → 2 → 3 → 4, or press F9.';

  // Four-corner pattern: a wrong corner starts over, 5 s to finish.
  let step = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function corner(c: (typeof CORNERS)[number]) {
    clearTimeout(timer);
    step = CORNERS[step] === c ? step + 1 : c === CORNERS[0] ? 1 : 0;
    if (step === CORNERS.length) { step = 0; lock.unlock(); return; }
    timer = setTimeout(() => (step = 0), 5000);
  }
  $effect(() => { if (!lock.screens) step = 0; });

  // Keys: F9 / Pause lock everything (MA3) and unlock. While the screens are
  // locked no other key reaches the console (capture on window runs first).
  $effect(() => {
    const k = (e: KeyboardEvent) => {
      const toggle = e.key === 'F9' || e.key === 'Pause';
      if (toggle) {
        e.preventDefault(); e.stopImmediatePropagation();
        if (!e.repeat) lock.kind ? lock.unlock() : lock.set('all');
        return;
      }
      if (lock.screens) { e.preventDefault(); e.stopImmediatePropagation(); }
      else if (lock.open && e.key === 'Escape') { e.stopImmediatePropagation(); lock.open = false; }
    };
    addEventListener('keydown', k, true);
    addEventListener('keyup', blockUp, true);
    return () => { removeEventListener('keydown', k, true); removeEventListener('keyup', blockUp, true); };
  });
  function blockUp(e: KeyboardEvent) { if (lock.screens) { e.preventDefault(); e.stopImmediatePropagation(); } }

  let now = $state(new Date());
  $effect(() => { const t = setInterval(() => (now = new Date()), 1000); return () => clearInterval(t); });
</script>

{#if lock.screens}
  <!-- Catches every touch; only the corners do something. -->
  <div class="locked" role="dialog" tabindex="-1" aria-label="Locked" oncontextmenu={(e) => e.preventDefault()}>
    {#each CORNERS as c, i}
      <button type="button" class="cn {c}" class:done={i < step} onpointerdown={(e) => { e.preventDefault(); corner(c); }} aria-label="Unlock corner {i + 1}"><span>{i + 1}</span></button>
    {/each}
    <div class="card">
      <svg class="pad" viewBox="0 0 24 24" aria-hidden="true"><rect x="4.5" y="10.5" width="15" height="10" rx="1.5" /><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" /></svg>
      <b>Locked</b>
      <span class="what">{lock.controls ? 'Screens and controls' : 'Screens · controllers still play'}</span>
      <span class="show">{engine.snap?.show.name ?? ''} · {now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
      <span class="hint">{HINT}</span>
    </div>
  </div>
{/if}

{#if lock.open && !lock.screens}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => (lock.open = false)}></div>
  <div class="pop" role="dialog" aria-label="Lock">
    <div class="ph">Lock<span style="flex:1"></span><button type="button" class="btn" onclick={() => (lock.open = false)} aria-label="Close">✕</button></div>
    <div class="kinds">
      {#each KINDS as k}
        <button type="button" class="kind" class:on={lock.kind === k.id} onclick={() => lock.set(k.id)}>
          <b>{k.name}</b><small>{k.note}</small>
        </button>
      {/each}
    </div>
    <div class="foot">
      <span class="dim">Unlock: {HINT}</span>
      <span style="flex:1"></span>
      {#if lock.kind}<button type="button" class="btn on" onclick={() => lock.unlock()}>Unlock</button>{/if}
    </div>
  </div>
{/if}

<style>
  .locked { position: fixed; inset: 0; z-index: 2000; background: rgba(0, 0, 0, .55); display: flex; align-items: center; justify-content: center;
    touch-action: none; user-select: none; -webkit-user-select: none; }
  .card { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 22px 34px; background: rgba(23, 23, 23, .92);
    border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); text-align: center; max-width: 86vw; }
  .pad { width: 40px; height: 40px; fill: none; stroke: #d6d6d6; stroke-width: 1.6; margin-bottom: 4px; }
  .card b { font-size: 22px; color: #e6e6e6; font-weight: 600; }
  .what { font-size: 13px; color: var(--sel); }
  .show { font-size: 12px; color: var(--dim); }
  .hint { font-size: 12px; color: var(--dim); margin-top: 8px; }
  /* Corners: big touch areas, a small faint number shows where to tap. */
  .cn { position: absolute; width: 96px; height: 96px; background: none; border: 0; padding: 10px; display: flex; }
  .cn span { width: 26px; height: 26px; border: 1px solid #555; border-radius: 50%; color: #777; font-size: 12px; display: flex; align-items: center; justify-content: center; }
  .cn.done span { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .tl { top: 0; left: 0; align-items: flex-start; justify-content: flex-start; }
  .tr { top: 0; right: 0; align-items: flex-start; justify-content: flex-end; }
  .bl { bottom: 0; left: 0; align-items: flex-end; justify-content: flex-start; }
  .br { bottom: 0; right: 0; align-items: flex-end; justify-content: flex-end; }

  .veil { position: fixed; inset: 0; z-index: 20; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 21; left: 50%; top: 14%; transform: translateX(-50%); width: min(640px, 94vw); max-height: 80vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; border-bottom: 1px solid var(--line); color: #d6d6d6; font-weight: 600; }
  .kinds { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 10px; }
  @media (max-width: 520px) { .kinds { grid-template-columns: 1fr; } }
  .kind { min-height: 86px; display: flex; flex-direction: column; align-items: flex-start; justify-content: flex-start; gap: 6px; padding: 10px 12px;
    text-align: left; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .kind b { font-size: 15px; font-weight: 600; }
  .kind small { font-size: 11px; color: var(--dim); line-height: 1.35; white-space: normal; }
  .kind.on { border-color: #3e7d3e; background: #1b2e1b; }
  .kind.on b { color: #8fdc8f; }
  .foot { display: flex; align-items: center; gap: 8px; padding: 0 10px 10px; }
  .btn { height: 34px; padding: 0 14px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .dim { color: var(--dim); }
</style>
