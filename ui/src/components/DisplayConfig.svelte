<script lang="ts">
  // MA3's Configure Display: which screen this browser window is, its parts,
  // its grid and the layout lock. Kept per screen number in the show.
  // PROTOTYPE: three layouts, picked with ?cfg=a|b|c.
  import { screens } from '../lib/screen.svelte';
  import { encoderBarPx, fitScreen, maxAcross, SCALES, type Bars } from '../lib/layout';
  import { rights } from '../lib/rights.svelte';
  import { engine } from '../lib/engine.svelte';
  import { pickSurface, readControllers } from '../lib/controllers';
  import SetCell from './SetCell.svelte';

  const lay = new URLSearchParams(location.search).get('cfg') ?? 'a';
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
  const cur = (o: { label: string; on: boolean }[]) => o.find((x) => x.on)?.label ?? '';
  const auto = $derived(st.across === undefined);
  const LOW = 8;
  const acrossOpts = $derived([{ label: `Auto`, on: auto, run: () => screens.setAcross() }, ...Array.from({ length: Math.max(1, most - LOW + 1) }, (_, i) => LOW + i).map((n) => ({ label: `${n} across`, on: !auto && s.grid.cols === n, run: () => screens.setAcross(n) }))]);
  const acrossPos = $derived(s.grid.cols - LOW + 1);
  // The picture: every part at its height on this screen, but never too thin to tap.
  const share = (px: number) => `${Math.round((px / VH) * 1000) / 10}%`;
  const encPx = $derived(turns ? (b.panelRows ?? 3) * 64 : encoderBarPx(b)), pbPx = $derived((turns ? b.panelRows ?? 3 : b.playbackRows ?? 1) * 64);
  type Opts = { label: string; on: boolean; run: () => void }[];
  const order = $derived(b.playbackFirst ? ['p', 'e'] : ['e', 'p']);
</script>

<svelte:window bind:innerWidth={VW} bind:innerHeight={VH} />

