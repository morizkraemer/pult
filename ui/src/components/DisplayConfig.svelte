<script lang="ts">
  // MA3's Configure Display: which screen this browser window is, its grid,
  // its bars, and the layout lock. Kept per screen number in the show.
  import { screens } from '../lib/screen.svelte';
  import { AUTO_ACROSS, autoAcross, MAX_GRID, maxAcross, SCALES, type Bars } from '../lib/layout';
  import { rights } from '../lib/rights.svelte';
  import { engine } from '../lib/engine.svelte';
  import { pickSurface, readControllers } from '../lib/controllers';

  const s = $derived(screens.screen);
  let other = $state('');
  // Show: any combination of the screen's parts.
  const BARS: { key: keyof Bars; label: string }[] = [
    { key: 'header', label: 'Header' }, { key: 'viewBar', label: 'View bar' },
    { key: 'commandLine', label: 'Command line' }, { key: 'grandMaster', label: 'Grand master' },
  ];
  // Bottom panel: one choice over encoderBar / playbackBar / autoPanel.
  const PANELS = [
    { id: 'none', label: 'None', bars: { encoderBar: false, playbackBar: false, autoPanel: false }, hint: 'No encoder bar and no playback bar on this screen.' },
    { id: 'encoder', label: 'Encoder bar', bars: { encoderBar: true, playbackBar: false, autoPanel: false }, hint: 'The encoder bar along the bottom.' },
    { id: 'playback', label: 'Playback bar', bars: { encoderBar: false, playbackBar: true, autoPanel: false }, hint: 'The playback bar along the bottom.' },
    { id: 'both', label: 'Both', bars: { encoderBar: true, playbackBar: true, autoPanel: false }, hint: 'Both bars, stacked. Order picks which one is on top.' },
    { id: 'auto', label: 'Auto', bars: { encoderBar: true, playbackBar: true, autoPanel: true }, hint: 'Encoder bar and playback bar take turns at one height. The Encoders and Playbacks keys on the command line switch; selecting fixtures brings up the encoders; both keys on shows both.' },
  ] as const;
  // Screen type (MA3: workspace screens 1-5 vs letterbox screens 8-12 with a fixed job).
  // Read from the bars, so every screen has one; picking one sets them.
  const off = { header: false, viewBar: false, commandLine: false, windows: false, autoPanel: false };
  const TYPES = [
    { id: 'workspace', label: 'Workspace', bars: { windows: true, header: true, viewBar: true, commandLine: true }, hint: 'Windows on a grid, with the bars you pick below (MA3 screens 1-5).' },
    { id: 'encoder', label: 'Encoder screen', bars: { ...off, encoderBar: true, playbackBar: false }, hint: 'The encoder bar fills the screen (like MA3 screen 8).' },
    { id: 'playback', label: 'Playback screen', bars: { ...off, encoderBar: false, playbackBar: true }, hint: 'The playback bar fills the screen (like MA3 screen 9).' },
    { id: 'split', label: 'Encoders + playbacks', bars: { ...off, encoderBar: true, playbackBar: true }, hint: 'Encoder bar and playback bar share the screen (like MA3 screens 10-12).' },
  ] as const;
  const stype = $derived(s.bars.windows !== false ? 'workspace' : s.bars.encoderBar && s.bars.playbackBar && rights.canProgram ? 'split' : s.bars.encoderBar && !s.bars.playbackBar ? 'encoder' : 'playback');
  const ws = $derived(stype === 'workspace');
  const panel = $derived(s.bars.encoderBar && s.bars.playbackBar ? (s.bars.autoPanel ? 'auto' : 'both') : s.bars.encoderBar ? 'encoder' : s.bars.playbackBar ? 'playback' : 'none');
  // Cells are as square as fits: only their size is a setting (cells across), the rows follow.
  const most = $derived(screens.area ? maxAcross(screens.area) : MAX_GRID);
  const across = $derived(Math.min(s.across ?? (screens.area ? autoAcross(screens.area) : AUTO_ACROSS), most));
  const surfaces = $derived(readControllers(engine.show));
  const barSurface = $derived(pickSurface(engine.show, s.bars.playbackSurface));
</script>

