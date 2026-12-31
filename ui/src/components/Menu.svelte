<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // MA3's Menu: full-screen settings that are not windows.
  import { screens, type Menu } from '../lib/screen.svelte';
  import Patch from '../views/Patch.svelte';
  import Backup from '../views/Backup.svelte';
  import PartialShowRead from '../views/PartialShowRead.svelte';
  import Output from '../views/Output.svelte';
  import Devices from '../views/Devices.svelte';
  import Shortcuts from '../views/Shortcuts.svelte';
  import Controllers from '../views/Controllers.svelte';
  import DisplayConfig from './DisplayConfig.svelte';
  import { storePrefs } from '../lib/storePrefs.svelte';
  import Help from './Help.svelte';
  import { lock } from '../lib/lock.svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from '../lib/icons';

  const TABS: { id: Exclude<Menu, null>; name: string; icon: IconName }[] = [
    // Order and names follow MA3's Menu: Backup (show files), Patch, DMX (MA3 DMX protocols, in and out), Surfaces.
    { id: 'backup', name: 'Backup', icon: 'backup' }, { id: 'patch', name: 'Patch', icon: 'plug' }, { id: 'output', name: 'DMX', icon: 'dmx' },
    { id: 'controllers', name: 'Surfaces', icon: 'surface' }, { id: 'shortcuts', name: 'Keyboard shortcuts', icon: 'keyboard' }, { id: 'display', name: 'Configure display', icon: 'display' }, { id: 'devices', name: 'Devices', icon: 'network' },
    // Pult addition: the manual as a Menu page too (MA3 has Help key, Help window and pop-up).
    { id: 'help', name: 'Help', icon: 'help' },
  ];
  // Narrow screens scroll the tabs: the open page's tab stays in sight, clear of Close.
  const seen = (id: string) => (el: HTMLElement) => { if (screens.menu === id) el.scrollIntoView({ block: 'nearest', inline: 'center' }); };
</script>

<div class="menu">
  <div class="mt">
    <b>Menu</b>
    {#each TABS as t}<button type="button" class="tab" class:on={screens.menu === t.id} {@attach seen(t.id)} onclick={() => (screens.menu = t.id)}><Icon n={t.icon} />&nbsp;{t.name}</button>
      <!-- MA3 keeps Partial Show Read inside Show Creator: Pult opens it from Backup, so its tab shows only while it is open. -->
      {#if t.id === 'backup' && screens.menu === 'psr'}<button type="button" class="tab on"><Icon n="download" />&nbsp;Partial show read</button>{/if}{/each}
    <!-- MA3 Store Settings is a pop-up, not a Menu page: it opens over the screen. -->
    <button type="button" class="tab" onclick={() => { screens.menu = null; storePrefs.open = true; }}><Icon n="save" />&nbsp;Store settings</button>
    <!-- MA3 locks from the power menu; Pult has none, so Lock sits here (and in the header). -->
    <button type="button" class="tab" onclick={() => { screens.menu = null; lock.open = true; }}><Icon n="lock" />&nbsp;Lock</button>
    <span style="flex:1"></span>
    <button type="button" class="tab x" onclick={() => (screens.menu = null)} aria-label="Close menu"><Icon n="close" /> Close</button>
  </div>
  <div class="mb">
    {#if screens.menu === 'patch'}<Patch />
    {:else if screens.menu === 'backup'}<Backup />
    {:else if screens.menu === 'psr'}<PartialShowRead />
    {:else if screens.menu === 'output'}<Output />
    {:else if screens.menu === 'devices'}<Devices />
    {:else if screens.menu === 'controllers'}<Controllers />
    {:else if screens.menu === 'shortcuts'}<Shortcuts />
    {:else if screens.menu === 'help'}<section class="win"><Help /></section>
    {:else}<section class="win"><div class="wt"><b>Configure display</b><span>Screen {screens.number}</span></div><div class="wb" use:scrollbar><DisplayConfig /></div></section>{/if}
  </div>
</div>

<style>
  .menu { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .mt { height: 40px; flex: none; display: flex; overflow-x: auto; overflow-y: hidden; align-items: center; gap: 2px; padding: 0 0 0 10px; background: #141414; border: 1px solid var(--line); }
  .mt b { margin-right: 12px; color: #d6d6d6; }
  .tab { height: 38px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 10px; white-space: nowrap; flex: none; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  /* Stays in reach when the tabs are wider than the screen. */
  .tab.x { position: sticky; right: 0; background: #141414; }
  .mb { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .mb > .win { flex: 1; }
</style>
