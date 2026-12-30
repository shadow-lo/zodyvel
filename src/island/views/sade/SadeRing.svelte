<script lang="ts">
  // Sade: halkalı kutu (Zodymetre, Bilgisayar). Kutunun tamamı düğmedir.
  import type { Snippet } from 'svelte';
  import Ring from '../../parts/Ring.svelte';

  interface Props {
    ratio: number;
    color: string;
    value: string;
    name: string;
    icon?: Snippet;
    label?: string;
    title?: string;
    onclick: () => void;
  }
  let { ratio, color, value, name, icon, label, title, onclick }: Props = $props();
</script>

<button class="pane" aria-label={label} {title} {onclick}>
  <span class="ring"><Ring {ratio} size={78} stroke={6} {color} /><span>{value}</span></span>
  <span class="name">{@render icon?.()}<b class="cut">{name}</b></span>
</button>

<style>
  .pane {
    border-radius: 16px;
    padding: 0 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 7px;
  }
  .name {
    max-width: 100%;
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
