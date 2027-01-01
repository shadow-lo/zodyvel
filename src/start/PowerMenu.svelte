<script lang="ts">
  // Güç menüsü: Kilitle, Uyku, Hazırda beklet (Windows'ta açıksa), Oturumu kapat, Yeniden başlat, Kapat; Dock açıksa
  // üstte "Dock’u kapat". Bir şey kapatanlar ikinci tıklama ister (model.ts pressPower); çift tıklama ve basılı tutulan Enter onay sayılmaz. Dışarı tıklama ve Esc kapatır.
  import { onMount } from 'svelte';
  import { play } from '../dock/flip';
  import type { MotionLevel } from '../lib/motion';
  import { powerItems, pressPower, type Armed, type PowerId } from './model';
  import StartIcon from './StartIcon.svelte';

  let { motion, dockOn, hibernate, onrun, onclose }: { motion: MotionLevel; dockOn: boolean; hibernate: boolean; onrun: (id: PowerId) => void; onclose: () => void } = $props();

  const ICON = { dock: 'dock', lock: 'lock', sleep: 'sleep', hibernate: 'hibernate', signout: 'signout', restart: 'restart', shutdown: 'power' } as const;
  let el = $state<HTMLElement>();
  let armed = $state<Armed>(null);

  onMount(() => {
    if (!el) return;
    play(el, [{ transform: 'translateY(6px) scale(0.97)', opacity: 0 }, { transform: 'none', opacity: 1 }], 140, motion);
    // Odak eskisi gibi Kilitle'de başlar; Dock düğmesine yukarı okla çıkılır.
    el.querySelector<HTMLElement>('button:not(.dock)')?.focus({ preventScroll: true });
  });

  function press(id: PowerId) {
    const next = pressPower(armed, id, performance.now());
    armed = next.armed;
    if (!next.run) return;
    onclose();
    onrun(id);
  }

  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault();
      return onclose();
    }
    if (e.repeat && (e.key === 'Enter' || e.key === ' ')) return e.preventDefault();
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const list = [...(el?.querySelectorAll('button') ?? [])];
    const i = list.indexOf(document.activeElement as HTMLButtonElement);
    list[(i + (e.key === 'ArrowDown' ? 1 : list.length - 1)) % list.length]?.focus();
  }

  function outside(e: PointerEvent) {
    const at = e.target as Element;
    // Düğmenin kendisi aç/kapa yapar.
    if (el && !el.contains(at) && !at.closest('[data-power]')) onclose();
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="menu" bind:this={el} role="menu" tabindex="-1" aria-label="Güç" {onkeydown}>
  {#each powerItems(dockOn, hibernate) as p (p.id)}
    {@const ready = armed?.id === p.id}
    <button role="menuitem" class:dock={p.id === 'dock'} class:armed={ready} onclick={() => press(p.id)}>
      <StartIcon name={ICON[p.id]} />
      {#if p.id === 'dock'}
        <span>{p.name}{#if ready}<small role="status">Yine tıkla. Geri açmak için: Ayarlar › Dock</small>{/if}</span>
      {:else}
        <span>{p.name}</span>{#if ready}<em role="status">Yine tıkla</em>{/if}
      {/if}
    </button>
    {#if p.id === 'dock'}<hr />{/if}
  {/each}
</div>

<style>
  .menu {
    position: absolute;
    z-index: 6;
    right: 0;
    bottom: 46px;
    width: 230px;
    padding: 6px;
    border-radius: 16px;
    background: #23252f;
    box-shadow:
      0 0 0 1px var(--wa-9),
      0 12px 30px rgb(0 0 0 / 0.42);
    transform-origin: 100% 100%;
    outline: none;
  }
  button {
    width: 100%;
    height: 40px;
    padding: 0 11px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    color: var(--text);
    font-size: 13.5px;
  }
  /* Hazırken alta yazı girer: menü yukarı uzar, ötekiler kıpırdamaz. */
  .dock {
    height: auto;
    min-height: 40px;
    padding-block: 8px;
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 11.5px;
    line-height: 1.35;
  }
  hr {
    height: 1px;
    margin: 5px 11px;
    border: 0;
    background: var(--wa-9);
  }
  button:hover,
  button:focus-visible {
    background: var(--wa-10);
    outline: none;
  }
  .armed,
  .armed:hover,
  .armed:focus-visible {
    background: var(--red);
    color: var(--on-red);
  }
  em {
    margin-left: auto;
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
</style>