<div class="cfg">
  <div class="row"><span class="k">This window is</span>
    {#each [1, 2, 3, 4] as n}<button type="button" class="btn" class:on={screens.number === n} onclick={() => screens.setNumber(n)}>Screen {n}</button>{/each}
    <input class="m" type="number" min="1" max="99" placeholder="other" bind:value={other} onchange={() => other && screens.setNumber(Number(other))} />
    <span class="dim">Devices on the same screen number show the same windows. Open a window as a fixed screen with ?screen=2 in the address.</span>
  </div>
  {#if rights.canProgram}
  <div class="row"><span class="k">Screen type</span>
    {#each TYPES as t}<button type="button" class="btn" class:on={stype === t.id} onclick={() => screens.setBars(t.bars)}>{t.label}</button>{/each}
    <span class="dim">{TYPES.find((t) => t.id === stype)?.hint}</span>
  </div>
  <div class="row"><span class="k">Scale</span>
    <span class="scales">{#each SCALES as n}<button type="button" class="btn" class:on={(s.bars.scale ?? 100) === n} onclick={() => screens.setBars({ scale: n === 100 ? undefined : n })}>{n}%</button>{/each}</span>
    <span class="dim">Everything on this screen: header, command line, windows, bars and pop-ups. A window's own Font size comes on top.</span>
  </div>
  {#if ws}
  <div class="row"><span class="k">Grid</span>
    <span class="m val">{across} across</span>
    <button type="button" class="btn" disabled={across <= 2} onclick={() => screens.setAcross(across - 1)}>Bigger cells</button>
    <button type="button" class="btn" disabled={across >= most} onclick={() => screens.setAcross(across + 1)}>Smaller cells</button>
    <button type="button" class="btn" class:on={s.across === undefined} onclick={() => screens.setAcross()}>Auto</button>
    <span class="dim">Cells stay as square as fits; the rows follow from the height. Windows are scaled to the new grid.</span>
  </div>
  {/if}
  <div class="row"><span class="k">Show</span>
    {#each BARS as b}{@const on = s.bars[b.key] !== false}<button type="button" class="btn" class:on onclick={() => screens.setBars({ [b.key]: !on })}>{b.label}</button>{/each}
    <span class="dim">Without Header and View bar, a small Menu key sits in the top right corner. Grand master off hides the Grand Master fader and B.O.</span>
  </div>
  {#if ws}
  <div class="row"><span class="k">Bottom panel</span>
    {#each PANELS as p}<button type="button" class="btn" class:on={panel === p.id} onclick={() => screens.setBars(p.bars)}>{p.label}</button>{/each}
    {#if panel === 'auto' && s.bars.windows !== false}
      <span class="sep"></span><span class="k2">Height</span>
      {#each [3, 4, 5] as n}<button type="button" class="btn" class:on={(s.bars.panelRows ?? 3) === n} onclick={() => screens.setBars({ panelRows: n })}>{n} rows</button>{/each}
    {/if}
    <span class="dim">{PANELS.find((p) => p.id === panel)?.hint}</span>
  </div>
  {/if}
  {#if (ws && (panel === 'both' || panel === 'auto')) || stype === 'split'}
  <div class="row"><span class="k">Order</span>
    <button type="button" class="btn" class:on={!s.bars.playbackFirst} onclick={() => screens.setBars({ playbackFirst: false })}>Encoders on top</button>
    <button type="button" class="btn" class:on={!!s.bars.playbackFirst} onclick={() => screens.setBars({ playbackFirst: true })}>Playbacks on top</button>
  </div>
  {/if}
  {#if (ws && s.bars.encoderBar && panel !== 'auto') || stype === 'split'}
  <div class="row"><span class="k">Encoder bar</span>
    <span class="k2">Height</span>
    <button type="button" class="btn" class:on={!s.bars.encoderRows} onclick={() => screens.setBars({ encoderRows: undefined })}>Standard</button>
    {#each [3, 4, 5, 6, 7, 8] as n}<button type="button" class="btn" class:on={s.bars.encoderRows === n} onclick={() => screens.setBars({ encoderRows: n })}>{n} rows</button>{/each}
    <span class="dim">{ws ? 'Taller: bigger keys and encoders.' : 'The divide: the playback bar takes the rest.'}</span>
  </div>
  {/if}
  {#if s.bars.playbackBar}
  <div class="row"><span class="k">Playback bar</span>
    {#each surfaces as c (c.id)}<button type="button" class="btn" class:on={barSurface?.id === c.id} onclick={() => screens.setBars({ playbackSurface: c.id })}>{c.number} {c.name}</button>{/each}
    <span class="dim">The surface under this screen (Menu, Surfaces). Every surface follows the page.</span>
  </div>
  <div class="row"><span class="k">Bar display</span>
    {#each [['auto', 'Auto'], ['labels', 'Labels'], ['controls', 'Controls'], ['info', 'Display only']] as [v, l]}
      <button type="button" class="btn" class:on={(s.bars.playbackDisplay ?? 'auto') === v} onclick={() => screens.setBars({ playbackDisplay: v as 'auto' | 'labels' | 'controls' | 'info' })}>{l}</button>
    {/each}
    <span class="sep"></span>
    <span class="k2">Height</span>
    {#if s.bars.windows === false}<span class="dim2">fills the screen</span>{:else if panel === 'auto'}<span class="dim2">set under Bottom panel</span>{:else}
    {#each [1, 2, 3, 4] as n}<button type="button" class="btn" class:on={(s.bars.playbackRows ?? 1) === n} onclick={() => screens.setBars({ playbackRows: n })}>{n} row{n === 1 ? '' : 's'}</button>{/each}{/if}
    <span class="dim">Auto: faders, dials and keys when the bar is tall enough, else slim labels. Display only: no keys or knobs, just what each executor shows.</span>
  </div>
  <div class="row"><span class="k">Page keys</span>
    {#each [[undefined, 'Left'], ['top', 'Top'], ['off', 'Off']] as [v, l]}<button type="button" class="btn" class:on={s.bars.pageKeys === v} onclick={() => screens.setBars({ pageKeys: v as 'top' | 'off' | undefined })}>{l}</button>{/each}
    <span class="dim">Where Setup and the page selector sit: a column at the left of the playback bar, a strip over it, or Off: no room taken; hold any executor for Setup.</span>
  </div>
  {/if}
  <div class="row"><span class="k">Pop-ups</span>
    <button type="button" class="btn" class:on={!s.bars.popups} onclick={() => screens.setBars({ popups: undefined })}>This screen</button>
    {#each [1, 2, 3, 4].filter((n) => n !== screens.number) as n}<button type="button" class="btn" class:on={s.bars.popups === n} onclick={() => screens.setBars({ popups: n })}>Screen {n}</button>{/each}
    <span class="dim">Where pop-ups opened here show: executor and sequence settings, editors, Color picker, Help, Store / Copy / Delete questions. Lists and the calculator stay by your finger. Nobody on that screen: they open here.</span>
  </div>
  {#if ws}
  <div class="row"><span class="k">Windows</span>
    <button type="button" class="btn" class:on={s.locked} onclick={() => screens.setLocked(!s.locked)}>{s.locked ? 'Locked' : 'Lock windows'}</button>
    <button type="button" class="btn red" onclick={() => screens.clearScreen()}>Clear screen</button>
    <span class="dim">Locked: no moving, resizing or adding windows, for the show.</span>
  </div>
  {/if}
  {:else}
  <div class="row"><span class="k">Rights</span><span>Playback only. A screen with Full rights changes this in Menu, Network, Connected screens.</span></div>
  {/if}
</div>

<style>
  .cfg { padding: 4px 0; }
  .row { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; min-height: 56px; border-bottom: 1px solid #242424; padding: 6px 12px; }
  .sep { width: 16px; }
  .k2 { color: #a8a8a8; }
  .dim2 { color: var(--dim); }
  .k { width: 130px; flex: none; color: #a8a8a8; }
  .val { min-width: 70px; color: var(--bright); font-size: 14px; }
  .btn { height: 44px; min-width: 44px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .scales { display: flex; flex-wrap: wrap; gap: 6px; }
  .scales .btn { width: 58px; padding: 0; }
  .btn.red { border-color: #5a2a2a; color: #f0a49a; }
  input { width: 80px; height: 44px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 8px; font: inherit; user-select: text; }
  .dim { font-size: 11px; flex-basis: 100%; padding-left: 136px; }
</style>
