<script lang="ts">
  // One setting as a cell (the look of SettingTiles): small name, big value.
  // on/off = the whole cell, a choice = tap opens Pult's Dropdown, a size =
  // minus and plus beside the value (tap the value for the list), an action = red.
  // `off` greys it but keeps its place: nothing on a settings page comes or goes.
  import { holdAction } from '../lib/swipey.svelte';
  import PickDropdown, { canPick, tapPick, type PickSpec } from './PickDropdown.svelte';
  import Icon from './Icon.svelte';

  type Opt = { label: string; on: boolean; run: () => void };
  let { name, value = '', on, toggle, opts, step, run, plain = false, key = false, off = false, dead = false, hint, objects = false, pos, min = 0 }: {
    name: string; value?: string; on?: boolean; toggle?: () => void; opts?: Opt[];
    /** Step size settings through `opts`. */ step?: boolean; run?: () => void; /** An action that takes nothing away: not red. */ plain?: boolean;
    /** Inside a panel: a small key instead of a cell. */ key?: boolean;
    /** Its part is off: grey, still settable. */ off?: boolean; /** Nothing to set right now. */ dead?: boolean; hint?: string;
    /** The choices are things from the show or the hardware: two of them open the list (lib/pickRule). */ objects?: boolean;
    /** Stepping: where the value is in `opts` when the marked one is Auto, and the first real step. */ pos?: number; min?: number } = $props();
  let at = $state<DOMRect | null>(null);
  const i = $derived(pos ?? opts?.findIndex((o) => o.on) ?? -1);
  const open = (e: MouseEvent) => (at = (e.currentTarget as HTMLElement).getBoundingClientRect());
  const spec = $derived<PickSpec>({ title: name, numbers: false, fixed: !objects, choices: (opts ?? []).map((o, n) => ({ words: String(n), no: '', name: o.label, on: o.on })), onpick: (w) => w != null && opts?.[Number(w)].run() });
  const two = $derived(!objects && opts?.length === 2), set = $derived(!canPick(spec));
  let holdAt: DOMRect | null = null;
</script>

{#if toggle}
  <button type="button" class="st tg" class:key class:on class:off disabled={dead} aria-pressed={on} title={hint} onclick={toggle}><span class="nm">{name}</span><span class="v">{value || (on ? 'On' : 'Off')}</span></button>
{:else if step && opts}
  <div class="st sp" class:key class:off class:dead title={hint} role="group" aria-label={name}>
    <button type="button" class="pm" aria-label="Smaller" disabled={dead || i <= min} onclick={() => opts[i - 1].run()}>−</button>
    <button type="button" class="mid" disabled={dead} aria-haspopup="listbox" onclick={open}><span class="nm">{name}</span><span class="v">{value}</span></button>
    <button type="button" class="pm" aria-label="Bigger" disabled={dead || i >= opts.length - 1} onclick={() => opts[i + 1].run()}>+</button>
  </div>
{:else if run}
  <button type="button" class="st" class:red={!plain} class:key class:off disabled={dead} title={hint} onclick={run}><span class="nm">{name}</span><span class="v">{value}</span></button>
{:else}
  <button type="button" class="st" class:key class:off disabled={dead || set} title={hint} aria-haspopup={two ? undefined : 'listbox'} onpointerdown={(e) => (holdAt = e.currentTarget.getBoundingClientRect())}
    use:holdAction={two && !dead ? () => (at = holdAt) : null} onclick={(e) => tapPick(spec, () => open(e))}><span class="nm">{name}</span><span class="v">{value}</span><span class="ch">{#if !set}<Icon n={two ? 'swap' : 'right'} />{/if}</span></button>
{/if}
{#if at && opts}<PickDropdown {at} {spec} onclose={() => (at = null)} />{/if}

<style>
  .st { position: relative; min-width: 0; min-height: 56px;  height: 100%; width: 100%; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 5px; padding: 0 14px; border: 0; border-radius: 0; background: #232323; color: #b8b8b8; font: inherit; font-size: 12.5px; text-align: left; }
  .nm { max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .v { max-width: 100%; font-size: 18px; line-height: 1.2; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ch { position: absolute; right: 12px; bottom: 50%; transform: translateY(50%); color: var(--dim); font-size: 14px; }
  .st:has(.ch) { padding-right: 32px; }
  .tg .v { color: #8a8a8a; } .tg.on .v { color: #8fd69a; } .tg.on { background: #1d3322; box-shadow: inset 0 0 0 1px #3d6e45; }
  .red .v { color: #f0a49a; }
  .sp { flex-direction: row; align-items: stretch; padding: 0; gap: 0; }
  .mid { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 5px; border: 0; background: none; padding: 0; color: inherit; font: inherit; }
  .pm { width: 48px; flex: none; border: 0; background: #2d2d2d; color: #fff; font-size: 22px; padding: 0; border-radius: 0; }
  .pm:disabled { color: #555; }
  .off .nm, .off .v, .off.tg .v { color: #6f6f6f; } .off .ch { opacity: .4; }
  .off { background: #1a1a1a; } .off .pm { background: #202020; color: #777; }
  /* A key in a panel: 44 px, see-through, so the panel's own colour stays. */
  .key { height: 44px; min-height: 0; padding: 0 8px; gap: 1px; border-radius: 4px; background: rgba(255, 255, 255, .1); font-size: 10.5px; color: #a9b5ab; }
  .key .v { font-size: 14px; } .key .mid { gap: 1px; }
  .key.sp { padding: 0; overflow: hidden; } .key .pm { width: 44px; background: rgba(255, 255, 255, .08); font-size: 20px; }
  .key.st:has(.ch) { padding-right: 18px; } .key .ch { right: 6px; font-size: 11px; }
  .key.tg.on { background: #2f5c38; box-shadow: none; } .key.tg.on .v { color: #c9f2d0; } .key.tg .v { color: #9a9a9a; }
  .key.off { background: rgba(255, 255, 255, .045); }
  @media (max-width: 900px) { .key .v { font-size: 13px; letter-spacing: -.2px; } }
  .st:disabled, .dead { cursor: default; }
</style>
