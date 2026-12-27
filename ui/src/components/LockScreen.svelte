<script lang="ts">
  // Lock pop-up (header padlock key, Menu > Lock, F9) and the lock itself.
  // MA3 desk lock locks everything and shows "The desk is locked"; Pult can
  // also lock only the screens (controllers keep playing) or only the
  // controllers (screens keep working). Unlock: slide (Moriz, 22 Dec: no
  // four corners), then the password if one is set. F9 / Pause lock, and
  // unlock when there is no password (with one, F9 asks for it).
  import { lock, type LockKind } from '../lib/lock.svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import LockOverlay from './LockOverlay.svelte';
  import Icon from './Icon.svelte';

  const KINDS: { id: LockKind; name: string; note: string }[] = [
    { id: 'all', name: 'Screens + controls', note: 'Everything, like MA3 desk lock.' },
    { id: 'screens', name: 'Screens', note: 'Touches and keys do nothing. Controllers still play.' },
    { id: 'controls', name: 'Controls', note: 'Controllers do nothing. Screens still work.' },
  ];

  // ---- Unlocking: slide, then the password (if set)
  let asking = $state(false);
  let pw = $state('');
  let err = $state('');
  let field = $state<HTMLInputElement | null>(null);
  $effect(() => { if (!lock.kind) { asking = false; pw = ''; err = ''; } });
  // The password field types from a PC keyboard or Pult's screen keyboard.
  $effect(() => {
    if (!asking || !field) return;
    const f = field;
    f.focus();
    keyboard.attach(f, { dock: true, onEnter: submit, onClose: cancel });
    return () => keyboard.detach(f);
  });
  async function unlocked() {
    if (lock.password) { asking = true; err = ''; return; }
    await lock.unlock();
  }
  async function submit() {
    const e = await lock.unlock(pw);
    pw = '';
    if (e) { err = e === 'wrong password' ? 'Wrong password' : e; field?.focus(); }
    else asking = false;
  }
  function cancel() { asking = false; pw = ''; err = ''; }

  // ---- Slide to unlock: drag the knob to the end of the rail.
  let track = $state<HTMLDivElement | null>(null);
  let pos = $state(0); // 0..1
  let drag = $state<{ id: number; x0: number; p0: number; w: number } | null>(null);
  const KNOB = 56;
  function down(e: PointerEvent) {
    if (!track) return;
    e.preventDefault();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x0: e.clientX, p0: pos, w: track.clientWidth - KNOB - 8 };
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    pos = Math.max(0, Math.min(1, drag.p0 + (e.clientX - drag.x0) / drag.w));
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    drag = null;
    if (pos > 0.9) { pos = 0; unlocked(); } else pos = 0;
  }

  // Keys: F9 / Pause lock everything (MA3) and unlock (password: ask). While
  // the screens are locked no other key reaches the console (capture on
  // window runs first), except typing into the password field.
  $effect(() => {
    const k = (e: KeyboardEvent) => {
      const toggle = e.key === 'F9' || e.key === 'Pause';
      if (toggle) {
        e.preventDefault(); e.stopImmediatePropagation();
        if (e.repeat) return;
        if (!lock.kind) lock.set('all');
        else if (lock.screens) unlocked();
        else if (lock.password) lock.open = true; else lock.unlock();
        return;
      }
      if (lock.screens && !(asking && e.target === field)) { e.preventDefault(); e.stopImmediatePropagation(); }
      else if (lock.screens && e.key === 'Escape') { e.stopImmediatePropagation(); cancel(); }
      else if (lock.open && e.key === 'Escape') { e.stopImmediatePropagation(); lock.open = false; }
    };
    const ku = (e: KeyboardEvent) => { if (lock.screens && !(asking && e.target === field)) { e.preventDefault(); e.stopImmediatePropagation(); } };
    addEventListener('keydown', k, true);
    addEventListener('keyup', ku, true);
    return () => { removeEventListener('keydown', k, true); removeEventListener('keyup', ku, true); };
  });

  // ---- Lock pop-up: password row (only while nothing is locked)
  let editPw = $state(false);
  let newPw = $state('');
  let newErr = $state('');
  let popPw = $state(''); // unlock in the pop-up (controls lock)
  async function savePw(p: string | null) {
    newErr = (await lock.setPassword(p)) ?? '';
    if (!newErr) { editPw = false; newPw = ''; }
  }
  async function popUnlock() {
    const e = await lock.unlock(lock.password ? popPw : undefined);
    popPw = '';
    newErr = e ? (e === 'wrong password' ? 'Wrong password' : e) : '';
  }
  $effect(() => { if (!lock.open) { editPw = false; newPw = ''; newErr = ''; popPw = ''; } });
</script>