{#snippet screen()}<SetCell name="This is" value="Screen {screens.number}" opts={Array.from({ length: 8 }, (_, i) => ({ label: `Screen ${i + 1}`, on: screens.number === i + 1, run: () => screens.setNumber(i + 1) }))} />{/snippet}
{#snippet kind()}<SetCell name="Screen type" value={TYPES[type].label} opts={TYPES.map((t, i) => ({ label: t.label, on: i === type, run: () => set(t.bars) }))} />{/snippet}
{#snippet scale()}<SetCell name="Scale" step value="{b.scale ?? 100} %" opts={SCALES.map((n) => ({ label: `${n} %`, on: (b.scale ?? 100) === n, run: () => set({ scale: n === 100 ? undefined : n }) }))} />{/snippet}
{#snippet popups()}<SetCell name="Pop-ups open on" value={b.popups ? `Screen ${b.popups}` : 'This screen'} opts={[{ label: 'This screen', on: !b.popups, run: () => set({ popups: undefined }) }, ...[1, 2, 3, 4].filter((n) => n !== screens.number).map((n) => ({ label: `Screen ${n}`, on: b.popups === n, run: () => set({ popups: n }) }))]} />{/snippet}
{#snippet header()}<SetCell name="Header" on={b.header !== false} toggle={() => set({ header: b.header === false })} />{/snippet}
{#snippet viewbar()}<SetCell name="View bar" on={b.viewBar} toggle={() => set({ viewBar: !b.viewBar })} />{/snippet}
{#snippet cmd()}<SetCell name="Command line" on={b.commandLine} toggle={() => set({ commandLine: !b.commandLine })} />{/snippet}
{#snippet windows()}<SetCell name="Windows" on={win} toggle={() => set({ windows: !win })} />{/snippet}
{#snippet cells()}<SetCell name="Cells" step off={!win} pos={acrossPos} min={1} value="{s.grid.cols} {auto ? '· Auto' : 'across'}" opts={acrossOpts} />{/snippet}
{#snippet lock()}<SetCell name="Lock windows" off={!win} on={st.locked} toggle={() => screens.setLocked(!st.locked)} />{/snippet}
{#snippet clear()}<SetCell name="Take all windows off" off={!win} value="Clear" run={() => screens.clearScreen()} />{/snippet}
{#snippet enc()}<SetCell name="Encoder bar" on={b.encoderBar} toggle={() => set({ encoderBar: !b.encoderBar })} />{/snippet}
{#snippet encH()}<SetCell name="Height" step off={!b.encoderBar} dead={!win && !b.playbackBar} value={!win && !b.playbackBar ? 'Fills' : cur(turns ? turnRows : encRows)} opts={turns ? turnRows : encRows} />{/snippet}
{#snippet gm()}<SetCell name="Grand master" off={!b.encoderBar && !b.playbackBar} on={b.grandMaster !== false} toggle={() => set({ grandMaster: b.grandMaster === false })} />{/snippet}
{#snippet pb()}<SetCell name="Playback bar" on={b.playbackBar} toggle={() => set({ playbackBar: !b.playbackBar })} />{/snippet}
{#snippet pbH()}<SetCell name="Height" step off={!b.playbackBar} dead={!win} value={!win ? 'Fills' : cur(turns ? turnRows : pbRows)} opts={turns ? turnRows : pbRows} />{/snippet}
{#snippet surf()}<SetCell name="Surface" off={!b.playbackBar} value={surface ? surface.name : 'None'} opts={surfaces.map((c) => ({ label: `${c.number} ${c.name}`, on: surface?.id === c.id, run: () => set({ playbackSurface: c.id }) }))} />{/snippet}
{#snippet shows()}<SetCell name="Shows" off={!b.playbackBar} value={SHOWS.find(([v]) => v === (b.playbackDisplay ?? 'auto'))![1]} opts={SHOWS.map(([v, l]) => ({ label: l, on: (b.playbackDisplay ?? 'auto') === v, run: () => set({ playbackDisplay: v }) }))} />{/snippet}
{#snippet page()}<SetCell name="Page keys" off={!b.playbackBar} value={PAGE.find(([v]) => v === b.pageKeys)![1]} opts={PAGE.map(([v, l]) => ({ label: l, on: b.pageKeys === v, run: () => set({ pageKeys: v }) }))} />{/snippet}
{#snippet swap()}<SetCell name="On top" off={!both} dead={!both} value={b.playbackFirst ? 'Playbacks' : 'Encoders'} opts={[{ label: 'Encoders', on: !b.playbackFirst, run: () => set({ playbackFirst: false }) }, { label: 'Playbacks', on: !!b.playbackFirst, run: () => set({ playbackFirst: true }) }]} />{/snippet}
{#snippet turn()}<SetCell name="Take turns" off={!both || !win} dead={!both || !win} on={turns} toggle={() => set({ autoPanel: !b.autoPanel })} hint="One bar at a time in one place: encoders while fixtures are selected, else playbacks." />{/snippet}

<!-- The window area with its real cells. -->
{#snippet mini()}
  <div class="pic" class:dim={!win} style="--ar:{area.w / area.h}"><div class="in" style="background-size:{100 / s.grid.cols}% {100 / s.grid.rows}%"><b>{s.grid.cols} × {s.grid.rows} cells</b></div></div>
{/snippet}
<!-- A part of the picture: tap = show or hide, minus and plus = its size. -->
{#snippet part(name: string, on: boolean, tap: () => void, size: string, opts: Opts | null, i: number, min: number, style: string, cls = '')}
  <div class="p {cls}" class:on {style}>
    <button type="button" class="tap" aria-pressed={on} onclick={tap}><b>{name}</b><span>{on ? size : 'Off'}</span></button>
    {#if opts}<span class="pms" class:hid={!on}>{#if cls === 'wins'}<button type="button" class="au" class:lit={auto} aria-pressed={auto} onclick={() => screens.setAcross(auto ? s.grid.cols : undefined)}>Auto</button>{/if}<button type="button" aria-label="{name}: smaller" disabled={!on || i <= min} onclick={() => opts[i - 1].run()}>−</button><button type="button" aria-label="{name}: bigger" disabled={!on || i >= opts.length - 1} onclick={() => opts[i + 1].run()}>+</button></span>{/if}
  </div>
{/snippet}

{#if !rights.canProgram}
  <div class="b"><div class="col">{@render screen()}</div><p class="dim">Playback only. A screen with Full rights changes the rest in Menu, Network, Connected screens.</p></div>
{:else if lay === 'a'}
  <div class="a">
    <div class="r top">{@render screen()}{@render kind()}{@render scale()}{@render popups()}</div>
    <div class="scr">
      <div class="r low">{@render header()}</div>
      <div class="mid">
        <div class="wc">{@render windows()}{@render cells()}{@render lock()}{@render clear()}</div>
        <div class="stage">{@render mini()}</div>
        <div class="vb">{@render viewbar()}</div>
      </div>
      <div class="r low">{@render cmd()}</div>
      <div class="bars">
        <div class="strips">
          {#each order as o (o)}
            {#if o === 'e'}<div class="strip">{@render enc()}{@render encH()}{@render gm()}</div>
            {:else}<div class="strip">{@render pb()}{@render pbH()}{@render surf()}{@render shows()}{@render page()}</div>{/if}
          {/each}
        </div>
        <div class="join">{@render swap()}{@render turn()}</div>
      </div>
    </div>
  </div>
{:else if lay === 'b'}
  <div class="b">
    <div class="col"><h3>Screen</h3>{@render screen()}{@render kind()}{@render scale()}{@render popups()}{@render header()}{@render cmd()}</div>
    <div class="col"><h3>Windows</h3>{@render windows()}{@render cells()}{@render lock()}{@render viewbar()}{@render clear()}</div>
    <div class="col"><h3>Encoder bar</h3>{@render enc()}{@render encH()}{@render gm()}{@render swap()}{@render turn()}</div>
    <div class="col"><h3>Playback bar</h3>{@render pb()}{@render pbH()}{@render surf()}{@render shows()}{@render page()}</div>
  </div>
{:else}
  {@const eo = turns ? turnRows : encRows}{@const po = turns ? turnRows : pbRows}
  <div class="c">
    <div class="left"><div class="dev" style="--ar:{VW / VH}">
      {@render part('Header', b.header !== false, () => set({ header: b.header === false }), '', null, 0, 0, `flex:0 0 ${share(36)}`)}
      <div class="dm">
        {@render part('Windows', win, () => set({ windows: !win }), `${s.grid.cols} × ${s.grid.rows} cells`, acrossOpts, acrossPos, 1, `flex:1;--gx:${100 / s.grid.cols}%;--gy:${100 / s.grid.rows}%`, 'wins')}
        {@render part('View bar', b.viewBar, () => set({ viewBar: !b.viewBar }), '', null, 0, 0, `flex:0 0 ${b.viewBar ? 10 : 7}%`, 'side')}
      </div>
      {@render part('Command line', b.commandLine, () => set({ commandLine: !b.commandLine }), '', null, 0, 0, `flex:0 0 ${share(40)}`)}
      {#each order as o (o)}
        {#if o === 'e'}{@render part('Encoder bar', b.encoderBar, () => set({ encoderBar: !b.encoderBar }), !win && !b.playbackBar ? 'Fills the screen' : cur(eo), !win && !b.playbackBar ? null : eo, eo.findIndex((x) => x.on), 0, b.encoderBar ? (!win && !b.playbackBar ? 'flex:1' : `flex:0 0 ${share(encPx)}`) : 'flex:0 0 0')}
        {:else}{@render part('Playback bar', b.playbackBar, () => set({ playbackBar: !b.playbackBar }), !win ? 'Fills the rest' : cur(po), !win ? null : po, po.findIndex((x) => x.on), 0, b.playbackBar ? (!win ? 'flex:1' : `flex:0 0 ${share(pbPx)}`) : 'flex:0 0 0')}{/if}
      {/each}
    </div></div>
    <div class="right">
      <h3>Screen</h3><div class="g">{@render screen()}{@render kind()}{@render scale()}{@render popups()}</div>
      <h3>Windows</h3><div class="g">{@render lock()}{@render clear()}</div>
      <h3>Bars</h3><div class="g">{@render swap()}{@render turn()}{@render gm()}{@render page()}</div>
      <h3>Playback bar</h3><div class="g">{@render surf()}{@render shows()}</div>
    </div>
  </div>
{/if}

<style>
  h3 { margin: 0; font-size: 12px; font-weight: 600; color: #a8a8a8; }
  /* A · the page is the screen: every setting sits on the part it changes. */
  .a { height: 100%; min-height: 610px; display: flex; flex-direction: column; gap: 12px; padding: 12px; }
  .r { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; gap: 4px; height: 68px; flex: none; }
  .r.low { height: 48px; }
  .low :global(.st) { min-height: 0; flex-direction: row; align-items: center; justify-content: center; gap: 10px; }
  .scr { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 4px; }
  .mid { flex: 1; min-height: 0; display: flex; gap: 4px; }
  .wc { width: 20%; min-width: 190px; display: grid; grid-auto-rows: 1fr; gap: 4px; }
  .wc :global(.st) { min-height: 0; gap: 2px; }
  .stage { flex: 1; min-width: 0; container-type: size; display: flex; align-items: center; justify-content: center; background: #0a0a0a; }
  .vb { width: 11%; min-width: 96px; }
  .bars { display: flex; gap: 4px; flex: none; }
  .strips { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .strip { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 4px; height: 68px; background: #161616; }
  .join { width: 11%; min-width: 132px; display: grid; grid-auto-rows: 1fr; gap: 4px; }
  /* True to the screen: as big as the box allows in the area's proportions. */
  .pic { width: min(100cqw - 16px, (100cqh - 16px) * var(--ar)); aspect-ratio: var(--ar); }
  .in { position: relative; width: 100%; height: 100%; background-color: #000; background-image: linear-gradient(90deg, #1f1f1f 1px, transparent 1px), linear-gradient(#1f1f1f 1px, transparent 1px); border: solid #1f1f1f; border-width: 0 1px 1px 0; }
  .pic.dim .in { background: #101010; }
  .in { display: flex; align-items: center; justify-content: center; } .in b { background: #000; padding: 4px 12px; font-size: 15px; color: #d6d6d6; }
  /* B · one column per part. */
  .b { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 16px; padding: 14px 16px; max-width: 1500px; margin: 0 auto; container-type: inline-size; }
  .col { display: grid; grid-auto-rows: 80px; gap: 4px; align-content: start; }
  .col h3, .b h3 { height: 24px; align-self: end; }
  .b .col { grid-template-rows: 24px; }
  /* C · a picture of the screen, the rest in cells beside it. */
  .c { height: 100%; min-height: 600px; display: flex; gap: 20px; padding: 14px 16px; }
  .left { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: center; container-type: size; }
  .dev { width: min(100cqw, 100cqh * var(--ar)); aspect-ratio: var(--ar); display: flex; flex-direction: column; gap: 4px; padding: 8px; background: #000; border: 1px solid #3a3a3a; border-radius: 10px; }
  .dm { flex: 1; min-height: 0; display: flex; gap: 4px; }
  .p { position: relative; min-height: 40px; min-width: 0; display: flex; background: #161616; box-shadow: inset 0 0 0 1px #2a2a2a; }
  .p.on { background: #1d3322; box-shadow: inset 0 0 0 1px #3d6e45; }
  .tap { flex: 1; min-width: 0; border: 0; background: none; padding: 0 14px; display: flex; align-items: center; gap: 10px; text-align: left; color: #8a8a8a; font-size: 13px; }
  .tap b { font-size: 14px; font-weight: 700; color: #8a8a8a; } .p.on b { color: #fff; } .p.on .tap { color: #8fd69a; }
  .side .tap { flex-direction: column; justify-content: center; text-align: center; padding: 0 2px; gap: 4px; }
  .side { min-width: 48px; } .side .tap b { font-size: 13px; }
  .wins .tap { flex-direction: column; justify-content: center; gap: 4px; }
  .wins.on { background: #0b110c; background-image: linear-gradient(90deg, #203024 1px, transparent 1px), linear-gradient(#203024 1px, transparent 1px); background-size: var(--gx) var(--gy); }
  .wins.on b, .wins.on .tap span { background: #0b110c; padding: 2px 10px; } .wins b { font-size: 18px; } .wins .tap { font-size: 15px; }
  .pms { display: flex; gap: 2px; flex: none; align-items: stretch; }
  .pms.hid { visibility: hidden; }
  .pms button { width: 48px; border: 0; background: rgba(255, 255, 255, .09); color: #fff; font-size: 22px; padding: 0; } .pms button:disabled { color: #55705a; }
  .wins .pms { position: absolute; right: 10px; bottom: 10px; height: 44px; } .wins .pms button { background: #2d2d2d; }
  .wins .pms .au { width: auto; padding: 0 16px; font-size: 14px; font-weight: 700; color: #8a8a8a; } .wins .pms .au.lit { background: #1d3322; color: #8fd69a; box-shadow: inset 0 0 0 1px #3d6e45; }
  .right { width: 432px; flex: none; display: flex; flex-direction: column; gap: 6px; justify-content: center; }
  .right h3:not(:first-child) { margin-top: 8px; }
  .g { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); grid-auto-rows: 68px; gap: 4px; }
  @media (max-width: 1000px) { .c { flex-direction: column; height: auto; } .left { height: 420px; flex: none; } .right { width: auto; } .g { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
</style>
