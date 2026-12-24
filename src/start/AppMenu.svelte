<script lang="ts">
  // Uygulamanın ya da dosyanın sağ tık menüsü. Dışarı tıklama, Esc ve kaydırma kapatır.
  import { onMount } from 'svelte';
  import type { MotionLevel } from '../lib/motion';
  import type { MenuItem } from './model';
  import { play } from '../dock/flip';

  interface Props {
    at: { x: number; y: number };
    name: string;
    items: readonly MenuItem[];
    motion: MotionLevel;
    onclose: () => void;
  }
  let { at, name, items, motion, onclose }: Props = $props();

  let el = $state<HTMLElement>();
  onMount(() => {
    if (!el) return;
    // Kartın içinde kalır.
    const room = el.parentElement!.getBoundingClientRect();
    const x = Math.min(at.x - room.left, room.width - el.offsetWidth - 10);
    const y = Math.min(at.y - room.top, Math.min(room.height, innerHeight - room.top) - el.offsetHeight - 10);
    el.style.left = `${Math.max(10, x)}px`;
    el.style.top = `${Math.max(10, y)}px`;
    play(el, [{ transform: 'scale(0.96)', opacity: 0 }, { transform: 'none', opacity: 1 }], 140, motion);
    el.querySelector('button')?.focus({ preventScroll: true });
  });

  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault();
      return onclose();
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const list = [...(el?.querySelectorAll('button') ?? [])];
    const i = list.indexOf(document.activeElement as HTMLButtonElement);
    list[(i + (e.key === 'ArrowDown' ? 1 : list.length - 1)) % list.length]?.focus();
  }
  const run = (job: () => void) => () => (onclose(), job());
</script>

<svelte:window onpointerdown={e => el && !el.contains(e.target as Node) && onclose()} onwheel={onclose} />

<div class="menu" bind:this={el} role="menu" tabindex="-1" aria-label={name} {onkeydown}>
  {#each items as item (item.name)}<button role="menuitem" onclick={run(item.run)}>{item.name}</button>{/each}
</div>

<style>
  .menu {
    position: absolute;
    z-index: 6;
    width: 200px;
    padding: 6px;
    border-radius: 13px;
    background: #23252f;
    box-shadow:
      0 0 0 1px var(--wa-9),
      0 10px 26px rgb(0 0 0 / 0.42);
    transform-origin: 0 0;
    outline: none;
  }
  button {
    width: 100%;
    height: 34px;
    padding: 0 12px;
    border-radius: 8px;
    text-align: left;
    color: var(--text);
    font-size: 13px;
  }
  button:hover,
  button:focus-visible {
    background: var(--wa-10);
    outline: none;
  }
</style>
