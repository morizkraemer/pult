<script lang="ts">
  // MOCKUP (thread "Show DJ decks from linkscope in Pult"): the DJ's players
  // as linkscope sees them on the Pro DJ Link network. Sample data only; the
  // build would read linkscope's /events feed through pultd.
  // S: one row per player, no waveform. M: lanes with the scrolling waveform.
  // L: lanes with track info and the whole-track overview.
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { decksMock, type Deck } from '../lib/decksMock.svelte';

  let { mode = 'all' }: { mode?: 'all' | 'single' } = $props();
  let rawW = $state(0), rawH = $state(0);
  // Single mode: one deck big; Auto follows the tempo master.
  let pick = $state<'auto' | number>('auto');
  const winCells = cellsContext();
  const sz = $derived(layoutPx(winCells, rawW, rawH));
  const players = $derived(decksMock.decks.filter((d) => d.kind === 'player'));
  const shown = $derived(mode === 'single'
    ? players.filter((d) => (pick === 'auto' ? d.master : d.number === pick)).slice(0, 1)
    : players);
  const laneH = $derived(shown.length ? (sz.h - 26 - (mode === 'single' ? 34 : 0)) / shown.length : 0);
  const size = $derived(sz.w < 300 || laneH < 34 ? 'S' : sz.w < 800 || laneH < 60 ? 'M' : 'L');
  const master = $derived(players.find((d) => d.master));

  // 30 fps while open; the waveform only moves while a deck plays.
  let now = $state(performance.now());
  $effect(() => {
    let raf = 0, last = 0;
    const tick = (t: number) => { if (t - last > 33) { now = t; last = t; } raf = requestAnimationFrame(tick); };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });
  const posOf = (d: Deck) => d.pos + (d.playing ? ((now - decksMock.t0) * (d.bpm / d.trackBpm)) : 0);
  const beatOf = (d: Deck) => (d.playing ? Math.floor(posOf(d) / (60000 / d.trackBpm)) : 0);
  const mmss = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const sign = (p: number) => `${p > 0 ? '+' : ''}${p.toFixed(2)} %`;

  // Scrolling detail waveform: 150 columns a second, drawn around a fixed playhead.
  function wave(canvas: HTMLCanvasElement, d: Deck) {
    const draw = () => {
      const dpr = devicePixelRatio || 1;
      const W = Math.round(canvas.clientWidth * dpr), H = Math.round(canvas.clientHeight * dpr);
      if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
      const g = canvas.getContext('2d')!;
      g.clearRect(0, 0, W, H);
      if (!d.wave) { g.fillStyle = '#777'; g.font = `${11 * dpr}px system-ui`; g.textAlign = 'center'; g.fillText(d.track ? 'No waveform for this track' : 'No track', W / 2, H / 2 + 4 * dpr); return; }
      const pos = posOf(d), msPerPx = (16 * 60000 / d.trackBpm) / W; // 16 beats across
      const head = Math.round(W * 0.35);
      for (let x = 0; x < W; x++) {
        const t = pos + (x - head) * msPerPx;
        const f = Math.floor(t * 0.15);
        if (f < 0 || f * 4 >= d.wave.length) continue;
        const o = f * 4, h = d.wave[o] / 255 * (H - 6);
        g.fillStyle = `rgb(${d.wave[o + 1]},${d.wave[o + 2]},${d.wave[o + 3]})`;
        g.fillRect(x, (H - h) / 2, 1, h);
      }
      // Beat grid, bars brighter.
      const beatMs = 60000 / d.trackBpm;
      const first = Math.ceil((pos - head * msPerPx) / beatMs);
      for (let b = first; ; b++) {
        const x = head + (b * beatMs - pos) / msPerPx;
        if (x > W) break;
        g.fillStyle = b % 4 === 0 ? 'rgba(255,255,255,.55)' : 'rgba(255,255,255,.18)';
        g.fillRect(Math.round(x), 0, b % 4 === 0 ? 2 : 1, b % 4 === 0 ? H : 6 * dpr);
        if (b % 4 === 0 && H > 40 * dpr) { g.fillStyle = '#bbb'; g.font = `${9 * dpr}px ui-monospace, monospace`; g.fillText(String(b / 4 + 1), Math.round(x) + 3 * dpr, 10 * dpr); }
      }
      for (const c of d.cues) { const x = head + (c - pos) / msPerPx; if (x >= 0 && x <= W) { g.fillStyle = '#e8a03a'; g.fillRect(x - 3 * dpr, H - 6 * dpr, 6 * dpr, 6 * dpr); } }
      g.fillStyle = '#fff'; g.fillRect(head, 0, Math.max(1, dpr), H);
    };
    $effect(() => { void now; draw(); });
  }
  function overview(canvas: HTMLCanvasElement, d: Deck) {
    $effect(() => {
      void now;
      const dpr = devicePixelRatio || 1;
      const W = Math.round(canvas.clientWidth * dpr), H = Math.round(canvas.clientHeight * dpr);
      if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H; }
      const g = canvas.getContext('2d')!;
      g.clearRect(0, 0, W, H);
      if (!d.wave || !d.duration) return;
      const n = d.wave.length / 4;
      for (let x = 0; x < W; x++) {
        const o = Math.floor(x / W * n) * 4, h = d.wave[o] / 255 * H;
        g.fillStyle = `rgba(${d.wave[o + 1]},${d.wave[o + 2]},${d.wave[o + 3]},.8)`;
        g.fillRect(x, H - h, 1, h);
      }
      const px = posOf(d) / d.duration * W;
      g.fillStyle = 'rgba(0,0,0,.45)'; g.fillRect(0, 0, px, H);
      g.fillStyle = '#fff'; g.fillRect(px, 0, Math.max(1, dpr), H);
    });
  }
