<script lang="ts">
  import Select from '../components/Select.svelte';
  // Input mapping (v4 board "Input mapping"): devices, bindings, learn.
  // Hardware binds to console controls (executor fader or key on the
  // current page, encoder, command key, master), never to show objects.
  import { onDestroy } from 'svelte';
  import Window from '../components/Window.svelte';
  import { engine } from '../lib/engine.svelte';
  import { webControllers } from '../lib/webControllers.svelte';
  import { controller } from '../lib/controller.svelte';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  import { execKeys, execName, keyLabel, visibleExecutor } from '../lib/executors';
  import { behaviourLabel, controlLabel, feedbackLabel, moveLabel, MODES, sameControl, targetClass, targetLabel } from '../lib/input';
  import { gridWidth, ringFirst, padSlot, padText, RING_COLORS, rings as ringList } from '../lib/ring.svelte';
  import type { Binding, InputConfig, InputControl, InputMode, InputTarget } from '../lib/types';

  const show = $derived(engine.show);
  const inp = $derived(engine.snap?.input);
  const page = $derived(engine.snap?.state.page ?? 1);
  const config = $derived<InputConfig>(show?.input ?? { bindings: [] });
  const bindings = $derived(config.bindings ?? []);
  const fbOn = (i: number) => inp?.feedback[i] ?? false;

  // ---- devices -----------------------------------------------------------
  const devices = $derived.by(() => {
    const list = [...(inp?.devices ?? [])];
    // Gamepads this browser sees but that have not sent anything yet.
    for (const g of controller.gamepads) {
      if (!list.some((d) => d.name === g)) list.push({ name: g, kind: 'gamepad', online: true, output: false, profile: null, bindings: 0, last_seen: null });
    }
    return list;
  });
  let device = $state<string | null>(null);
  const shown = $derived(bindings.map((b, i) => ({ b, i })).filter(({ b }) => device === null || b.device === device));
  function kindText(d: (typeof devices)[number]): string {
    const k = d.kind === 'midi' ? 'MIDI' : d.kind === 'hid' ? 'USB HID' : d.kind === 'dmx' ? 'DMX in' : 'Gamepad';
    return `${k} · ${d.profile ? 'profile' : d.bindings ? 'learned, no profile' : 'no bindings yet'}`;
  }
  function fbText(d: (typeof devices)[number]): string {
    if (d.profile) return d.output ? d.profile.adds : `${d.profile.adds} (no MIDI out found)`;
    if (d.kind === 'gamepad') return 'Sticks as encoders, no feedback';
    if (d.kind === 'dmx') return 'No feedback, faders pick up';
    return 'No feedback, faders pick up';
  }

  async function setConfig(patch: Partial<InputConfig>) {
    try { await engine.send({ cmd: 'set_input', input: { ...config, bindings, ...patch } }); }
    catch (e) { err = (e as Error).message; }
  }
  // Back to the profile's default layout (replaces this device's bindings).
  // Two taps: the first only arms it, so learned changes aren't lost by accident.
  let resetArmed = $state<string | null>(null);
  const selDevice = $derived(devices.find((d) => d.name === device));
  async function resetDevice(name: string) {
    if (resetArmed !== name) { resetArmed = name; setTimeout(() => { if (resetArmed === name) resetArmed = null; }, 3000); return; }
    resetArmed = null;
    try { await engine.send({ cmd: 'input_reset_device', device: name }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }
  // Controllers this browser reads and forwards (lib/webControllers).
  const webText = $derived.by(() => {
    const w = webControllers;
    if (!controller.wantsInput) return 'Reads no controllers (keys and encoders off)';
    if (w.midi === 'insecure') return 'Needs HTTPS to read controllers';
    if (w.midi === 'unsupported' && w.hid === 'unsupported') return 'No Web MIDI here (use Chrome or Edge)';
    if (w.names.length) return `Reads ${w.names.join(', ')}`;
    return w.midi === 'denied' ? 'MIDI access refused in the browser' : 'Reads MIDI and USB controllers plugged in here';
  });
  const httpsUrl = $derived(typeof location === 'undefined' ? '' : `https://${location.hostname}:7443${location.pathname}`);
  let sacnText = $state('');
  $effect(() => { sacnText = (config.sacn_in_universes ?? []).join(' '); });
  function applySacn() {
    const u = sacnText.split(/[\s,]+/).map(Number).filter((n) => Number.isInteger(n) && n >= 1 && n <= 63999);
    // Typing universes turns sACN input on; clearing them turns it off.
    setConfig({ sacn_in_universes: u, sacn_in: u.length > 0 });
  }

  // ---- learn -------------------------------------------------------------
  type Kind = 'executor' | 'button' | 'ring' | 'encoder' | 'key' | 'master';
  let kind = $state<Kind>('executor');
  let target = $state<InputTarget | null>(null);
  /** Binding being changed (index), or null for a new one. */
  let editing = $state<number | null>(null);
  let mode = $state<InputMode>('auto');
  let modeTouched = false;
  let feedback = $state<boolean | undefined>(undefined);
  /** A touch-sensitive fader's touch message (executor On release). */
  let touch = $state<InputControl | undefined>(undefined);
  let touchLearn = $state(false);
  let fixedPage = $state(false);
  let err = $state('');
  const learned = $derived(inp?.learned ?? null);
  // Hardware for the binding: what learn saw, else the edited binding's.
  const hw = $derived.by<{ device: string; control: InputControl; name?: string | null } | null>(() => {
    if (learned) return { device: learned.device, control: learned.control, name: learned.name };
    if (editing !== null && bindings[editing]) return bindings[editing];
    return null;
  });
  // A control learn detected as an encoder or stick gets that mode.
  $effect(() => {
    if (!learned || modeTouched) return;
    mode = learned.mode;
    if (target && !MODES.find((m) => m.id === learned.mode)?.for.includes(targetClass(target))) mode = 'auto';
  });

  const learn = (on: boolean) => engine.fire({ cmd: 'input_learn', on });
  // Learn touch: the next note from the fader's device is its touch message.
  $effect(() => {
    if (!touchLearn || !learned || editing === null) return;
    const b = bindings[editing];
    if (!b || learned.device !== b.device || learned.control.type !== 'note') return;
    touch = learned.control;
    touchLearn = false;
    learn(false);
  });
  function learnTouch() {
    if (touchLearn) { touchLearn = false; learn(false); return; }
    touchLearn = true;
    learn(true);
  }
  // Leaving the view ends learn, so a control moved later still works.
  onDestroy(() => { if (engine.snap?.input?.learning) learn(false); });

  function pick(t: InputTarget) {
    if (fixedPage && (t.kind === 'executor_fader' || t.kind === 'executor_key')) t = { ...t, page };
    target = t;
    if (!MODES.find((m) => m.id === mode)?.for.includes(targetClass(t))) mode = 'auto';
    err = '';
    if (editing === null && !inp?.learning) learn(true);
  }
  let slot = $state(1);
  let part = $state<'fader' | number>('fader');
  function pickExec(s: number, p: 'fader' | number) {
    slot = s; part = p;
    pick(p === 'fader' ? { kind: 'executor_fader', slot: s } : { kind: 'executor_key', slot: s, key: p });
  }
  function toggleFixed() {
    fixedPage = !fixedPage;
    if (target && (target.kind === 'executor_fader' || target.kind === 'executor_key')) {
      const { page: _p, ...rest } = target;
      target = fixedPage ? { ...rest, page } : rest;
    }
  }
  function edit(i: number) {
    const b = bindings[i];
    editing = i;
    target = b.target;
    mode = b.mode ?? 'auto';
    modeTouched = true;
    feedback = b.feedback;
    touch = b.touch ?? undefined; touchLearn = false;
    fixedPage = b.target.kind.startsWith('executor') && 'page' in b.target && b.target.page != null;
    kind = b.target.kind === 'executor_key' && b.target.slot >= BUTTON_SLOT && b.target.slot < BUTTON_SLOT + 99 ? 'button' : b.target.kind.startsWith('executor') ? 'executor' : b.target.kind === 'encoder' ? 'encoder' : b.target.kind === 'key' ? 'key'
      : b.target.kind === 'ring_pad' || b.target.kind === 'ring_move' || b.target.kind === 'pads_mode' ? 'ring' : 'master';
    if (b.target.kind === 'executor_fader') { slot = b.target.slot; part = 'fader'; }
    if (b.target.kind === 'executor_key') { slot = b.target.slot; part = b.target.key; }
    err = '';
    if (inp?.learning) learn(false);
  }
  function reset() {
    editing = null; target = null; mode = 'auto'; modeTouched = false; feedback = undefined; touch = undefined; touchLearn = false; err = ''; run = 0;
    if (inp?.learning) learn(false);
  }
  async function bind() {
    if (!target || !hw) return;
    const old = editing !== null ? bindings[editing] : null;
    const binding: Binding = {
      device: hw.device, control: hw.control, target, ...(mode !== 'auto' ? { mode } : {}),
      ...(feedback !== undefined ? { feedback } : {}), ...(hw.name ? { name: hw.name } : {}),
      ...(touch && target.kind === 'executor_fader' ? { touch } : {}),
    };
    try {
      // Learned a new control for an existing binding: it moves there.
      if (old && (old.device !== hw.device || !sameControl(old.control, hw.control))) {
        await engine.send({ cmd: 'input_unbind', device: old.device, control: old.control, ring: old.target.kind === 'ring_pad' });
      }
      await engine.send({ cmd: 'input_bind', binding });
      // A run of pads: the next controls (note / CC / button numbers) go to the next button executors.
      if (run > 0 && ((target.kind === 'executor_key' && target.slot >= BUTTON_SLOT && target.slot < BUTTON_SLOT + 99) || target.kind === 'ring_pad')) {
        const t = target;
        for (let i = 1; i <= run; i++) {
          const control = shiftControl(hw.control, i);
          if (!control) break;
          const next: InputTarget = t.kind === 'ring_pad' ? { kind: 'ring_pad', index: t.index + i } : t.kind === 'executor_key' ? { ...t, slot: t.slot + i } : t;
          await engine.send({ cmd: 'input_bind', binding: { ...binding, control, target: next, name: undefined } });
        }
      }
      reset();
    } catch (e) { err = (e as Error).message; }
  }
  async function unbind() {
    if (editing === null) return;
    const b = bindings[editing];
    try { await engine.send({ cmd: 'input_unbind', device: b.device, control: b.control, ring: b.target.kind === 'ring_pad' }); reset(); }
    catch (e) { err = (e as Error).message; }
  }
  /** Bind a run: 0 = just this control, else this many more after it. */
  let run = $state(0);
  function shiftControl(c: InputControl, i: number): InputControl | null {
    if (c.type === 'note' || c.type === 'cc') return c.number + i <= 127 ? { ...c, number: c.number + i } : null;
    if (c.type === 'button') return { ...c, index: c.index + i };
    if (c.type === 'dmx') return c.channel + i <= 512 ? { ...c, channel: c.channel + i } : null;
    return null;
  }
  // Button executors: the keys of the ring surface (Buttons, Menu > Surfaces).
  const BUTTON_SLOT = $derived(ringFirst(show?.input));
  let bank = $state(0);
  const BUTTONS = $derived(Array.from({ length: 32 }, (_, i) => BUTTON_SLOT + bank * 32 + i));
  function relearn() { if (!inp?.learning) learn(true); }

  // ---- rings -------------------------------------------------------------
  const allRings = $derived(ringList(show));
  const grid = $derived(gridWidth(show?.input));
  // The ring Learn shows pads for: the learned device's, else the selected one's, else a 4 x 4.
  const learnRing = $derived(allRings.find((r) => r.device === (hw?.device ?? device)) ?? { device: '', origin: 101, cols: 4, rows: 4, tag: '', color: RING_COLORS[0] });
  const devRing = $derived(selDevice ? allRings.find((r) => r.device === selDevice.name) : undefined);
  const SIZES: [number, number][] = [[4, 4], [8, 8], [8, 2], [4, 2], [2, 2], [8, 1], [4, 1]];
  async function putRing(patch: Partial<{ origin: number; cols: number; rows: number; color: string }>) {
    if (!devRing) return;
    // A colour picked by order (none set) stays unset until one is chosen.
    const own = show?.input?.rings?.find((x) => x.device === devRing.device)?.color;
    const ring = { device: devRing.device, area: devRing.area, origin: devRing.origin, cols: devRing.cols, rows: devRing.rows, ...(devRing.faders ? { faders: devRing.faders } : {}), ...(own ? { color: own } : {}), ...patch };
    try { await engine.send({ cmd: 'input_ring', ring }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }
  async function setGrid(width: number) {
    try { await engine.send({ cmd: 'button_grid', width }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }
  // Ring bindings: any pad and move target compares whole (no page).
  const isRingPad = (i: number) => target?.kind === 'ring_pad' && target.index === i;
  const MOVES: { c: number; r: number; a: string; l: string }[] = $derived([
    { c: -1, r: 0, a: '◀', l: 'one column' }, { c: 0, r: -1, a: '▲', l: 'one row' }, { c: 0, r: 1, a: '▼', l: 'one row' }, { c: 1, r: 0, a: '▶', l: 'one column' },
    { c: 0, r: -learnRing.rows, a: `▲ ${learnRing.rows}`, l: 'whole ring' }, { c: 0, r: learnRing.rows, a: `▼ ${learnRing.rows}`, l: 'whole ring' },
  ]);

  const exec = (s: number) => (show ? visibleExecutor(show, page, s) : null);
  const SLOTS = Array.from({ length: 15 }, (_, i) => i + 1);
  const KEYS = [...COMMAND_KEYS, ...CONTROLLER_KEYS].map((k) => k.l);
  const MASTERS: { t: InputTarget; l: string }[] = [
    { t: { kind: 'grand_master' }, l: 'Grand master' }, { t: { kind: 'blackout' }, l: 'Blackout' },
    { t: { kind: 'page_prev' }, l: 'Page −' }, { t: { kind: 'page_next' }, l: 'Page +' },
    // Direct page keys (MA3 Page n); the LED lights on the current page.
    ...Array.from({ length: 8 }, (_, i) => ({ t: { kind: 'page', page: i + 1 } as InputTarget, l: `Page ${i + 1}` })),
  ];
  // Executor targets compare without their fixed page; a Page n target keeps it.
  const strip = (t: InputTarget) => (t.kind === 'page' ? t : { ...t, page: undefined });
  const isT = (t: InputTarget) => !!target && JSON.stringify(strip(target)) === JSON.stringify(strip(t));
  const cls = $derived(target ? targetClass(target) : null);
  const hwDevice = $derived(hw ? devices.find((d) => d.name === hw.device) : undefined);
  const fbAuto = $derived(!!hwDevice?.profile);
  const fbEffective = $derived(feedback ?? (editing !== null && hw && bindings[editing]?.device === hw.device ? fbOn(editing) : fbAuto));
</script>

<div class="map">
  <Window title="Input devices" info="any MIDI, DMX or gamepad" style="width:300px;flex:none">
    <div class="col">
      <button type="button" class="tile dev all" class:sel={device === null} onclick={() => (device = null)}>
        <span class="row"><span class="nm">All devices</span><span class="m dim">{bindings.length} bound</span></span>
      </button>
      {#each devices as d (d.name)}
        <button type="button" class="tile dev" class:sel={device === d.name} onclick={() => (device = device === d.name ? null : d.name)}>
          <span class="row"><span class="nm">{d.name}</span><span class="m {d.online ? 'pb' : 'dim'}">{d.online ? 'online' : 'offline'}</span></span>
          <span class="l dim2">{kindText(d)}</span>
          <span class="l dim2">{fbText(d)}</span>
        </button>
      {:else}
        <div class="hint dim">No controllers found. Plug in a MIDI device (found within 2 s), press a button on a gamepad, or turn on DMX input below.</div>
      {/each}
      {#if selDevice?.profile}
        <button type="button" class="tile c sm" class:warn={resetArmed === selDevice.name} onclick={() => resetDevice(selDevice.name)}>
          {resetArmed === selDevice.name ? `Tap again: replace ${selDevice.bindings} binding${selDevice.bindings === 1 ? '' : 's'}` : `Reset to ${selDevice.profile.name} defaults`}
        </button>
      {/if}
      {#if devRing}
        <div class="sl ringh"><span>Ring</span> <span class="dim">the button executors its pads play</span></div>
        <div class="opts ringo">
          <span class="dim">Now on</span>
          <span class="m">{devRing.area === 'faders' ? `Faders ${devRing.origin}–${devRing.origin + devRing.cols - 1}` : `${devRing.origin}–${padSlot(devRing, devRing.cols * devRing.rows - 1, grid)}`} <span class="dim">· follows the page</span></span>
          <span class="dim">Size</span>
          <Select label="Ring size" value="{devRing.cols}x{devRing.rows}" onchange={(v) => { const [c, r] = v.split('x').map(Number); putRing({ cols: c, rows: r }); }}
            options={[...SIZES, ...(SIZES.some(([c, r]) => c === devRing.cols && r === devRing.rows) ? [] : [[devRing.cols, devRing.rows]])].map(([c, r]) => ({ value: `${c}x${r}`, label: `${c} × ${r} pads` }))} />
          <span class="dim">Colour</span>
          <span class="sw">{#each RING_COLORS as c}<button type="button" class="swc" class:on={devRing.color === c} style="background:{c}" aria-label="Ring colour {c}" onclick={() => putRing({ color: c })}></button>{/each}</span>
          <span class="dim">Grid width</span>
          <Select label="Grid width" value={grid} onchange={(v) => setGrid(v)} title="Button executors per row, for every ring and Button executors window"
            options={[4, 5, 6, 8, 10, 12, 16].map((n) => ({ value: n, label: `${n} buttons per row` }))} />
        </div>
        <div class="hint dim">Drag the ring by its tag, onto button executors or the faders in Playbacks. {#if bindings.some((b) => b.device === devRing.device && b.target.kind === 'pads_mode')}Its pads mode key switches the pads between the ring and their other bindings.{:else}No pads mode key: the ring pads always play the ring.{/if}</div>
      {/if}
      <div class="opts">
        <span class="dim">Art-Net in</span>
        <button type="button" class="tile c sm" class:sel={config.artnet_in} onclick={() => setConfig({ artnet_in: !config.artnet_in })}>{config.artnet_in ? 'On · UDP 6454' : 'Off'}</button>
        <span class="dim">sACN in</span>
        <button type="button" class="tile c sm" class:sel={config.sacn_in} onclick={() => setConfig({ sacn_in: !config.sacn_in })}>{config.sacn_in ? (config.sacn_in_universes?.length ? 'On' : 'On · add universes') : 'Off'}</button>
        <span class="dim">sACN universes</span>
        <input class="m" bind:value={sacnText} onchange={applySacn} placeholder="e.g. 10 11" inputmode="numeric" data-calc="off" />
        <span class="dim">This screen</span>
        <button type="button" class="tile c sm" class:sel={controller.takesInput} onclick={() => (controller.takesInput = !controller.takesInput)} title={controller.otherTakes ? 'Tap: this screen takes them from the other screen' : ''}>{controller.takesInput ? 'Takes keys and encoders' : controller.otherTakes ? 'Another screen takes keys and encoders' : 'Ignores keys and encoders'}</button>
        <span class="dim">This browser</span>
        <span class="webc">
          <span class={webControllers.names.length ? 'pb' : 'dim'}>{webText}</span>
          {#if controller.wantsInput && webControllers.hid === 'on'}
            <button type="button" class="tile c sm" onclick={() => webControllers.addHid()} title="Chrome asks once which USB controller this screen may use">+ USB controller (F1)</button>
          {/if}
        </span>
      </div>
      {#if controller.wantsInput && webControllers.midi === 'insecure'}
        <div class="hint dim">Browsers read controllers only over HTTPS: open <a href={httpsUrl}>{httpsUrl}</a> on this screen.</div>
      {/if}
      {#if webControllers.error}<div class="hint err">{webControllers.error}</div>{/if}
      {#if inp?.error}<div class="hint err">{inp.error}</div>{/if}
      <div class="hint dim">A device needs no profile. Plug it in, learn its controls. A profile only adds names and feedback such as motor faders and LEDs. DMX in reads the channels another desk sends (dummy channels on a dot2), with no feedback.</div>
    </div>
  </Window>

  <Window title="Bindings" info="{device ?? 'all devices'} · {shown.length} control{shown.length === 1 ? '' : 's'} bound" style="flex:1">
    {#snippet right()}<span class="dim">targets are console controls, never show objects</span>{/snippet}
    <table>
      <thead><tr>{#if device === null}<th>Device</th>{/if}<th>Hardware control</th><th>Message</th><th>Console target</th><th>Behaviour</th><th>Feedback</th></tr></thead>
      <tbody>
        {#each shown as { b, i } (i)}
          <tr class:hl={editing === i} onclick={() => edit(i)}>
            {#if device === null}<td class="dim">{b.device}</td>{/if}
            <td>{b.name ?? controlLabel(b.control)}</td>
            <td class="m">{controlLabel(b.control)}</td>
            <td>{targetLabel(b.target, show, page)}</td>
            <td>{behaviourLabel(b, fbOn(i))}</td>
            <td>{feedbackLabel(b, fbOn(i))}</td>
          </tr>
        {:else}
          <tr class="ln"><td colspan="6" class="dim">Nothing bound yet. Pick a console target on the right, then move a control on the hardware.</td></tr>
        {/each}
      </tbody>
    </table>
  </Window>

  <Window title="Learn" info="touch a target, then move the hardware" style="width:380px;flex:none">
    <div class="learn">
      <div class="step">
        <div class="sl">1 · Console target</div>
        <div class="g6">
          {#each [['executor', 'Fader exec'], ['button', 'Button exec'], ['ring', 'Ring'], ['encoder', 'Encoder'], ['key', 'Key'], ['master', 'Master']] as [k, l]}
            <button type="button" class="tile c t" class:sel={kind === k} onclick={() => (kind = k as Kind)}>{l}</button>
          {/each}
        </div>
        {#if kind === 'executor'}
          <div class="g5">
            {#each SLOTS as s}
              {@const e = exec(s)}
              <button type="button" class="tile t" class:sel={target?.kind.startsWith('executor') && slot === s} class:emp={!e} onclick={() => pickExec(s, part)}>
                <span class="n">{s}</span><span class="l">{e && show ? execName(show, e) : ''}</span>
              </button>
            {/each}
          </div>
          <div class="g4">
            <button type="button" class="tile c t" class:sel={target?.kind === 'executor_fader'} onclick={() => pickExec(slot, 'fader')}>Fader</button>
            {#each [0, 1, 2] as k}
              {@const f = execKeys(exec(slot))[k]}
              <button type="button" class="tile c t" class:sel={target?.kind === 'executor_key' && part === k} onclick={() => pickExec(slot, k)}>Key {k + 1}{#if f}<span class="n">{keyLabel(f)}</span>{/if}</button>
            {/each}
          </div>
        {:else if kind === 'button'}
          <div class="g8">
            {#each BUTTONS as s}
              {@const e = exec(s)}
              <button type="button" class="tile t bt" class:sel={target?.kind === 'executor_key' && target.slot === s} class:emp={!e} onclick={() => { slot = s; pick({ kind: 'executor_key', slot: s, key: 0 }); }}
                title={e && show ? execName(show, e) : ''}>
                <span class="n">{s}</span><span class="l">{e && show ? execName(show, e) : ''}</span>
              </button>
            {/each}
          </div>
          <div class="g4">
            {#each [0, 1, 2] as b}<button type="button" class="tile c t" class:sel={bank === b} onclick={() => (bank = b)}>{BUTTON_SLOT + b * 32}–{BUTTON_SLOT + b * 32 + 31}</button>{/each}
          </div>
        {:else if kind === 'ring'}
          <!-- The pads of the device's ring, with the button each plays now. -->
          <div class="gr" style="grid-template-columns:repeat({Math.min(learnRing.cols, 8)},minmax(0,1fr))">
            {#each Array.from({ length: Math.min(64, learnRing.cols * learnRing.rows) }, (_, i) => i) as i}
              <button type="button" class="tile t bt" class:sel={isRingPad(i)} onclick={() => pick({ kind: 'ring_pad', index: i })}>
                <span class="n">Pad {i + 1}</span><span class="l dim">now {padText(learnRing, i, grid)}</span>
              </button>
            {/each}
          </div>
          <div class="g6">
            {#each MOVES as m}
              <button type="button" class="tile c t" class:sel={target?.kind === 'ring_move' && (target.cols ?? 0) === m.c && (target.rows ?? 0) === m.r}
                onclick={() => pick({ kind: 'ring_move', cols: m.c, rows: m.r })} title="Move the ring {moveLabel(m.c, m.r)}">{m.a}<span class="rn">{m.l}</span></button>
            {/each}
          </div>
          <div class="g4">
            {#each Array.from({ length: Math.min(8, learnRing.cols) }, (_, i) => i) as i}
              <button type="button" class="tile c t" class:sel={target?.kind === 'ring_fader' && target.index === i} onclick={() => pick({ kind: 'ring_fader', index: i })}
                title="The fader executor under the ring's column {i + 1} (where the ring was last on the faders while it is on the buttons)">Fader {i + 1}<span class="rn">ring column {i + 1}</span></button>
            {/each}
          </div>
          <button type="button" class="tile c t foc" class:sel={target?.kind === 'pads_mode'} onclick={() => pick({ kind: 'pads_mode' })}>Pads mode<span class="n">tap: pads play the ring until tapped again · hold: while held</span></button>
        {:else if kind === 'encoder'}
          <div class="g6">
            {#each [1, 2, 3, 4, 5] as n}
              <button type="button" class="tile c t" class:sel={isT({ kind: 'encoder', index: n })} onclick={() => pick({ kind: 'encoder', index: n })}>{n}</button>
            {/each}
          </div>
          <!-- The value tapped last (an encoder tile, a cue time, a fader value …): one browse knob reaches every value. -->
          <button type="button" class="tile c t foc" class:sel={isT({ kind: 'encoder', index: 0 })} onclick={() => pick({ kind: 'encoder', index: 0 })}>Select encoder<span class="n">turns the value tapped last</span></button>
          <!-- Moves the cursor of the list or pool used last (push: map a key to "Cursor tap"). -->
          <button type="button" class="tile c t foc" class:sel={isT({ kind: 'encoder', index: 9 })} onclick={() => pick({ kind: 'encoder', index: 9 })}>List cursor<span class="n">the list or pool used last · push = Cursor tap key</span></button>
        {:else if kind === 'key'}
          <div class="g5 keys">
            {#each KEYS as k}
              <button type="button" class="tile c t" class:sel={isT({ kind: 'key', key: k })} onclick={() => pick({ kind: 'key', key: k })}>{k}</button>
            {/each}
          </div>
        {:else}
          <div class="g4">
            {#each MASTERS as m}
              <button type="button" class="tile c t" class:sel={isT(m.t)} onclick={() => pick(m.t)}>{m.l}</button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="step">
        <div class="sl">2 · Hardware control</div>
        {#if hw}
          <button type="button" class="hwbox" onclick={relearn}>
            <div class="m yl big">{hw.name ?? controlLabel(hw.control)}</div>
            <div class="small">
              {hw.device}{#if hw.name} · {controlLabel(hw.control)}{/if}
              {#if learned}<br />Detected: {learned.detected}{learned.detected === 'fader' || learned.detected === 'encoder' ? `, seen ${learned.min} to ${learned.max}` : ''}{:else if inp?.learning}<br />Move another control to change it{:else}<br /><span class="dim">Tap to learn another control</span>{/if}
            </div>
          </button>
        {:else if inp?.learning}
          <div class="hwbox wait"><div class="yl">Move a control on any device…</div><div class="small dim">Faders: move them through their range. Buttons: press once.</div></div>
        {:else}
          <div class="hwbox off dim">Pick a console target first.</div>
        {/if}
      </div>

      <div class="step">
        <div class="sl">3 · Options</div>
        <div class="kv">
          {#if target && (target.kind === 'executor_fader' || target.kind === 'executor_key')}
            <span class="dim">Executor page</span>
            <button type="button" class="tile c sm" onclick={toggleFixed}>{fixedPage ? `Page ${target.page ?? page} only` : 'Follows current page'}</button>
          {/if}
          {#if editing === null && ((kind === 'button' && target?.kind === 'executor_key') || target?.kind === 'ring_pad')}
            <span class="dim">Bind a run</span>
            {@const t = target}
            <Select label="Bind a run" bind:value={run} title="the next pads (note, CC or button numbers counting up) go to the next button executors"
              options={[0, 3, 7, 15, 31, 63].map((n) => ({ value: n, label: n ? (t.kind === 'ring_pad' ? `${n + 1} pads: ring pad ${t.index + 1} to ${t.index + n + 1}` : t.kind === 'executor_key' ? `${n + 1} pads: ${t.slot} to ${t.slot + n}` : '') : 'Just this one' }))} />
          {/if}
          {#if cls}
            <span class="dim">Behaviour</span>
            {@const c = cls}
            <Select label="Behaviour" bind:value={mode} onchange={() => (modeTouched = true)}
              options={MODES.filter((m) => m.for.includes(c)).map((m) => ({ value: m.id, label: m.id === 'auto' ? (c === 'fader' ? 'Absolute' : c === 'encoder' ? 'Absolute to relative' : 'Press') : m.label }))} />
          {/if}
          {#if cls === 'fader'}
            <span class="dim">Without motor</span><span>{fbEffective ? 'Motor follows the console' : 'Pick up at the console level'}</span>
          {/if}
          {#if cls === 'fader' && editing !== null}
            <span class="dim">Touch</span>
            <span class="seg2">
              <button type="button" class="tile c sm" class:sel={touchLearn} onclick={learnTouch}>{touchLearn ? 'Touch the fader…' : touch ? controlLabel(touch) : 'Learn touch'}</button>
              {#if touch && !touchLearn}<button type="button" class="tile c sm" onclick={() => (touch = undefined)}>Clear</button>{/if}
            </span>
          {/if}
          <span class="dim">Feedback</span>
          <button type="button" class="tile c sm" onclick={() => (feedback = feedback === undefined ? !fbAuto : feedback === !fbAuto ? fbAuto : undefined)}>
            {feedback === undefined ? (fbAuto ? 'From profile' : 'None on this device') : feedback ? 'On' : 'Off'}
          </button>
        </div>
      </div>

      {#if err}<div class="err small">{err}</div>{/if}
      <div class="g2 foot">
        {#if editing !== null}
          <button type="button" class="tile c t" onclick={unbind}>Unbind</button>
        {:else}
          <button type="button" class="tile c t" onclick={reset}>Cancel</button>
        {/if}
        <button type="button" class="tile c t" class:sel={!!(target && hw)} disabled={!target || !hw} onclick={bind}>{editing !== null ? 'Apply' : 'Bind'}</button>
      </div>
      {#if editing !== null}<button type="button" class="tile c t" onclick={reset}>New binding</button>{/if}
      <div class="small dim">What an executor does is part of the show (Assign Sequence 7 At Executor 5). Swap the controller and the show still works.</div>
    </div>
  </Window>
</div>

<style>
  .map { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .col { display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .dev { height: 78px; padding: 8px 10px; }
  .dev.all { height: 40px; justify-content: center; }
  .dev .row { display: flex; justify-content: space-between; gap: 8px; }
  .dev .nm { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dim2 { color: #a8a8a8; }
  .hint { padding: 8px; font-size: 11px; line-height: 1.5; }
  .opts { display: grid; grid-template-columns: auto 1fr; gap: 4px 10px; align-items: center; padding: 8px; font-size: 12px; }
  .webc { display: flex; flex-direction: column; gap: 4px; align-items: flex-start; padding-top: 2px; }
  .sm { height: 30px; font-size: 11px; }
  input { height: 30px; background: #101010; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font: inherit; min-width: 0; }
  tbody tr { cursor: pointer; }
  .learn { display: flex; flex-direction: column; gap: 12px; padding: 10px; min-height: 100%; }
  .step { display: flex; flex-direction: column; gap: 4px; }
  .sl { font-size: 11px; color: #a8a8a8; margin-bottom: 2px; }
  .g2, .g4, .g5, .g6, .g8 { display: grid; gap: 2px; }
  .g8 { grid-template-columns: repeat(8, minmax(0, 1fr)); }
  .bt { padding: 2px 3px; }
  .bt .l { font-size: 9px; }
  .g2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .g4 { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .g5 { grid-template-columns: repeat(5, minmax(0, 1fr)); }
  .g6 { grid-template-columns: repeat(6, minmax(0, 1fr)); }
  .t { height: 44px; font-size: 11px; }
  .keys .t { height: 36px; }
  .hwbox { border: 1px solid var(--sel-line); background: var(--sel-bg); padding: 10px 12px; border-radius: 2px; text-align: left; color: inherit; }
  .hwbox.off { border-color: var(--tile-line); background: var(--tile); }
  .hwbox.wait { animation: pulse 1.4s ease-in-out infinite; }
  @keyframes pulse { 50% { border-color: #6b5a24; } }
  .big { font-size: 18px; }
  .small { font-size: 11px; line-height: 1.5; margin-top: 2px; }
  .kv { display: grid; grid-template-columns: auto 1fr; gap: 6px 10px; align-items: center; font-size: 12px; }
  .foot { margin-top: auto; }
  .foot .t { height: 48px; font-size: 12px; }
  .tile.warn { border-color: var(--red, #e5484d); color: var(--red, #e5484d); }
  button:disabled { opacity: .4; cursor: default; }
  .foc { margin-top: 2px; width: 100%; }
  .gr { display: grid; gap: 2px; }
  .ringh { padding: 8px 8px 0; font-size: 11px; display: flex; gap: 6px; }
  .ringh span:first-child { color: #a8a8a8; }
  .ringo { padding-top: 4px; }
  .sw { display: flex; gap: 4px; }
  .swc { width: 28px; height: 28px; border-radius: 2px; border: 2px solid transparent; }
  .swc.on { border-color: #e6e6e6; }
  .rn { display: block; font-size: 9px; color: #8f8f8f; }
  .seg2 { display: flex; gap: 4px; }
</style>
