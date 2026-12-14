<script lang="ts">
  // Settings of the selected executor, laid out like MA3's Assign menu and
  // Sequence Settings: what the executor holds (Object), its keys and fader
  // (Handle), and the settings of the sequence it holds, in MA3's groups
  // (Playback, Speed, Protect, MIB). Executor settings belong to this
  // executor; sequence settings are shared by every executor holding it.
  // Lists (key functions, masters, groups) open in the right-hand pane, like
  // MA3's function list. Changes are show edits, so Oops undoes them.
  import { engine } from '../lib/engine.svelte';
  import { displayOf, EXEC_DISPLAYS, setDisplayValue, type ExecDisplay } from '../lib/execDisplay';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { ui } from '../lib/ui.svelte';
  import { surfaceOf } from '../lib/controllers';
  import { execKeys, execName, KEY_FUNCTIONS, keyLabel, speedMasterOf, speedMasterText } from '../lib/executors';
  import type { Assignment, FaderFunction, KeyFunction, Priority, TurnAction, Turns } from '../lib/types';
  import SpeedMasterPick from './SpeedMasterPick.svelte';

  let { onClose }: { onClose?: () => void } = $props();

  const show = $derived(engine.show);
  const e = $derived(show?.executors.find((x) => x.id === ui.selectedExecutor) ?? null);
  const keys = $derived(execKeys(e));
  // Its place on a surface (Menu > Surfaces): a key, a fader with a key or a knob with a key. One key, like MA3.
  const on = $derived(e ? surfaceOf(show, e.slot) : null);
  const hw = $derived(on ? { kind: on.exec.kind, key: !!on.exec.key, surface: `${on.surface.number} ${on.surface.name}` } : null);
  const keyAbove = $derived(!!on?.exec.key && !!on.exec.main && on.exec.key.y < on.exec.main.y);
  let err = $state('');

  const setDisplay = (d: ExecDisplay) => e && send({ cmd: 'set_ui', key: 'exec_display', value: setDisplayValue(engine.show, e.id, d) });
  async function send(cmd: Record<string, unknown>) {
    err = '';
    try { await engine.send(cmd as never); } catch (x) { err = (x as Error).message; }
  }

  // What the right-hand pane shows: the settings, or one list to pick from.
  type TurnPane = { layer: 'turn' | 'hold'; side: 'left' | 'right' };
  type Pane = 'settings' | 'object' | 'fader' | 'display' | 'speed' | 'rate' | 'exclusive' | { key: number } | TurnPane;
  let pane = $state<Pane>('settings');
  // Medium and small: one column, one tab per MA3 group.
  type Tab = 'exec' | 'playback' | 'speed' | 'protect' | 'mib' | 'master';
  let tab = $state<Tab>('playback');
  $effect(() => { void ui.selectedExecutor; pane = 'settings'; });
  const back = () => (pane = 'settings');
  const isKey = (p: Pane): p is { key: number } => typeof p === 'object' && 'key' in p;
  const isTurn = (p: Pane): p is TurnPane => typeof p === 'object' && 'layer' in p;
  const turnSel = (layer: string, side: string) => isTurn(pane) && pane.layer === layer && pane.side === side;
  const openTurn = (layer: 'turn' | 'hold', side: 'left' | 'right') => (pane = turnSel(layer, side) ? 'settings' : { layer, side });

  let rawWidth = $state(800);
  let rawHeight = $state(600);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const width = $derived(layoutPx(winCells, rawWidth, 0).w);
  const height = $derived(layoutPx(winCells, 0, rawHeight).h);
  // The pop-up grows to fit; a window has to fit its cells (no scrolling).
  const wide = $derived(width >= 640 && (!!onClose || height >= 470));
  const narrow = $derived(width < 420);

  function setKey(i: number, k: KeyFunction) {
    if (!e) return;
    const next = [...keys];
    next[i] = k;
    back();
    send({ cmd: 'edit', op: 'executor_keys', page: e.page, slot: e.slot, keys: next });
  }
  function setFader(f: FaderFunction) {
    if (!e) return;
    back();
    send({ cmd: 'edit', op: 'assign', page: e.page, slot: e.slot, assignment: e.assignment, fader: f, keys });
  }
  // MA3 encoder left / right: each direction of the knob fires any key
  // function, or the knob moves its value; a second layer while its key is
  // held (Pult). One side on Value makes the whole layer Value.
  const turns = $derived<Turns>(e?.turns ?? {});
  const layerOf = (layer: 'turn' | 'hold'): TurnAction | null => layer === 'turn' ? turns.turn ?? { kind: 'value' } : turns.hold ?? null;
  /** What one side shows: 'value', 'none' (hold layer off) or a key function. */
  function sideOf(layer: 'turn' | 'hold', side: 'left' | 'right'): KeyFunction | 'value' | 'none' {
    const a = layerOf(layer);
    return !a ? 'none' : a.kind === 'value' ? 'value' : a[side];
  }
  const sideLabel = (v: KeyFunction | 'value' | 'none') => v === 'value' ? 'Value' : v === 'none' ? 'Nothing' : keyLabel(v) || 'Empty';
  function setSide(layer: 'turn' | 'hold', side: 'left' | 'right', v: KeyFunction | 'value' | 'none') {
    if (!e) return;
    let a: TurnAction | null;
    if (v === 'value') a = { kind: 'value' };
    else if (v === 'none') a = null;
    else {
      const cur = layerOf(layer);
      const base = cur?.kind === 'keys' ? cur : { kind: 'keys' as const, left: 'empty' as KeyFunction, right: 'empty' as KeyFunction };
      a = { ...base, [side]: v };
    }
    const t: Turns = layer === 'turn' ? { turn: a ?? { kind: 'value' }, hold: turns.hold ?? null } : { turn: turns.turn ?? { kind: 'value' }, hold: a };
    back();
    send({ cmd: 'edit', op: 'executor_turns', page: e.page, slot: e.slot, turns: { turn: t.turn, ...(t.hold ? { hold: t.hold } : {}) } });
  }
  const FADERS: { id: FaderFunction; label: string; help: string }[] = [
    { id: 'master', label: 'Master', help: 'intensity of the sequence' },
    { id: 'temp', label: 'Temp', help: 'on while up' },
    { id: 'crossfade', label: 'X-Fade', help: 'end to end is a Go; the fader is the fade' },
    { id: 'rate', label: 'Rate', help: 'fade speed of this sequence, 50% = normal' },
    { id: 'speed', label: 'Speed', help: 'phaser speed of this sequence, 50% = normal' },
  ];
  const faderLabel = (f: FaderFunction) => FADERS.find((x) => x.id === f)?.label ?? f;

  const sm = $derived(speedMasterOf(e?.assignment));
  function assign(a: Assignment) {
    if (!e) return;
    back();
    send({ cmd: 'edit', op: 'assign', page: e.page, slot: e.slot, assignment: a, fader: 'master' });
  }
  function clearSlot() {
    if (!e) return;
    send({ cmd: 'edit', op: 'clear_slot', page: e.page, slot: e.slot }).then(() => (ui.selectedExecutor = null));
  }
  const seqId = $derived(e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null);
  const seq = $derived(seqId != null ? show?.sequences.find((s) => s.id === seqId) ?? null : null);
  // MA3 Assign menu, Object > Master / Group: grand, rate and group masters.
  const gm = $derived(e && typeof e.assignment === 'object' && 'group_master' in e.assignment ? e.assignment.group_master : null);
  const holds = $derived(!e || e.assignment === 'empty' ? 'Nothing'
    : seq ? `Sequence ${seq.id}` : sm != null ? `Speed master 3.${sm}` : gm != null ? `Group ${gm}` : show ? execName(show, e) : '');
  const hasRate = $derived((show?.executors ?? []).some((x) => x.assignment === 'rate_master' && x.id !== e?.id));
  const MASTER_HELP: Record<string, string> = {
    grand_master: 'The fader scales the intensity of everything on stage, programmer included.',
    rate_master: 'The fader scales every cue fade, delay and wait: 50% is normal, 100% twice as fast, 0 nearly stopped.',
  };
  const PRIORITIES: Priority[] = ['lowest', 'low', 'normal', 'high', 'highest'];
  const RESTARTS = [['first', 'First cue'], ['current', 'Current cue'], ['next', 'Next cue']] as const;
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
  function seqOption(field: string, value: unknown) {
    if (seq) send({ cmd: 'edit', op: 'update_sequence', id: seq.id, [field]: value });
  }
  // Exclusive groups: a Go on one sequence turns the others in its group off.
  const GROUPS = Array.from({ length: 16 }, (_, i) => i + 1);
  const members = (n: number) => (show?.sequences ?? []).filter((s) => s.exclusive_group === n);
  const others = $derived(seq?.exclusive_group ? members(seq.exclusive_group).filter((s) => s.id !== seq.id) : []);
  const bpm = $derived(sm != null ? engine.snap?.state.speed_bpm?.[String(sm)] ?? null : null);
  let bpmText = $state('');
  const masterText = (n: number | undefined, own: string) => (n ? `Speed 3.${n} · ${speedMasterText(engine.snap, n)}` : `None · ${own}`);
  // Which side shows in one-column layouts; pickers belong to their side.
  const paneTab = (p: Pane): Tab | null => p === 'settings' || p === 'object' ? null : p === 'fader' || p === 'display' || isKey(p) || isTurn(p) ? 'exec'
    : p === 'exclusive' ? 'protect' : 'speed';
  $effect(() => { const t = paneTab(pane); if (t && !wide) tab = t; });
  const tabs = $derived<{ id: Tab; label: string }[]>(!e ? [] : [
    { id: 'exec', label: narrow ? 'Keys' : 'Keys, fader' },
    ...(seq ? [{ id: 'playback', label: narrow ? 'Play' : 'Playback' }, { id: 'speed', label: 'Speed' }, { id: 'protect', label: narrow ? 'Prot.' : 'Protect' }, { id: 'mib', label: 'MIB' }] as { id: Tab; label: string }[]
      : sm != null ? [{ id: 'master' as Tab, label: `Speed 3.${sm}` }]
      : gm != null || e.assignment === 'grand_master' || e.assignment === 'rate_master' ? [{ id: 'master' as Tab, label: 'Master' }] : []),
  ]);
  $effect(() => { if (e && !wide && !tabs.some((t) => t.id === tab)) tab = tabs.length > 1 ? tabs[1].id : 'exec'; });
  // Which groups the sequence side shows: all of them, or the tab's.
  const showGroup = (g: Tab) => wide || tab === g;
