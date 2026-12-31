<script lang="ts">
  // DJ decks: the DJ's players as linkscope sees them on the Pro DJ Link
  // network, relayed by pultd. Read-only; tempo still reaches speed masters
  // over Ableton Link. Loaded only when a DJ decks window opens (DecksLazy).
  // S: one row per player, no waveform. M: lanes with the scrolling waveform.
  // L: lanes with track info and the whole-track overview.
  // Mode 'single': one deck big; Auto follows the tempo master.
  // Waveform 'overview': only the whole-track overview, at M and L.
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { decks, type Asset, type Deck } from '../lib/decks.svelte';

  let { mode = 'all', wave: waveMode = 'both' }: { mode?: 'all' | 'single'; wave?: 'both' | 'overview' } = $props();
  // Overview only: the whole track per deck, no scrolling waveform (lighter).
  const ovOnly = $derived(waveMode === 'overview');
  let rawW = $state(0), rawH = $state(0);
  let pick = $state<'auto' | number>('auto');
  let el = $state<HTMLElement>();
  const winCells = cellsContext();
  const sz = $derived(layoutPx(winCells, rawW, rawH));
  const players = $derived(decks.players);
  const master = $derived(players.find((d) => d.master));
  const shown = $derived(mode === 'single'
    ? (pick === 'auto' ? [master ?? players.find((d) => d.playing) ?? players[0]] : [players.find((d) => d.number === pick)]).filter((d): d is Deck => !!d)
    : players);
  const laneH = $derived(shown.length ? (sz.h - 26 - (mode === 'single' ? 34 : 0)) / shown.length : 0);
  const size = $derived(sz.w < 300 || laneH < 34 ? 'S' : sz.w < 800 || laneH < 60 ? 'M' : 'L');
  const st = $derived(decks.status);
  const live = $derived(st.state === 'connected');
  const onAir = $derived((decks.feed?.mixerOnAir ?? []).map((a, i) => (a ? i + 1 : 0)).filter(Boolean));

  // pultd reads linkscope only while a window like this is open.
  $effect(() => decks.use());

  // Redraw at 30 fps only while the window is on screen and a deck plays;
  // otherwise only when the feed changes.
  let visible = $state(true);
  let pageShown = $state(document.visibilityState === 'visible');
  $effect(() => {
    if (!el) return;
    const io = new IntersectionObserver(([e]) => (visible = e.isIntersecting));
    io.observe(el);
    const vis = () => (pageShown = document.visibilityState === 'visible');
    document.addEventListener('visibilitychange', vis);
    return () => { io.disconnect(); document.removeEventListener('visibilitychange', vis); };
  });
  const moving = $derived(visible && pageShown && size !== 'S' && shown.some((d) => d.playing));
  let now = $state(performance.now());
  $effect(() => {
    void decks.feed;
    now = performance.now();
    if (!moving) return;
    let raf = 0, last = 0;
    // The overview moves a pixel every second or so: 5 fps is plenty.
    const every = ovOnly ? 200 : 32;
    const tick = (t: number) => { if (t - last > every) { now = t; last = t; } raf = requestAnimationFrame(tick); };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });

  const mmss = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const sign = (p: number | null) => (p == null ? '' : `${p > 0 ? '+' : ''}${p.toFixed(2)} %`);
  const bpm = (d: Deck, digits: number) => (d.track && d.bpm != null ? d.bpm.toFixed(digits) : '–');
  const HOT = '#3ddc84', MEMORY = '#e8443a';

  function fit(canvas: HTMLCanvasElement) {
    const dpr = devicePixelRatio || 1;
    const W = Math.round(canvas.clientWidth * dpr), H = Math.round(canvas.clientHeight * dpr);
    if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
    return { W, H, dpr, g: canvas.getContext('2d')! };
  }

  // Detail waveform as cached tiles of TILE device px, made once per zoom and
  // height; only tiles near the playhead are kept.
  const TILE = 512;
  function tile(a: Asset, i: number, msPerPx: number, H: number): HTMLCanvasElement | null {
    const det = a.detail;
    if (!det || i < 0 || H < 1) return null;
    const id = `${msPerPx.toFixed(5)}:${H}:${i}`;
    let cv = a.tiles.get(id);
    if (cv) return cv;
    const frames = det.length / 4;
    if (i * TILE * msPerPx * 0.15 >= frames) return null;
    cv = document.createElement('canvas');
    cv.width = TILE; cv.height = H;
    const g = cv.getContext('2d')!;
    const img = g.createImageData(TILE, H), px = img.data;
    for (let x = 0; x < TILE; x++) {
      const f = Math.floor((i * TILE + x) * msPerPx * 0.15);
      if (f >= frames) break;
      const o = f * 4, h = Math.round(det[o] / 255 * (H - 4)), y0 = (H - h) >> 1;
      for (let y = y0; y < y0 + h; y++) {
        const p = (y * TILE + x) * 4;
        px[p] = det[o + 1]; px[p + 1] = det[o + 2]; px[p + 2] = det[o + 3]; px[p + 3] = 255;
      }
    }
    g.putImageData(img, 0, 0);
    a.tiles.set(id, cv);
    return cv;
  }

  function drawWave(canvas: HTMLCanvasElement, d: Deck) {
    const { W, H, dpr, g } = fit(canvas);
    g.clearRect(0, 0, W, H);
    if (!W || !H) return;
    const a = decks.asset(d);
    const msg = (t: string) => { g.fillStyle = '#777'; g.font = `${11 * dpr}px system-ui`; g.textAlign = 'center'; g.fillText(t, W / 2, H / 2 + 4 * dpr); g.textAlign = 'start'; };
    if (!d.track) return msg('No track');
    if (!a) return msg('Loading track…');
    const pos = decks.pos(d, now);
    const beatMs = 60000 / a.zoomBpm, msPerPx = (16 * beatMs) / W; // 16 beats across
    const head = Math.round(W * 0.35);
    const start = pos - head * msPerPx, xOf = (ms: number) => (ms - start) / msPerPx;
    // Loops
    for (const c of a.cues) {
      if (c.end_ms == null) continue;
      const x0 = xOf(c.start_ms), x1 = xOf(c.end_ms);
      if (x1 >= 0 && x0 <= W) { g.fillStyle = 'rgba(61,220,132,.12)'; g.fillRect(x0, 0, x1 - x0, H); }
    }
    if (a.detail) {
      const sp = start / msPerPx, first = Math.floor(sp / TILE), last = Math.floor((sp + W) / TILE);
      for (let i = Math.max(0, first); i <= last; i++) { const t = tile(a, i, msPerPx, H); if (t) g.drawImage(t, Math.round(i * TILE - sp), 0); }
      tile(a, last + 1, msPerPx, H); // ready before it scrolls in
      // Keep only tiles of this zoom near the playhead.
      if (a.tiles.size > 12) {
        const zoom = `${msPerPx.toFixed(5)}:${H}:`;
        for (const k of a.tiles.keys()) {
          const i = +k.slice(k.lastIndexOf(':') + 1);
          if (!k.startsWith(zoom) || i < first - 2 || i > last + 3) a.tiles.delete(k);
        }
      }
      g.fillStyle = 'rgba(0,0,0,.4)'; g.fillRect(0, 0, head, H);
    } else msg('No waveform for this track');
    // Beat grid, bars brighter with their numbers.
    for (let i = 0; i < a.beats.length; i++) {
      const b = a.beats[i];
      if (b.ms < start - beatMs) continue;
      const x = Math.round(xOf(b.ms));
      if (x > W) break;
      const bar = b.inBar === 1;
      g.fillStyle = bar ? 'rgba(255,255,255,.5)' : 'rgba(255,255,255,.16)';
      g.fillRect(x, 0, bar ? 2 : 1, bar ? H : 6 * dpr);
      if (bar && H > 40 * dpr) { g.fillStyle = '#bbb'; g.font = `${9 * dpr}px ui-monospace, monospace`; g.fillText(String(a.barNo[i]), x + 3 * dpr, 10 * dpr); }
    }
    // Cues: hot cues with letter and colour, memory points red.
    g.font = `bold ${9 * dpr}px system-ui`;
    for (const c of a.cues) {
      const x = xOf(c.start_ms);
      if (x < -20 || x > W + 20) continue;
      g.fillStyle = c.hot ? (c.color || HOT) : MEMORY;
      g.fillRect(x - dpr / 2, 0, dpr, H);
      if (H > 30 * dpr) {
        const label = c.hot ? String.fromCharCode(64 + c.hot) : 'M', tw = 12 * dpr, th = 11 * dpr;
        g.fillRect(x - tw / 2, H - th, tw, th);
        g.fillStyle = '#111'; g.fillText(label, x - g.measureText(label).width / 2, H - 2 * dpr);
      }
    }
    g.fillStyle = '#fff'; g.fillRect(head, 0, Math.max(1, dpr), H);
  }

  function drawOverview(canvas: HTMLCanvasElement, d: Deck) {
    const { W, H, dpr, g } = fit(canvas);
    g.clearRect(0, 0, W, H);
    const a = decks.asset(d), p = a?.preview, dur = (d.track?.duration ?? 0) * 1000;
    if (!W || !H) return;
    if (!a || !p || !p.heights.length) {
      // The big overview (Overview only) says why it is empty.
      if (H > 30 * dpr) { g.fillStyle = '#777'; g.font = `${11 * dpr}px system-ui`; g.textAlign = 'center'; g.fillText(!d.track ? 'No track' : a ? 'No waveform for this track' : 'Loading track…', W / 2, H / 2 + 4 * dpr); g.textAlign = 'start'; }
      return;
    }
    if (!a.overview || a.overview.W !== W || a.overview.H !== H) {
      const cv = document.createElement('canvas');
      cv.width = W; cv.height = H;
      const og = cv.getContext('2d')!, n = p.heights.length;
      for (let x = 0; x < W; x++) {
        const i = Math.min(n - 1, Math.floor(x / W * n)), h = p.heights[i] / 255 * H;
        og.fillStyle = p.colors[i]; og.fillRect(x, H - h, 1, h);
      }
      a.overview = { W, H, cv };
    }
    g.drawImage(a.overview.cv, 0, 0);
    if (!dur) return;
    const big = H > 30 * dpr;
    for (const c of a.cues) {
      const x = Math.round(c.start_ms / dur * W);
      g.fillStyle = c.hot ? (c.color || HOT) : MEMORY;
      g.fillRect(x, 0, dpr, 4 * dpr);
      if (big) { g.globalAlpha = 0.35; g.fillRect(x, 0, dpr, H); g.globalAlpha = 1; }
    }
    const px = Math.min(W, decks.pos(d, now) / dur * W);
    g.fillStyle = 'rgba(0,0,0,.5)'; g.fillRect(0, 0, px, H);
    g.fillStyle = '#fff'; g.fillRect(px, 0, Math.max(1, dpr), H);
  }

  function wave(canvas: HTMLCanvasElement, d: Deck) {
    let deck = $state.raw(d);
    $effect(() => { void now; void decks.assetsRev; drawWave(canvas, deck); });
    return { update: (n: Deck) => { deck = n; } };
  }
  function overview(canvas: HTMLCanvasElement, d: Deck) {
    let deck = $state.raw(d);
    $effect(() => { void now; void decks.assetsRev; drawOverview(canvas, deck); });
    return { update: (n: Deck) => { deck = n; } };
  }
