<script lang="ts">
  let now = $state(new Date());
  $effect(() => { const t = setInterval(() => (now = new Date()), 1000); return () => clearInterval(t); });
</script>

<div class="clock m">{now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })}</div>

<style>
  .clock { height: 100%; display: flex; align-items: center; justify-content: center; font-size: clamp(20px, 6vw, 72px); color: var(--bright); container-type: size; }
</style>