{#if lock.screens}
  <LockOverlay title="Locked" subtitle={lock.controls ? 'Screens and controls' : 'Screens · controllers still play'}>
    {#if asking}
      <form class="pwrow" onsubmit={(e) => { e.preventDefault(); submit(); }}>
        <input bind:this={field} type="password" bind:value={pw} placeholder="Password" aria-label="Password" autocomplete="off" data-osk="off" class:bad={!!err} oninput={() => (err = '')} />
        <button type="submit" class="btn on">Unlock</button>
      </form>
      <span class="msg" class:err={!!err}>{err || 'Enter the password'}</span>
      <button type="button" class="btn ghost" onclick={cancel}>Cancel</button>
    {:else}
      <div class="rail" bind:this={track}>
        <span class="label" style="opacity:{1 - pos * 1.6}">Slide to unlock</span>
        <button type="button" class="knob" class:moving={!!drag} style="transform: translateX({pos * ((track?.clientWidth ?? 320) - KNOB - 8)}px)"
          onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} aria-label="Slide to unlock">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5l7 7-7 7" /></svg>
        </button>
      </div>
      <span class="msg">{lock.password ? 'Then enter the password. ' : ''}F9 works too.</span>
    {/if}
  </LockOverlay>
{/if}

{#if lock.open && !lock.screens}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="pveil" onclick={() => (lock.open = false)}></div>
  <div class="pop" role="dialog" aria-label="Lock">
    <div class="ph">Lock<span style="flex:1"></span><button type="button" class="btn" onclick={() => (lock.open = false)} aria-label="Close"><Icon n="close" /></button></div>
    <div class="kinds">
      {#each KINDS as k}
        <button type="button" class="kind" class:on={lock.kind === k.id} onclick={() => lock.set(k.id)}>
          <b>{k.name}</b><small>{k.note}</small>
        </button>
      {/each}
    </div>
    {#if lock.kind}
      <form class="row" onsubmit={(e) => { e.preventDefault(); popUnlock(); }}>
        <span class="k">Locked</span>
        {#if lock.password}<input type="password" bind:value={popPw} placeholder="Password" aria-label="Password" autocomplete="off" />{/if}
        <span style="flex:1"></span>
        <button type="submit" class="btn on">Unlock</button>
      </form>
    {:else}
      <div class="row">
        <span class="k">Password<small>Asked for when unlocking. Kept on this pultd, not in the show. Forgot it? Restart pultd: it starts unlocked, then remove it here.</small></span>
        {#if editPw}
          <form class="opts" onsubmit={(e) => { e.preventDefault(); if (newPw) savePw(newPw); }}>
            <input type="password" bind:value={newPw} placeholder="New password" aria-label="New password" autocomplete="new-password" />
            <button type="submit" class="btn on" disabled={!newPw}>Save</button>
            <button type="button" class="btn" onclick={() => { editPw = false; newPw = ''; }}>Cancel</button>
          </form>
        {:else}
          <div class="opts">
            <span class="state">{lock.password ? 'Set' : 'None'}</span>
            <button type="button" class="btn" onclick={() => (editPw = true)}>{lock.password ? 'Change' : 'Set password'}</button>
            {#if lock.password}<button type="button" class="btn red" onclick={() => savePw(null)}>Remove</button>{/if}
          </div>
        {/if}
      </div>
    {/if}
    {#if newErr}<div class="perr">{newErr}</div>{/if}
  </div>
{/if}

<style>
  /* Slide to unlock */
  .rail { position: relative; width: min(340px, 78vw); height: 64px; border-radius: 32px; background: #0e0e0e; border: 1px solid #3a3a3a;
    display: flex; align-items: center; }
  .label { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; padding-left: 40px; color: #9a9a9a; font-size: 15px; pointer-events: none; }
  .knob { position: absolute; left: 4px; top: 3px; width: 56px; height: 56px; border-radius: 50%; border: 1px solid var(--sel-line); background: var(--sel-bg);
    color: var(--sel); display: flex; align-items: center; justify-content: center; padding: 0; touch-action: none; transition: transform .25s ease-out; }
  .knob.moving { transition: none; }
  .knob svg { width: 24px; height: 24px; fill: none; stroke: currentColor; stroke-width: 2.2; stroke-linecap: round; stroke-linejoin: round; }
  .msg { font-size: 12px; color: var(--dim); }
  .msg.err { color: var(--warn); }
  .pwrow { display: flex; gap: 6px; width: min(340px, 78vw); }
  .pwrow input { flex: 1; height: 44px; font-size: 16px; }
  .pwrow input.bad { border-color: var(--warn); }
  .pwrow .btn { height: 44px; }
  .btn.ghost { background: none; border-color: transparent; color: var(--dim); }

  /* Lock pop-up */
  .pveil { position: fixed; inset: 0; z-index: 20; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 21; left: 50%; top: 14%; transform: translateX(-50%); width: min(640px, 94vw); max-height: 80vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; border-bottom: 1px solid var(--line); color: #d6d6d6; font-weight: 600; }
  .kinds { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 10px; }
  @media (max-width: 520px) { .kinds { grid-template-columns: 1fr; } }
  .kind { min-height: 86px; display: flex; flex-direction: column; align-items: flex-start; justify-content: flex-start; gap: 6px; padding: 10px 12px;
    text-align: left; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .kind b { font-size: 15px; font-weight: 600; }
  .kind small { font-size: 11px; color: var(--dim); line-height: 1.35; white-space: normal; }
  .kind.on { border-color: #3e7d3e; background: #1b2e1b; }
  .kind.on b { color: #8fdc8f; }
  .row { display: flex; align-items: center; gap: 10px; padding: 4px 10px 12px; flex-wrap: wrap; }
  .k { display: flex; flex-direction: column; gap: 3px; color: #d6d6d6; min-width: 120px; flex: 1 1 200px; }
  .k small { color: var(--dim); font-size: 11px; line-height: 1.35; }
  .opts { display: flex; align-items: center; gap: 6px; }
  .state { color: #d6d6d6; margin-right: 6px; }
  .row input, .opts input { height: 34px; width: 170px; }
  .perr { color: var(--warn); padding: 0 10px 10px; }
  .btn { height: 34px; padding: 0 14px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #d6d6d6; }
  .btn.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .btn.red { color: var(--warn); }
</style>
