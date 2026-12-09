<script lang="ts">
  // The Swipey keys (boards 16A/16B): a 3 × 3 block of keyword keys around
  // the held pool tile, plus the Label and Delete pop-ups they open.
  import { swipey, CELL } from '../lib/swipey.svelte';

  const o = $derived(swipey.open);
  const W = CELL.w * 3 + CELL.gap * 2 + 8, H = CELL.h * 3 + CELL.gap * 2 + 8;
</script>

{#if o}
  <div class="sw" role="menu" aria-label="Swipey commands for {o.target.words}"
    style="left:{o.x - W / 2}px;top:{o.y - H / 2}px;grid-template-columns:repeat(3,{CELL.w}px);grid-template-rows:repeat(3,{CELL.h}px);gap:{CELL.gap}px">
    {#each o.cells as c, i}
      {#if c}
        <div class="tile c k" role="menuitem" aria-disabled={!c.enabled} class:hot={o.hot === i} class:off={!c.enabled} class:danger={c.danger}>{c.label}</div>
      {:else if i !== 4}
        <div class="tile k off" aria-hidden="true"></div>
      {:else}
        <div class="tile hub"><span class="n">{o.target.words}</span><span class="l">{o.target.name || ' '}</span></div>
      {/if}
    {/each}
  </div>
{/if}

{#if swipey.confirm}
  {@const t = swipey.confirm}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => (swipey.confirm = null)}></div>
  <div class="pop" role="dialog" aria-label="Confirm delete">
    <div class="ph">Delete {t.words}{t.name ? ` "${t.name}"` : ''}?</div>
    <div class="acts"><button type="button" class="btn" onclick={() => (swipey.confirm = null)}>Cancel</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" class="btn red" autofocus onclick={() => swipey.doDelete()}>Delete</button></div>
  </div>
{/if}

{#if swipey.labelling}
  {@const l = swipey.labelling}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => (swipey.labelling = null)}></div>
  <form class="pop" aria-label="Label {l.target.words}" onsubmit={(e) => { e.preventDefault(); swipey.doLabel(); }}>
    <div class="ph">Label {l.target.words}</div>
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={l.name} autofocus onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} />
    <div class="acts"><button type="button" class="btn" onclick={() => (swipey.labelling = null)}>Cancel</button>
      <button type="submit" class="btn on">Label</button></div>
  </form>
{/if}

<style>
  .sw { position: fixed; z-index: 30; display: grid; padding: 3px; background: #171717; border: 1px solid #555;
    box-shadow: 0 8px 30px rgba(0, 0, 0, .7); pointer-events: none; touch-action: none; }
  .sw .tile { height: auto; }
  .k { color: var(--bright); font-weight: 500; font-size: 12px; background: #1f1f1f; border-color: #363636; }
  .k.hot { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .k.off { color: #5a5a5a; background: #151515; border-color: #262626; }
  .k.danger:not(.off) { color: var(--prog); }
  .hub { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .hub .n { color: #c9b25a; }
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 18%; transform: translateX(-50%); width: min(420px, 94vw);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; display: flex; align-items: center; padding: 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  input { height: 40px; margin: 12px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; font-size: 14px; user-select: text; }
  .acts { display: flex; gap: 6px; justify-content: flex-end; padding: 10px 12px; }
  .btn { height: 40px; min-width: 80px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 14px; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .btn.red { border-color: #7a3a33; color: #f0a49a; background: #2a1714; }
</style>