</script>

<div class="body {size}" bind:this={el} bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if !live}
    <div class="none">
      {#if st.state === 'searching'}
        <b>linkscope not found</b><span class="dim">Searching the network… Start linkscope on the DJ network (it announces itself), or type its address in this window's settings. Speed masters on Link keep their tempo.</span>
      {:else if st.state === 'connecting'}
        <b>Connecting to linkscope</b><span class="dim">{st.host ?? st.address}</span>
      {:else}
        <b>Can't read linkscope</b><span class="dim">{st.address}: {st.error}. Trying again…</span>
      {/if}
    </div>
  {:else}
    <div class="status">
      <span class="dot"></span>{#if size !== 'S'}<span class="dim">linkscope on {st.host ?? st.address}</span>{/if}
      {#if master}<span class="mb">Master <b>{master.number}</b> · <b class="m">{bpm(master, 2)}</b> BPM</span>{/if}
      {#if size !== 'S' && onAir.length}<span class="dim right">Mixer {onAir.join(' ')} on air</span>{/if}
    </div>
    {#if mode === 'single'}
      <div class="pick">
        <button type="button" class="tile c" class:sel={pick === 'auto'} onclick={() => (pick = 'auto')}>Auto</button>
        {#each players as d (d.number)}
          <button type="button" class="tile c" class:sel={pick === d.number} onclick={() => (pick = d.number)}>
            <b>{d.number}</b>{#if size !== 'S'} <span class="m">{bpm(d, 1)}</span>{/if}
            {#if d.master}<span class="chip master">M</span>{/if}{#if d.onAir && size !== 'S'}<span class="chip air">Air</span>{/if}{#if d.playing}<span class="pl">▶</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
    <div class="lanes">
      {#if !shown.length}<div class="none"><span class="dim">No players on the DJ network yet.</span></div>{/if}
      {#each shown as d (d.number)}
        {@const beat = d.beatInBar ?? 0}
        <div class="lane" class:air={d.onAir}>
          <div class="info">
            <div class="top">
              <span class="num">{d.number}</span>
              <span class="bpm m">{bpm(d, size === 'S' ? 1 : 2)}</span>
              {#if size === 'L'}<span class="pitch m dim">{d.track ? sign(d.pitch) : ''}</span>{/if}
            </div>
            <div class="chips">
              {#if d.playing}<span class="chip play">{size !== 'L' ? '▶' : 'Play'}</span>{:else if d.track}<span class="chip cue">{size !== 'L' ? 'Cue' : 'Cued'}</span>{/if}
              {#if d.master}<span class="chip master">{size !== 'L' ? 'M' : 'Master'}</span>{/if}
              {#if d.onAir}<span class="chip air">{size !== 'L' ? 'Air' : 'On air'}</span>{/if}
              {#if d.sync && size === 'L'}<span class="chip sync">Sync</span>{/if}
              {#if d.track}<span class="beats" title="beat in bar">{#each [1, 2, 3, 4] as i}<span class:on={beat === i}></span>{/each}</span>{/if}
            </div>
            {#if size === 'L'}
              <div class="sub"><span class="a"><b>{d.track ? (d.track.title ?? 'Unknown track') : 'No track'}</b>{d.track?.artist ? ` · ${d.track.artist}` : ''}</span>{#if d.track?.duration}<span class="m dim">-{mmss(d.track.duration * 1000 - decks.pos(d, now))}</span>{/if}</div>
            {/if}
          </div>
          {#if size !== 'S'}
            <div class="waves">
              {#if ovOnly}
                <canvas class="overview big" use:overview={d}></canvas>
              {:else}
                <canvas class="detail" use:wave={d}></canvas>
                {#if size === 'L'}<canvas class="overview" use:overview={d}></canvas>{/if}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .body { height: 100%; display: flex; flex-direction: column; padding: 3px; gap: 3px; font-size: 12px; }
  .status { display: flex; align-items: center; gap: 10px; height: 20px; padding: 0 4px; white-space: nowrap; overflow: hidden; }
  .status .right { margin-left: auto; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: #3ddc84; flex: none; }
  .mb b { color: var(--bright, #fff); }
  .pick { display: flex; gap: 2px; height: 32px; flex: none; }
  .pick .tile { flex: 1; min-width: 0; height: 32px; display: flex; flex-direction: row; flex-wrap: nowrap; gap: 5px; align-items: center; justify-content: safe center; font-size: 12px; white-space: nowrap; overflow: hidden; }
  .pick .pl { color: #3ddc84; font-size: 10px; }
  .lanes { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .lane { flex: 1 1 0; min-height: 0; display: flex; background: #1c1c1c; border: 1px solid #333; }
  .lane.air { border-color: #8a5a5a; }
  .info { flex: 0 0 230px; padding: 3px 8px; display: flex; flex-direction: column; justify-content: center; gap: 3px; border-right: 1px solid #333; min-width: 0; overflow: hidden; }
  .M .info { flex-basis: 150px; }
  .S .lane { align-items: center; }
  .S .info { flex: 1; flex-direction: row; align-items: center; border: 0; padding: 0 6px; gap: 8px; }
  .S .chips { flex: 1; }
  .top { display: flex; align-items: baseline; gap: 8px; }
  .num { font-size: 20px; font-weight: 700; line-height: 1; }
  .M .num { font-size: 16px; } .M .bpm { font-size: 14px; }
  .S .num { font-size: 16px; }
  .bpm { font-size: 16px; font-weight: 700; margin-left: auto; line-height: 1; color: var(--bright, #f0f0f0); }
  .S .bpm { font-size: 14px; margin-left: 0; }
  .pitch { font-size: 10px; }
  .chips { display: flex; gap: 3px; flex-wrap: nowrap; overflow: hidden; }
  .chip { font-size: 10px; line-height: 12px; font-weight: 700; padding: 0 4px; border: 1px solid #444; color: #aaa; border-radius: 2px; }
  .chip.play { background: #2f8f55; border-color: #2f8f55; color: #fff; }
  .chip.cue { color: #e8a03a; border-color: #7a5a2a; }
  .chip.master { background: #2d5fae; border-color: #2d5fae; color: #fff; }
  .chip.air { color: #ff8b8b; border-color: #8a4a4a; }
  .chip.sync { color: #c4a7ff; border-color: #6b55a8; }
  .beats { display: flex; gap: 3px; margin-left: auto; align-self: center; }
  .beats span { width: 14px; height: 6px; background: #333; }
  .beats span.on { background: #e0e0e0; }
  .sub { display: flex; gap: 8px; font-size: 11px; color: #aaa; white-space: nowrap; overflow: hidden; }
  .sub .a { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .sub b { color: #eee; font-weight: 600; }
  .waves { flex: 1; min-width: 0; display: flex; flex-direction: column; background: #0d0d0d; }
  canvas { display: block; width: 100%; }
  .detail { flex: 1 1 0; min-height: 0; }
  .overview { height: 22px; border-top: 1px solid #333; flex: none; }
  .overview.big { height: auto; flex: 1 1 0; min-height: 0; border-top: 0; }
  .none { margin: auto; max-width: 360px; display: flex; flex-direction: column; gap: 6px; text-align: center; padding: 10px; }
</style>
