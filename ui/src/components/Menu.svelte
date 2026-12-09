<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // MA3's Menu: full-screen settings that are not windows.
  import { screens, type Menu } from '../lib/screen.svelte';
  import Patch from '../views/Patch.svelte';
  import Setup from '../views/Setup.svelte';
  import Mapping from '../views/Mapping.svelte';
  import DisplayConfig from './DisplayConfig.svelte';
  import { storePrefs } from '../lib/storePrefs.svelte';

  const TABS: { id: Exclude<Menu, null>; name: string }[] = [
    { id: 'patch', name: 'Patch' }, { id: 'mapping', name: 'Input mapping' }, { id: 'setup', name: 'Setup' }, { id: 'display', name: 'Configure display' },
  ];
</script>

<div class="menu">
  <div class="mt">
    <b>Menu</b>
    {#each TABS as t}<button type="button" class="tab" class:on={screens.menu === t.id} onclick={() => (screens.menu = t.id)}>{t.name}</button>{/each}
    <!-- MA3 Store Settings is a pop-up, not a Menu page: it opens over the screen. -->
    <button type="button" class="tab" onclick={() => { screens.menu = null; storePrefs.open = true; }}>Store settings</button>
    <span style="flex:1"></span>
    <button type="button" class="tab" onclick={() => (screens.menu = null)} aria-label="Close menu">✕ Close</button>
  </div>
  <div class="mb">
    {#if screens.menu === 'patch'}<Patch />
    {:else if screens.menu === 'setup'}<Setup />
    {:else if screens.menu === 'mapping'}<Mapping />
    {:else}<section class="win"><div class="wt"><b>Configure display</b><span>Screen {screens.number}</span></div><div class="wb" use:scrollbar><DisplayConfig /></div></section>{/if}
  </div>
</div>

<style>
  .menu { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .mt { height: 40px; flex: none; display: flex; align-items: center; gap: 2px; padding: 0 0 0 10px; background: #141414; border: 1px solid var(--line); }
  .mt b { margin-right: 12px; color: #d6d6d6; }
  .tab { height: 38px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 14px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .mb { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .mb > .win { flex: 1; }
</style>
