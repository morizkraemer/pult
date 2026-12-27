<script lang="ts">
  // 3D window, TEST build: is a small renderer inside Pult fast enough, and do
  // the faders stay smooth? Only reads the state every screen gets anyway;
  // sends nothing to pultd. The look of the window itself is not designed yet.
  import { engine } from '../lib/engine.svelte';
  import type { WindowSettings } from '../lib/layout';
  import { Draw, type Camera, type Stats } from '../lib/stage3d/draw';
  import { Rig, rigOf } from '../lib/stage3d/rig';
  import { tell, type FromStage, type ToStage } from '../lib/stage3d/worker';
  let { settings }: { settings: WindowSettings } = $props();

  const where = $derived(settings.where === 'page' || !('transferControlToOffscreen' in HTMLCanvasElement.prototype) ? 'page' : 'background');
  const cap = $derived(Number(settings.fps ?? 0));
  let stats = $state<Stats | null>(null);
  let error = $state('');
  /** Ms from opening the window to its first picture with the rig in it. */
  let load = $state(0);
  let post = $state.raw<((m: ToStage, t?: Transferable[]) => void) | null>(null);
  let cam: Camera = { yaw: 24, pitch: 6, dist: 13, target: [-0.5, 2.3, -2.5] };

  // The canvas is made new for each way of drawing: one handed to a worker can't come back.
  function stage(canvas: HTMLCanvasElement) {
    let stop: () => void, send: (m: ToStage, t?: Transferable[]) => void;
    stats = null; error = ''; load = 0;
    const began = performance.now(), first = () => { load = performance.now() - began; };
    if (where === 'background') {
      const w = new Worker(new URL('../lib/stage3d/worker.ts', import.meta.url), { type: 'module' });
      w.onmessage = (e: MessageEvent<FromStage>) => { if ('stats' in e.data) stats = e.data.stats; else if ('first' in e.data) first(); else error = e.data.error; };
      w.onerror = (e) => { error = e.message || 'the drawing stopped'; };
      send = (m, t = []) => w.postMessage(m, t);
      const off = canvas.transferControlToOffscreen();
      send({ canvas: off }, [off]);
      stop = () => w.terminate();
    } else {
      const rig = new Rig();
      try {
        const d = new Draw(canvas, rig, (s) => { stats = s; }, first);
        send = (m) => tell(d, rig, m);
        stop = () => d.stop();
      } catch (e) { error = (e as Error).message; return; }
    }
    lastFixtures = ''; lastDmx.clear();
    send({ cam: $state.snapshot(cam) });
    post = send;
    const size = new ResizeObserver(() => {
      const r = Math.min(devicePixelRatio, 2);
      send({ size: [canvas.clientWidth * r, canvas.clientHeight * r] });
    });
    size.observe(canvas);
    // Draw only while someone can see it.
    let shown = true;
    const look = () => send({ visible: shown && !document.hidden });
    const seen = new IntersectionObserver((es) => { shown = es[es.length - 1].isIntersecting; look(); });
    seen.observe(canvas);
    document.addEventListener('visibilitychange', look);
    return () => { size.disconnect(); seen.disconnect(); document.removeEventListener('visibilitychange', look); post = null; stop(); };
  }

  $effect(() => { post?.({ cap }); });
  let lastFixtures = '';
  $effect(() => {
    if (!post || !engine.show) return;
    const fixtures = rigOf(engine.show), key = JSON.stringify(fixtures);
    if (key === lastFixtures) return;
    lastFixtures = key;
    post({ fixtures });
  });
  const lastDmx = new Map<string, number[]>();
  $effect(() => {
    const dmx = engine.snap?.dmx as Record<string, number[]> | undefined;
    if (!post || !dmx) return;
    const news: [number, Uint8Array][] = [];
    for (const [u, b] of Object.entries(dmx)) {
      const was = lastDmx.get(u);
      if (was && was.every((v, i) => v === b[i])) continue;
      lastDmx.set(u, b);
      news.push([Number(u), Uint8Array.from(b)]);
    }
    if (news.length) post({ dmx: news });
  });

  // One finger turns, two fingers (or right button / Shift) move and zoom.
  const fingers = new Map<number, [number, number]>();
  function down(e: PointerEvent) { (e.currentTarget as Element).setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.clientX, e.clientY]); }
  function up(e: PointerEvent) { fingers.delete(e.pointerId); }
  function slide(dx: number, dy: number) {
    const k = cam.dist / 700, a = (cam.yaw * Math.PI) / 180;
    cam.target = [cam.target[0] - dx * k * Math.cos(a), cam.target[1] + dy * k, cam.target[2] + dx * k * Math.sin(a)];
  }
  const zoom = (f: number) => { cam.dist = Math.max(1.5, Math.min(40, cam.dist * f)); };
  function move(e: PointerEvent) {
    const was = fingers.get(e.pointerId);
    if (!was) return;
    const dx = e.clientX - was[0], dy = e.clientY - was[1];
    if (fingers.size === 2) {
      const other = [...fingers].find(([id]) => id !== e.pointerId)![1];
      const a = Math.hypot(was[0] - other[0], was[1] - other[1]), b = Math.hypot(e.clientX - other[0], e.clientY - other[1]);
      if (a > 0 && b > 0) zoom(a / b);
      slide(dx / 2, dy / 2);
    } else if (e.shiftKey || e.buttons & 6) slide(dx, dy);
    else { cam.yaw -= dx * 0.3; cam.pitch = Math.max(-80, Math.min(89, cam.pitch + dy * 0.3)); }
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    post?.({ cam });
  }
  function wheel(e: WheelEvent) { e.preventDefault(); zoom(Math.exp(e.deltaY * 0.0015)); post?.({ cam }); }
</script>

<div class="stage">
  {#key where}
    <canvas {@attach stage} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onwheel={wheel} oncontextmenu={(e) => e.preventDefault()}></canvas>
  {/key}
  {#if error}<div class="err">3D can't draw here: {error}</div>
  {:else if stats && settings.stats !== false}
    <div class="stats m" data-stats={JSON.stringify({ ...stats, load })}>{#if stats.fps < 0.5}still{:else}{Math.round(stats.fps)} fps · {stats.gpu === null ? `${stats.cpu.toFixed(1)} ms script` : `${stats.gpu.toFixed(1)} ms graphics`}{/if} · {where} · {stats.beams} beams · first picture {Math.round(load)} ms{stats.missing ? ` · ${stats.missing} fixtures without a position` : ''}</div>
  {/if}
</div>

<style>
  .stage { position: relative; width: 100%; height: 100%; overflow: hidden; background: #000; }
  canvas { display: block; width: 100%; height: 100%; touch-action: none; }
  .stats { position: absolute; left: 6px; bottom: 5px; right: 6px; color: var(--dim); font-size: 11px; pointer-events: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .err { position: absolute; inset: 0; display: grid; place-content: center; color: var(--warn); padding: 12px; text-align: center; }
</style>
