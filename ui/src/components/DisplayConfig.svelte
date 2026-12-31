<script lang="ts">
  // MA3's Configure Display: which screen this browser window is, its parts,
  // its grid and the layout lock. Kept per screen number in the show.
  // A picture of the screen (tap a part to show or hide it) with the settings
  // of each panel inside it. Nothing comes or goes: what doesn't apply is grey.
  import { screens } from '../lib/screen.svelte';
  import { canScale } from '../lib/pageScale';
  import { encoderBarPx, fitScreen, maxAcross, SCALES, type Bars } from '../lib/layout';
  import { rights } from '../lib/rights.svelte';
  import { engine } from '../lib/engine.svelte';
  import { pickSurface, readControllers } from '../lib/controllers';
  import { controller } from '../lib/controller.svelte';
  import { device } from '../lib/device.svelte';
  import SetCell from './SetCell.svelte';

  const st = $derived(screens.stored);
  const b = $derived(st.bars);
  const set = (p: Partial<Bars>) => screens.setBars(p);
  const win = $derived(b.windows !== false);
  const both = $derived(b.encoderBar && b.playbackBar);
  const turns = $derived(both && win && !!b.autoPanel);

  let VW = $state(innerWidth), VH = $state(innerHeight);
  // The window area this screen gets with the parts that are on (the grid itself is not drawn while the Menu is open).
  const area = $derived.by(() => {
    const enc = b.encoderBar ? encoderBarPx(b) : 0, pb = b.playbackBar ? (b.playbackRows ?? 1) * 64 + (b.pageKeys === 'top' ? 42 : 0) : 0;
    const bars = turns ? (b.panelRows ?? 3) * 64 : enc + pb;
    return { w: VW - (b.viewBar ? 86 : 0), h: Math.max(120, VH - (b.header !== false ? 38 : 0) - (b.commandLine ? 42 : 0) - bars) };
  });
  const s = $derived(fitScreen(st, area));
  const most = $derived(maxAcross(area));
  const surfaces = $derived(readControllers(engine.show));
  const surface = $derived(pickSurface(engine.show, b.playbackSurface));

  const off = { header: false, viewBar: false, commandLine: false, windows: false, autoPanel: false };
  const TYPES: { label: string; bars: Partial<Bars> }[] = [
    { label: 'Workspace', bars: { windows: true, header: true, viewBar: true, commandLine: true } },
    { label: 'Encoders', bars: { ...off, encoderBar: true, playbackBar: false } },
    { label: 'Playbacks', bars: { ...off, encoderBar: false, playbackBar: true } },
    { label: 'Both bars', bars: { ...off, encoderBar: true, playbackBar: true } },
  ];
  const type = $derived(win ? 0 : both ? 3 : b.encoderBar ? 1 : 2);
  const SHOWS = [['auto', 'Auto'], ['labels', 'Labels'], ['controls', 'Controls'], ['info', 'Display only']] as const;
  const PAGE = [[undefined, 'Left'], ['top', 'Top'], ['off', 'Hidden']] as const;
  const rows = (n: number) => `${n} row${n === 1 ? '' : 's'}`;
  const turnRows = $derived([3, 4, 5].map((n) => ({ label: rows(n), on: (b.panelRows ?? 3) === n, run: () => set({ panelRows: n }) })));
  const encRows = $derived([{ label: 'Standard', on: !b.encoderRows || b.encoderRows <= 3, run: () => set({ encoderRows: undefined }) }, ...[4, 5, 6, 7, 8].map((n) => ({ label: rows(n), on: b.encoderRows === n, run: () => set({ encoderRows: n }) }))]);
  const pbRows = $derived([1, 2, 3, 4].map((n) => ({ label: rows(n), on: (b.playbackRows ?? 1) === n, run: () => set({ playbackRows: n }) })));
  const eo = $derived(turns ? turnRows : encRows), po = $derived(turns ? turnRows : pbRows);
  const cur = (o: { label: string; on: boolean }[]) => o.find((x) => x.on)?.label ?? '';
  const auto = $derived(st.across === undefined);
  const LOW = 8;
  const acrossOpts = $derived([{ label: `Auto`, on: auto, run: () => screens.setAcross() }, ...Array.from({ length: Math.max(1, most - LOW + 1) }, (_, i) => LOW + i).map((n) => ({ label: `${n} across`, on: !auto && s.grid.cols === n, run: () => screens.setAcross(n) }))]);
  const acrossPos = $derived(s.grid.cols - LOW + 1);
  // The picture: every part at its height on this screen, but never too thin to tap.
  const share = (px: number) => `${Math.round((px / VH) * 1000) / 10}%`;
  const encPx = $derived(turns ? (b.panelRows ?? 3) * 64 : encoderBarPx(b)), pbPx = $derived((turns ? b.panelRows ?? 3 : b.playbackRows ?? 1) * 64);
  const order = $derived(b.playbackFirst ? ['p', 'e'] : ['e', 'p']);
</script>

<svelte:window bind:innerWidth={VW} bind:innerHeight={VH} />