</script>

{#snippet handle()}
  {#if e}
    <!-- Drawn like the executor on its surface: display on top, then the
         fader / knob and the key in their hardware order. -->
    <div class="sec">
      <div class="exec">
        {#if e.assignment !== 'empty'}
          <button type="button" class="tile part dpart" class:sel={pane === 'display'} onclick={() => (pane = pane === 'display' ? 'settings' : 'display')}>
            <span class="n">Display</span><span class="v">{EXEC_DISPLAYS.find((d) => d.id === displayOf(show, e.id))?.label}</span>
          </button>
        {/if}
        {#if keyAbove}{@render keyPart()}{/if}
        {#if hw?.kind !== 'key'}
          <button type="button" class="tile part fader" class:knob={hw?.kind === 'knob'} class:sel={pane === 'fader'} disabled={!seq} onclick={() => (pane = pane === 'fader' ? 'settings' : 'fader')}>
            <span class="n">{hw?.kind === 'knob' ? 'Knob' : 'Fader'}</span><span class="v">{seq ? faderLabel(e.fader) : sm != null ? 'Speed' : 'Master'}</span>
            {#if hw?.kind === 'knob'}<span class="dial" aria-hidden="true"></span>{:else}<span class="track" aria-hidden="true"></span>{/if}
          </button>
        {/if}
        {#if !keyAbove}{@render keyPart()}{/if}
          {#if seq && hw?.kind !== 'key'}
            {#each [['turn', 'Turn'], ['hold', 'Key held + turn']] as [layer, title]}
              {@const l = layer as 'turn' | 'hold'}
              <div class="turn">
                <span class="tt">{title}</span>
                <div class="lr">
                  {#each [['left', '◀'], ['right', '▶']] as [side, arrow]}
                    {@const sd = side as 'left' | 'right'}
                    {@const v = sideOf(l, sd)}
                    <button type="button" class="tile part ts" class:sel={turnSel(l, sd)} class:off={v === 'value' || v === 'none'} onclick={() => openTurn(l, sd)}>
                      <span class="n">{arrow} {sd === 'left' ? 'Left' : 'Right'}</span><span class="v">{sideLabel(v)}</span>
                    </button>
                  {/each}
                </div>
              </div>
            {/each}
          {/if}
        <div class="dim note">{hw ? `Surface ${hw.surface}: ${hw.kind === 'key' ? 'a key, no fader' : `a ${hw.kind}${hw.key ? ' with a key' : ', no key'}`}` : 'On no surface: add it in Menu, Surfaces, or move it'}</div>
      </div>
    </div>
  {/if}
{/snippet}

{#snippet keyPart()}
  {#if e && (hw?.key || hw?.kind === 'key' || !hw)}
    {#each keys.slice(0, 1) as k, i}
      <button type="button" class="tile part" class:sel={isKey(pane) && pane.key === i} onclick={() => (pane = isKey(pane) && pane.key === i ? 'settings' : { key: i })}>
        <span class="n">Key</span><span class="v">{keyLabel(k) || 'Empty'}</span>
      </button>
    {/each}
  {/if}
{/snippet}

{#snippet row(label: string, help: string)}
  <span class="k">{label}{#if help && !narrow}<span class="h">{help}</span>{/if}</span>
{/snippet}

{#snippet settings()}
  {#if seq}
    {#if showGroup('playback')}<div class="sec">
      <div class="sh">Playback</div>
      <div class="r">{@render row('Priority', 'wins over lower ones (LTP)')}
        <div class="seg">{#each PRIORITIES as p}<button type="button" class="tile c" class:sel={(seq.priority ?? 'normal') === p} onclick={() => seqOption('priority', p)}>{cap(p)}</button>{/each}</div>
      </div>
      <!-- MA3 Restart Mode: where Go / Flash / Temp start after Off; a loaded cue (Load) wins. -->
      <div class="r">{@render row('Restart', 'where it starts after Off')}
        <div class="seg">{#each RESTARTS as [m, l]}<button type="button" class="tile c" class:sel={(seq.restart ?? 'first') === m} onclick={() => seqOption('restart', m)}>{l}</button>{/each}</div>
      </div>
    </div>{/if}
    {#if showGroup('speed')}<div class="sec">
      <div class="sh">Speed</div>
      <div class="r">{@render row('Speed master', 'phasers follow it')}
        <button type="button" class="tile val" class:sel={pane === 'speed'} onclick={() => (pane = 'speed')}>{masterText(seq.speed_master, 'own Speed fader')}<span class="ch">›</span></button>
      </div>
      <div class="r">{@render row('Rate master', 'cue fades follow it')}
        <button type="button" class="tile val" class:sel={pane === 'rate'} onclick={() => (pane = 'rate')}>{masterText(seq.rate_master, 'own Rate fader')}<span class="ch">›</span></button>
      </div>
    </div>{/if}
    {#if showGroup('protect')}<div class="sec">
      <div class="sh">Protect</div>
      <div class="r">{@render row('Exclusive group', 'a Go turns the others off')}
        <button type="button" class="tile val" class:sel={pane === 'exclusive'} onclick={() => (pane = 'exclusive')}>
          {seq.exclusive_group ? `Group ${seq.exclusive_group}` : 'None'}<span class="sub">{!seq.exclusive_group ? 'runs alongside anything' : others.length ? `with ${others.map((s) => s.name || `Sequence ${s.id}`).join(', ')}` : 'alone in it so far'}</span><span class="ch">›</span>
        </button>
      </div>
      <div class="r">{@render row('Off when overridden', 'turns off when fully taken over')}
        <div class="seg two">
          <button type="button" class="tile c" class:sel={!seq.off_when_overridden} onclick={() => seqOption('off_when_overridden', false)}>Off</button>
          <button type="button" class="tile c" class:sel={!!seq.off_when_overridden} onclick={() => seqOption('off_when_overridden', true)}>On</button>
        </div>
      </div>
    </div>{/if}
    {#if showGroup('mib')}<div class="sec">
      <div class="sh">MIB</div>
      <div class="r">{@render row('Move in black', 'dark fixtures preset early')}
        <div class="seg two">
          <button type="button" class="tile c" class:sel={!seq.mib} onclick={() => seqOption('mib', false)}>Off</button>
          <button type="button" class="tile c" class:sel={!!seq.mib} onclick={() => seqOption('mib', true)}>On</button>
        </div>
      </div>
    </div>{/if}
  {:else if sm != null}
    <div class="sec">
      <div class="r">{@render row('Speed', '')}<span class="ro">{speedMasterText(engine.snap, sm)}{bpm ? ` · ${Math.round(bpm)} BPM at 50%` : ''}</span></div>
      <div class="r">{@render row('Tempo', 'tap Learn on the beat, or type it')}
        <div class="seg">
          <button type="button" class="tile c" onclick={() => send({ cmd: 'learn', master: sm })}>Learn (tap)</button>
          <input class="bpm" inputmode="decimal" placeholder="BPM" bind:value={bpmText} data-calc-title="Speed master 3.{sm} BPM" min="0" data-calc-unit="BPM"
            onchange={() => { if (Number(bpmText) > 0) { send({ cmd: 'speed_bpm', master: sm, bpm: Number(bpmText) }); bpmText = ''; } }}
            onkeydown={(ev) => { if (ev.key === 'Enter' && Number(bpmText) > 0) { send({ cmd: 'speed_bpm', master: sm, bpm: Number(bpmText) }); bpmText = ''; } }} />
          <button type="button" class="tile c" disabled={!bpm} onclick={() => send({ cmd: 'speed_bpm', master: sm, bpm: null })}>Clear BPM</button>
        </div>
      </div>
    </div>
  {:else if e && (e.assignment === 'grand_master' || e.assignment === 'rate_master')}
    <p class="dim">{MASTER_HELP[e.assignment]}</p>
  {:else if gm != null}
    <p class="dim">Group master: the fader scales the intensity of the fixtures in {show?.groups.find((g) => g.id === gm)?.name || `Group ${gm}`}, wherever their intensity comes from.</p>
  {:else}
    <p class="dim">{holds === 'Nothing' ? 'Nothing assigned. Tap Holds to pick a sequence, master or group, or type Assign Sequence 3 At Executor ' + (e ? `${e.page}.${e.slot}` : '1.1') + '.' : 'No settings for this object yet.'}</p>
  {/if}
{/snippet}

{#snippet picker()}
  {#if e}
    <div class="ph2">
      <span class="pt">{#if isTurn(pane)}{pane.layer === 'hold' ? 'Key held + turn' : 'Turn'} {pane.side} does{:else if isKey(pane)}Key {pane.key + 1} does{:else if pane === 'display'}Its label shows{:else if pane === 'fader'}{hw?.kind === 'knob' ? 'Knob' : 'Fader'} does{:else if pane === 'object'}Executor {e.page}.{e.slot} holds{:else if pane === 'speed'}Speed master of Sequence {seq?.id}{:else if pane === 'rate'}Rate master of Sequence {seq?.id}{:else}Exclusive group of Sequence {seq?.id}{/if}</span>
      <button type="button" class="tile c bk" onclick={back}>Done</button>
    </div>
    {#if pane === 'display'}
      <div class="list">
        {#each EXEC_DISPLAYS.filter((d) => seq || !d.seq) as d}
          <button type="button" class="tile" class:sel={displayOf(show, e.id) === d.id} onclick={() => { setDisplay(d.id); back(); }}><span class="l">{d.label}</span><span class="n">{d.hint}</span></button>
        {/each}
      </div>
    {:else if isTurn(pane)}
      {@const tp = pane}
      {@const cur = sideOf(tp.layer, tp.side)}
      <div class="list">
        {#if tp.layer === 'hold'}
          <button type="button" class="tile" class:sel={cur === 'none'} onclick={() => setSide(tp.layer, tp.side, 'none')}><span class="l">Nothing</span><span class="n">no second layer; the key works as usual</span></button>
        {/if}
        <button type="button" class="tile" class:sel={cur === 'value'} onclick={() => setSide(tp.layer, tp.side, 'value')}><span class="l">Value</span><span class="n">turning moves the {hw?.kind === 'knob' ? 'knob' : 'fader'} function, both ways</span></button>
        {#each KEY_FUNCTIONS as f}
          <button type="button" class="tile" class:sel={cur === f.id} onclick={() => setSide(tp.layer, tp.side, f.id)}><span class="l">{f.label || 'Empty'}</span><span class="n">{f.help}</span></button>
        {/each}
      </div>
      <div class="dim note">Each notch fires the function once. Needs an endless encoder or the screen knob; knobs with an end stop (like the F1's) always move the value.{#if tp.layer === 'hold'}{' '}With this layer, Go / Toggle / Off on the key fire when you let go, and not at all if you turned.{/if}</div>
    {:else if isKey(pane)}
      {@const i = pane.key}
      <div class="list">
        {#each KEY_FUNCTIONS as f}
          <button type="button" class="tile" class:sel={keys[i] === f.id} onclick={() => setKey(i, f.id)}><span class="l">{f.label || 'Empty'}</span><span class="n">{f.help}</span></button>
        {/each}
      </div>
    {:else if pane === 'fader'}
      <div class="list">
        {#each FADERS as f}
          <button type="button" class="tile" class:sel={e.fader === f.id} onclick={() => setFader(f.id)}><span class="l">{f.label}</span><span class="n">{f.help}</span></button>
        {/each}
      </div>
    {:else if pane === 'object'}
      <div class="sh">Sequences</div>
      <div class="list">
        {#each show?.sequences ?? [] as s}
          <button type="button" class="tile" class:sel={seq?.id === s.id} onclick={() => assign({ sequence: s.id })}><span class="l">{s.id} {s.name}</span><span class="n">{s.cues.length} cues</span></button>
        {/each}
      </div>
      <div class="sh">Masters</div>
      <div class="list">
        <button type="button" class="tile" class:sel={e.assignment === 'grand_master'} onclick={() => assign('grand_master')}><span class="l">Grand master</span><span class="n">everything on stage</span></button>
        <button type="button" class="tile" class:sel={e.assignment === 'rate_master'} disabled={hasRate} onclick={() => assign('rate_master')}><span class="l">Rate master</span><span class="n">{hasRate ? 'already on another executor' : 'every cue fade and wait'}</span></button>
      </div>
      <div class="sh">Group masters</div>
      <div class="list">
        {#each show?.groups ?? [] as g}
          <button type="button" class="tile" class:sel={gm === g.id} onclick={() => assign({ group_master: g.id })}><span class="l">{g.id} {g.name}</span><span class="n">{g.fixtures.length} fixtures</span></button>
        {:else}
          <span class="dim note">No groups yet. Store one first.</span>
        {/each}
      </div>
      <div class="sh">Speed masters</div>
      <SpeedMasterPick value={sm} none="keep what it holds" onPick={(n) => (n == null ? back() : assign({ speed_master: n }))} />
    {:else if (pane === 'speed' || pane === 'rate') && seq}
      {@const which = pane}
      <SpeedMasterPick value={which === 'speed' ? seq.speed_master : seq.rate_master}
        none={which === 'speed' ? 'own Speed fader' : 'own Rate fader'}
        onPick={(n) => { seqOption(which === 'speed' ? 'speed_master' : 'rate_master', n ?? 0); back(); }} />
    {:else if pane === 'exclusive' && seq}
      <div class="list grid">
        <button type="button" class="tile" class:sel={!seq.exclusive_group} onclick={() => { seqOption('exclusive_group', 0); back(); }}><span class="l">None</span><span class="n">no group</span></button>
        {#each GROUPS as n}
          {@const m = members(n).filter((s) => s.id !== seq.id)}
          <button type="button" class="tile" class:sel={seq.exclusive_group === n} class:idle={!m.length} onclick={() => { seqOption('exclusive_group', n); back(); }}>
            <span class="l">Group {n}</span><span class="n">{m.length ? m.map((s) => s.name || `Seq ${s.id}`).join(', ') : 'empty'}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
{/snippet}

<div class="ec" class:narrow class:win={!onClose} bind:clientWidth={rawWidth} bind:clientHeight={rawHeight}>
  {#if onClose}
    <div class="top">
      <span class="title">{e ? `Executor ${e.page}.${e.slot}` : 'Executor settings'}</span>
      {#if e && show}<span class="name">{execName(show, e)}</span>{/if}
      <span class="sp"></span>
      {@render actions()}
      <button type="button" class="tile c fx" onclick={onClose} aria-label="Close">✕</button>
    </div>
  {/if}
  {#if !e}
    <p class="dim">Tap an executor's label to select it. Then set its keys and fader here, or type Assign Sequence 3 At Executor 1.4.</p>
  {:else}
    <div class="obj">
      {#if !narrow}<span class="k">Holds</span>{/if}
      <button type="button" class="tile val" class:sel={pane === 'object'} onclick={() => (pane = pane === 'object' ? 'settings' : 'object')}>
        {holds}{#if seq}<span class="sub">{seq.name}</span>{:else if gm != null}<span class="sub">{show?.groups.find((g) => g.id === gm)?.name ?? ''} · group master</span>{/if}<span class="ch">›</span>
      </button>
      {#if !onClose}{@render actions()}{/if}
    </div>
    {#if pane === 'object'}
      <div class="right">{@render picker()}</div>
    {:else if wide}
      <div class="cols wide">
        <div class="left">
          <div class="ch1">This executor<span>{e.page}.{e.slot} only</span></div>
          {@render handle()}
        </div>
        <div class="right">
          <div class="ch1">{seq ? `Sequence ${seq.id} ${seq.name}` : sm != null ? `Speed master 3.${sm}` : gm != null ? 'Group master' : e.assignment === 'grand_master' ? 'Grand master' : e.assignment === 'rate_master' ? 'Rate master' : 'Object'}<span>{seq ? 'shared by every executor holding it' : ''}</span></div>
          {#if pane !== 'settings'}{@render picker()}{:else}{@render settings()}{/if}
        </div>
      </div>
    {:else}
      <div class="tabs" role="tablist">
        {#each tabs as t}<button type="button" role="tab" class="tab" class:on={tab === t.id} aria-selected={tab === t.id} onclick={() => { tab = t.id; back(); }}>{t.label}</button>{/each}
      </div>
      <div class="right one">
        {#if pane !== 'settings'}{@render picker()}{:else if tab === 'exec'}{@render handle()}{:else}{@render settings()}{/if}
      </div>
    {/if}
    {#if err}<p class="err">{err}</p>{/if}
  {/if}
</div>

{#snippet actions()}
  {#if e}
    <button type="button" class="tile c fx" class:sel={!!e.fixed} title="MA3 Fix: stays at its slot on every page" onclick={() => send({ cmd: 'edit', op: 'fix_executor', page: e.page, slot: e.slot, on: !e.fixed })}>Fix</button>
    <button type="button" class="tile c fx red" onclick={clearSlot}>Clear</button>
  {/if}
{/snippet}

<style>
  .ec { height: 100%; flex: 1; min-height: 0; display: flex; flex-direction: column; font-size: 12px; }
  .top { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; }
  .title { font-weight: 700; font-size: 13px; color: #fff; white-space: nowrap; }
  .name { color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sp { flex: 1; }
  .fx { height: 32px; min-width: 44px; padding: 0 12px; }
  .fx.red { color: #f0a49a; border-color: #5a2a2a; }
  .obj { display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-bottom: 1px solid #2a2a2a; }
  .obj .k { width: 52px; color: #9a9a9a; }
  .obj .val { flex: 1; }
  .tabs { display: flex; gap: 2px; padding: 6px 8px 0; border-bottom: 1px solid #333; }
  .tab { flex: 1; min-width: 0; height: 36px; background: #1b1b1b; border: 1px solid #2e2e2e; border-bottom: none; color: #a8a8a8; font-weight: 600; font-size: 12px; padding: 0 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tab.on { background: #262626; color: #fff; border-color: #444; box-shadow: inset 0 2px 0 var(--sel); }
  .win .obj { padding: 4px 6px; gap: 4px; }
  .win .tabs { padding: 4px 6px 0; }
  .win .one { padding: 6px; }
  .win .fx { height: 40px; }
  .one { padding: 8px; }
  .narrow .seg .tile { font-size: 11px; padding: 0 1px; }
  .one .sh:not(.hk) { display: none; }
  .one .exec { flex-direction: row; }
  .one .part { flex: 1; min-width: 0; }
  .one .fader { height: 44px; }
  .one .track, .one .dial { display: none; }
  .cols { flex: 1; display: flex; min-height: 0; }
  .left, .right { padding: 10px 12px; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .wide .left { width: 200px; flex: none; border-right: 1px solid #2a2a2a; }
  .right { flex: 1; min-height: 0; overflow: auto; }
  .left { overflow: auto; }
  .ec > .right { flex: 1; }
  .ch1 { font-weight: 700; color: #e6e6e6; font-size: 13px; display: flex; flex-direction: column; gap: 2px; }
  .ch1 span { font-weight: 400; font-size: 11px; color: #8a8a8a; }
  .sec { display: flex; flex-direction: column; gap: 4px; }
  .sh { font-size: 10px; letter-spacing: .08em; text-transform: uppercase; color: #8f8f8f; font-weight: 700; display: flex; align-items: center; gap: 8px; padding-bottom: 3px; border-bottom: 1px solid #2a2a2a; }
  .r { display: flex; align-items: center; gap: 10px; min-height: 44px; }
  .k { width: 150px; flex: none; color: #d0d0d0; display: flex; flex-direction: column; gap: 2px; }
  .k .h { font-size: 10px; color: #808080; }
  .seg { flex: 1; display: flex; gap: 2px; }
  .seg .tile { flex: 1; height: 40px; font-size: 12px; }
  .seg.two { max-width: 220px; }
  .val { height: 40px; flex: 1; flex-direction: row !important; align-items: center !important; justify-content: flex-start; gap: 8px; font-size: 13px; padding: 0 10px !important; color: #f0f0f0; min-width: 0; white-space: nowrap; }
  .val .sub { color: #8f8f8f; font-size: 11px; overflow: hidden; text-overflow: ellipsis; }
  .val .ch { margin-left: auto; color: #8a8a8a; font-size: 16px; }
  .ro { color: #f0f0f0; font-size: 13px; }
  .exec { display: flex; flex-direction: column; gap: 2px; }
  .part { height: 44px; justify-content: center; }
  .part .v { font-size: 13px; color: #f0f0f0; }
  .part.sel .v { color: var(--sel); }
  .fader { height: 96px; position: relative; justify-content: flex-start; }
  .fader.knob { height: 72px; }
  .dpart { background: #101010; height: 52px; }
  .dial { position: absolute; right: 10px; top: 50%; width: 30px; height: 30px; margin-top: -15px; border-radius: 50%; border: 4px solid #3a3a3a; border-bottom-color: transparent; transform: rotate(0deg); }
  .fader:disabled .v { color: #777; }
  .turn { display: flex; flex-direction: column; gap: 2px; padding: 4px 0 0; }
  .tt { font-size: 10px; color: #8f8f8f; letter-spacing: .04em; }
  .lr { display: flex; gap: 2px; }
  .ts { flex: 1; min-width: 0; height: 40px; }
  .ts.off .v { color: #9a9a9a; }
  .track { position: absolute; right: 14px; top: 10px; bottom: 10px; width: 4px; background: #333; border-radius: 2px; }
  .track::after { content: ''; position: absolute; left: -7px; right: -7px; bottom: 30%; height: 10px; background: #5a5a5a; border-radius: 1px; }
  .note { font-size: 11px; padding: 4px 0; }
  .ph2 { display: flex; align-items: center; gap: 8px; }
  .pt { flex: 1; font-weight: 700; color: var(--sel); font-size: 13px; }
  .bk { height: 32px; padding: 0 14px; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 2px; }
  .list.grid { grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); }
  .list .tile { height: 44px; }
  .list .n { font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 10px; }
  .list .idle .l { color: #8a8a8a; }
  .bpm { flex: 1; min-width: 0; height: 40px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--bright); text-align: center; border-radius: 2px; }
  p { margin: 12px; line-height: 1.5; }
  /* Small: labels above their values. */
  .narrow .r { flex-direction: column; align-items: stretch; gap: 4px; }
  .narrow .k { width: auto; }
</style>
