<script lang="ts">
  // Aramadaki uygulamanın kendi simgesi; Windows vermezse baş harfi.
  import { appName, type CallApp } from '../../lib/calls';
  import { callIcon } from '../../lib/calls.svelte';

  let { app, size }: { app: CallApp; size: number } = $props();
</script>

<span class="ci" style:width="{size}px" style:height="{size}px" title={appName(app)}>
  {#await callIcon(app) then url}
    {#if url}<img src={url} alt="" width={size} height={size} draggable="false" />{:else}<b style:font-size="{Math.round(size * 0.62)}px">{appName(app)[0]}</b>{/if}
  {/await}
</span>

<style>
  .ci {
    flex: none;
    display: grid;
    place-items: center;
  }
  b {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    border-radius: 28%;
    background: var(--wa-12, rgb(255 255 255 / 0.12));
    color: var(--text);
    font-weight: 700;
  }
</style>