{#snippet screen()}<SetCell name="This is" value="Screen {screens.number}" opts={Array.from({ length: 8 }, (_, i) => ({ label: `Screen ${i + 1}`, on: screens.number === i + 1, run: () => screens.setNumber(i + 1) }))} />{/snippet}
{#snippet kind()}<SetCell name="Screen type" value={TYPES[type].label} opts={TYPES.map((t, i) => ({ label: t.label, on: i === type, run: () => set(t.bars) }))} />{/snippet}
{#snippet scale()}<SetCell name="Scale" step off={!canScale()} dead={!canScale()} hint="Works in the Pult app and on an iPad. In a browser on a computer, zoom with Cmd + and Cmd − (Ctrl on Windows and Linux)." value={canScale() ? `${b.scale ?? 100} %` : 'Pult app'} opts={SCALES.map((n) => ({ label: `${n} %`, on: (b.scale ?? 100) === n, run: () => set({ scale: n === 100 ? undefined : n }) }))} />{/snippet}
{#snippet popups()}<SetCell name="Pop-ups open on" value={b.popups ? `Screen ${b.popups}` : 'This screen'} opts={[{ label: 'This screen', on: !b.popups, run: () => set({ popups: undefined }) }, ...[1, 2, 3, 4].filter((n) => n !== screens.number).map((n) => ({ label: `Screen ${n}`, on: b.popups === n, run: () => set({ popups: n }) }))]} />{/snippet}
{#snippet keysTo()}<SetCell name="Controller keys go to" value={controller.takesInput ? 'This screen' : controller.otherTakes ? 'Another screen' : 'Not this screen'} on={controller.takesInput} toggle={() => (controller.takesInput = !controller.takesInput)} hint="Which screen the command keys and encoders of your controllers work on" />{/snippet}
{#snippet full()}<SetCell name="Full screen" on={device.fullscreen} off={!device.canFullscreen} dead={!device.canFullscreen} toggle={() => device.toggleFullscreen()} />{/snippet}
{#snippet lock()}<SetCell key name="Lock" off={!win} on={st.locked} toggle={() => screens.setLocked(!st.locked)} />{/snippet}
{#snippet clear()}<SetCell key name="All windows" off={!win} value="Clear" run={() => screens.clearScreen()} />{/snippet}
{#snippet gm()}<SetCell key name="Grand master" off={!b.encoderBar && !b.playbackBar} on={b.grandMaster !== false} toggle={() => set({ grandMaster: b.grandMaster === false })} />{/snippet}
{#snippet surf()}<SetCell key objects name="Surface" off={!b.playbackBar} value={surface ? surface.name : 'None'} opts={surfaces.map((c) => ({ label: `${c.number} ${c.name}`, on: surface?.id === c.id, run: () => set({ playbackSurface: c.id }) }))} />{/snippet}
{#snippet shows()}<SetCell key name="Shows" off={!b.playbackBar} value={SHOWS.find(([v]) => v === (b.playbackDisplay ?? 'auto'))![1]} opts={SHOWS.map(([v, l]) => ({ label: l, on: (b.playbackDisplay ?? 'auto') === v, run: () => set({ playbackDisplay: v }) }))} />{/snippet}
{#snippet page()}<SetCell key name="Page keys" off={!b.playbackBar} value={PAGE.find(([v]) => v === b.pageKeys)![1]} opts={PAGE.map(([v, l]) => ({ label: l, on: b.pageKeys === v, run: () => set({ pageKeys: v }) }))} />{/snippet}
{#snippet swap()}<SetCell key plain name="Order" value="Swap" off={!both} dead={!both} run={() => set({ playbackFirst: !b.playbackFirst })} />{/snippet}
{#snippet autoKey()}<SetCell key name="Cells" value="Auto" off={!win} on={auto && win} toggle={() => screens.setAcross(auto ? s.grid.cols : undefined)} />{/snippet}
{#snippet cells()}<SetCell key step name="Across" off={!win} pos={acrossPos} min={1} value={String(s.grid.cols)} opts={acrossOpts} />{/snippet}
{#snippet encH()}<SetCell key step name="Height" off={!b.encoderBar} dead={!win && !b.playbackBar} value={!win && !b.playbackBar ? 'Fills' : cur(eo)} opts={eo} />{/snippet}
{#snippet pbH()}<SetCell key step name="Height" off={!b.playbackBar} dead={!win} value={win ? cur(po) : 'Fills'} opts={po} />{/snippet}
{#snippet turn()}<SetCell key name="Take turns" off={!both || !win} dead={!both || !win} on={turns} toggle={() => set({ autoPanel: !b.autoPanel })} hint="One bar at a time in one place: encoders while fixtures are selected, else playbacks." />{/snippet}

<!-- A panel's name: tap = show or hide it. -->
{#snippet name(label: string, on: boolean, tap: () => void, size = '')}
  <button type="button" class="tap" aria-pressed={on} onclick={tap}><b>{label}</b><span>{on ? size || 'On' : 'Off'}</span></button>
{/snippet}

{#if !rights.canProgram}
  <div class="only">{@render screen()}<p class="dim">Playback only. A device with Full rights changes that in Menu, Devices.</p></div>
{:else}
  <div class="page">
    <div class="top">{@render screen()}{@render kind()}{@render scale()}{@render popups()}{@render keysTo()}{@render full()}</div>
    <!-- The screen: each panel at its place and size, with its own settings in it. The keys share one grid, so they line up from panel to panel. -->
    <div class="dev">
      <div class="p thin" class:on={b.header !== false}>{@render name('Header', b.header !== false, () => set({ header: b.header === false }))}</div>
      <div class="row grow">
        <div class="p wins" class:on={win} style="--gx:{100 / s.grid.cols}%;--gy:{100 / s.grid.rows}%">
          {@render name('Windows', win, () => set({ windows: !win }), `${s.grid.cols} × ${s.grid.rows} cells`)}
          <div class="keys"><i></i>{@render lock()}{@render clear()}{@render autoKey()}{@render cells()}</div>
        </div>
        <div class="p side" class:on={b.viewBar}>{@render name('View bar', b.viewBar, () => set({ viewBar: !b.viewBar }))}</div>
      </div>
      <div class="p thin" class:on={b.commandLine}>{@render name('Command line', b.commandLine, () => set({ commandLine: !b.commandLine }))}</div>
      <div class="row bars" style="flex-grow:{win ? 0 : 1};flex-basis:{share((b.encoderBar ? encPx : 0) + (b.playbackBar ? pbPx : 0))}">
        <div class="stack">
          {#each order as o (o)}
            {#if o === 'e'}
              <div class="p keys" class:on={b.encoderBar} style="flex-grow:{b.encoderBar ? encPx : 0}">
                {@render name('Encoder bar', b.encoderBar, () => set({ encoderBar: !b.encoderBar }))}<i></i><i></i>{@render gm()}{@render encH()}
              </div>
            {:else}
              <div class="p keys" class:on={b.playbackBar} style="flex-grow:{b.playbackBar ? pbPx : 0}">
                {@render name('Playback bar', b.playbackBar, () => set({ playbackBar: !b.playbackBar }))}{@render surf()}{@render shows()}{@render page()}{@render pbH()}
              </div>
            {/if}
          {/each}
        </div>
        <!-- What the two bars share. -->
        <div class="side join">{@render swap()}{@render turn()}</div>
      </div>
    </div>
  </div>
{/if}

<style>
  .only { width: 320px; padding: 12px; }
  .page { height: 100%; min-height: 600px; display: flex; flex-direction: column; gap: 8px; padding: 12px; }
  .top { flex: none; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); grid-auto-rows: 68px; gap: 8px; }
  @media (max-width: 1100px) { .top { grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-rows: 60px; } }
  .dev { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 4px; padding: 8px; background: #000; box-shadow: inset 0 0 0 1px #3a3a3a; border-radius: 8px; --side: clamp(92px, 11%, 170px); }
  .row { display: flex; gap: 4px; min-height: 0; }
  .grow { flex: 1; min-height: 130px; }
  .bars { flex-shrink: 1; min-height: 124px; }
  .stack { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .side { width: var(--side); flex: none; }
  .p { position: relative; min-width: 0; display: flex; background: #161616; box-shadow: inset 0 0 0 1px #2a2a2a; }
  .p.on { background: #1d3322; box-shadow: inset 0 0 0 1px #3d6e45; }
  .thin { height: 40px; flex: none; }
  .tap { flex: 1; min-width: 0; align-self: stretch; border: 0; background: none; padding: 0 14px; display: flex; flex-wrap: wrap; align-items: center; align-content: center; gap: 2px 10px; text-align: left; color: #8a8a8a; font-size: 13px; }
  .tap b { font-size: 14px; font-weight: 700; color: #8a8a8a; } .p.on .tap b { color: #fff; } .p.on .tap { color: #8fd69a; }
  .p.side .tap { flex-flow: column; justify-content: center; padding: 0 2px; gap: 4px; }
  /* Name, three keys, the size: the same columns in every panel. */
  .keys { display: grid; grid-template-columns: minmax(0, 1fr) repeat(3, clamp(92px, 18.5%, 170px)) clamp(146px, 18%, 200px); gap: 6px; align-items: center; padding-right: 8px; }
  .p.keys { flex: 0 1 56px; min-height: 56px; }
  .wins { flex: 1; flex-direction: column; }
  .wins .tap { flex-flow: column; justify-content: center; gap: 4px; font-size: 15px; } .wins .tap b { font-size: 18px; }
  .wins .keys { height: 60px; flex: none; }
  .wins.on { background: #0b110c; background-image: linear-gradient(90deg, #203024 1px, transparent 1px), linear-gradient(#203024 1px, transparent 1px); background-size: var(--gx) var(--gy); }
  .wins.on .tap b, .wins.on .tap span { background: #0b110c; padding: 2px 10px; }
  .wins.on :global(.key:not(.on)) { background: #26302a; }
  .join { display: flex; flex-direction: column; justify-content: center; gap: 6px; padding: 0 8px; }
</style>
