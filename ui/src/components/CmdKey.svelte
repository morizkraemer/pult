<script lang="ts">
  // One command key: acts on press like a console key, runs its hold action
  // after HOLD_MS, lights like the controller's key (lib/keyLights.ts).
  import { commandKey, HOLD_MS } from '../lib/commandKeys';
  import { controller } from '../lib/controller.svelte';
  import { keyLight } from '../lib/keyLights';
  let { l, text = l, cls = '' }: { l: string; text?: string; cls?: string } = $props();
  const k = $derived(commandKey(l)!);
  const light = $derived(keyLight(l, controller.lightState));
  let t: ReturnType<typeof setTimeout> | undefined;
  function press(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault(); // focus stays in the command line
    k.act();
    clearTimeout(t);
    if (k.hold) t = setTimeout(() => k.hold?.(), HOLD_MS);
  }
  const release = () => clearTimeout(t);
</script>

<button type="button" class="k {k.kind ?? ''} {cls}" class:lit={light === 'on'} class:blink={light === 'blink'} class:held={controller.held.has(l)}
  onpointerdown={press} onpointerup={release} onpointerleave={release} onpointercancel={release}
  onclick={(e) => { if (e.detail === 0) k.act(); }}>{text}</button>

<style>
  .k { min-width: 0; height: 100%; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; font-size: 12px; border-radius: 2px; padding: 0 2px;
    touch-action: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .k:active, .k.held { background: #2a2a2a; }
  .obj { background: #22221c; color: #e8e2c8; }
  .num { background: #161616; font-family: var(--mono); font-size: 16px; }
  .lit { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .go { border-color: var(--sel-line); color: var(--sel); }
  .blink { animation: blink 0.5s steps(1) infinite alternate; }
  @keyframes blink { from { background: var(--sel-bg); color: var(--sel); } to { background: #1b1b1b; } }
</style>
