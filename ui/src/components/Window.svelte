<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, info = '', right, children, style = '' }: { title: string; info?: string; right?: Snippet; children: Snippet; style?: string } = $props();
</script>

<section class="win" {style} aria-label={title}>
  <div class="wt"><b>{title}</b><span>{info}</span><span style="flex:1"></span>{@render right?.()}</div>
  <div class="wb">{@render children()}</div>
</section>