</script>

<div class="body {size}" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if !decksMock.found}
    <div class="none"><b>linkscope not found</b><span class="dim">Searching the network… Start linkscope on the DJ network (it announces itself), or type its address in the window settings. Speed masters on Link keep their tempo.</span></div>
  {:else}
    <div class="status">
      <span class="dot"></span>{#if size !== 'S'}<span class="dim">linkscope on {decksMock.host}</span>{/if}
      {#if master}<span class="mb">Master <b>{master.number}</b> · <b class="m">{master.bpm.toFixed(2)}</b> BPM</span>{/if}
      {#if size !== 'S'}<span class="dim right">Mixer {decksMock.mixerAir.map((a, i) => (a ? i + 1 : '')).filter(Boolean).join(' ')} on air</span>{/if}
    </div>
    {#if mode === 'single'}
      <div class="pick">
        <button type="button" class="tile c" class:sel={pick === 'auto'} onclick={() => (pick = 'auto')}>Auto</button>
        {#each players as d (d.number)}
          <button type="button" class="tile c" class:sel={pick === d.number} onclick={() => (pick = d.number)}>
            <b>{d.number}</b>{#if size !== 'S'} <span class="m">{d.track ? d.bpm.toFixed(1) : '–'}</span>{/if}
            {#if d.master}<span class="chip master">M</span>{/if}{#if d.onAir && size !== 'S'}<span class="chip air">Air</span>{/if}{#if d.playing}<span class="pl">▶</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
    <div class="lanes">
      {#each shown as d (d.number)}
        {@const beat = beatOf(d)}
        <div class="lane" class:air={d.onAir}>
          <div class="info">
            <div class="top">
              <span class="num">{d.number}</span>
              <span class="bpm m">{d.track ? d.bpm.toFixed(size === 'S' ? 1 : 2) : '–'}</span>
              {#if size === 'L'}<span class="pitch m dim">{d.track ? sign(d.pitch) : ''}</span>{/if}
            </div>
            <div class="chips">
              {#if d.playing}<span class="chip play">{size !== 'L' ? '▶' : 'Play'}</span>{:else if d.track}<span class="chip cue">{size !== 'L' ? 'Cue' : 'Cued'}</span>{/if}
              {#if d.master}<span class="chip master">{size !== 'L' ? 'M' : 'Master'}</span>{/if}
              {#if d.onAir}<span class="chip air">{size !== 'L' ? 'Air' : 'On air'}</span>{/if}
              {#if d.sync && size === 'L'}<span class="chip sync">Sync</span>{/if}
              {#if d.track}<span class="beats" title="beat in bar">{#each [0, 1, 2, 3] as i}<span class:on={d.playing ? beat % 4 === i : i === 0}></span>{/each}</span>{/if}
            </div>
            {#if size === 'L'}
              <div class="sub"><span class="a"><b>{d.track?.title ?? 'No track'}</b>{d.track ? ` · ${d.track.artist}` : ''}</span>{#if d.track}<span class="m dim">-{mmss(d.duration - posOf(d))}</span>{/if}</div>
            {/if}
          </div>
          {#if size !== 'S'}
            <div class="waves">
              <canvas class="detail" use:wave={d}></canvas>
              {#if size === 'L'}<canvas class="overview" use:overview={d}></canvas>{/if}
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
  .pick .tile { flex: 1; height: 32px; display: flex; flex-direction: row; flex-wrap: nowrap; gap: 5px; align-items: center; justify-content: center; font-size: 12px; white-space: nowrap; overflow: hidden; }
  .pick .pl { color: #3ddc84; font-size: 10px; }
  .lanes { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .lane { flex: 1 1 0; min-height: 0; display: flex; background: #1c1c1c; border: 1px solid #333; }
  .lane.air { border-color: #8a5a5a; }
  .info { flex: 0 0 230px; padding: 3px 8px; display: flex; flex-direction: column; gap: 3px; border-right: 1px solid #333; min-width: 0; overflow: hidden; }
  .M .info { flex-basis: 150px; }
  .S .lane { align-items: center; }
  .S .info { flex: 1; flex-direction: row; align-items: center; border: 0; padding: 0 6px; gap: 8px; }
  .S .chips { flex: 1; }
  .info { justify-content: center; }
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
  .title { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: #eee; }
  .title.small { font-weight: 400; font-size: 11px; color: #bbb; }
  .sub { display: flex; gap: 8px; } .sub .a { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .sub b { color: #eee; font-weight: 600; }
  .sub { font-size: 11px; color: #aaa; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .times { display: flex; justify-content: space-between; font-size: 11px; margin-top: auto; }
  .waves { flex: 1; min-width: 0; display: flex; flex-direction: column; background: #0d0d0d; }
  canvas { display: block; width: 100%; }
  .detail { flex: 1 1 0; min-height: 0; }
  .overview { height: 22px; border-top: 1px solid #333; flex: none; }
  .none { margin: auto; max-width: 360px; display: flex; flex-direction: column; gap: 6px; text-align: center; padding: 10px; }
</style>
