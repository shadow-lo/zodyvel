<script lang="ts">
  // Menünün altındaki sekme çubuğu: seçili sekme adını yazar, zemini kayar (yalnız transform). Tekerlek sırayla geçer,
  // uçta durur. Ok tuşlarını Start.svelte dinler.
  import { tick } from 'svelte';
  import { wheelStep } from '../lib/groups';
  import type { MotionLevel } from '../lib/motion';
  import { play } from '../dock/flip';
  import { pixelPop } from '../island/pixel-pop';
  import { usePixel } from '../lib/pixel-look';
  import StartIcon from './StartIcon.svelte';
  import { stepTab, type START_TABS, type StartTab } from './view';

  interface Props {
    tabs: typeof START_TABS;
    /** Seçili sekme; arama yazılıyken yok. */
    current: StartTab | null;
    motion: MotionLevel;
    onpick: (tab: StartTab) => void;
    /** Widget'ları düzenle; yalnız Başlat sekmesinde. */
    onedit?: () => void;
    /** Zodyvel'in ayarları. */
    onsettings: () => void;
    /** Windows Ayarları. */
    onwindows: () => void;
    /** Güç menüsü açık. */
    power: boolean;
    onpower: () => void;
  }
  let { tabs, current, motion, onpick, onedit, onsettings, onwindows, power, onpower }: Props = $props();

  let row = $state<HTMLElement>();
  let mark = $state<HTMLElement>();
  let last: { x: number; w: number } | null = null;
  const px = usePixel();

  // İşaret seçili düğmenin yerine oturur, eski yerinden kayarak gelir. Genişlik canlanmaz, ölçekle karşılanır.
  $effect(() => {
    void [current, tabs.length];
    void tick().then(() => {
      if (!mark) return;
      const on = row?.querySelector<HTMLElement>('.on');
      mark.hidden = !on;
      if (!on) return void (last = null);
      const now = { x: on.offsetLeft, w: on.offsetWidth };
      mark.style.width = `${now.w}px`;
      mark.style.transform = `translateX(${now.x}px)`;
      if (last && last.x !== now.x) {
        play(mark, [{ transform: `translateX(${last.x}px) scaleX(${last.w / now.w})` }, { transform: `translateX(${now.x}px)` }], 220, motion);
        if (px?.on && motion === 'full') pixelPop(on);
      }
      last = now;
    });
  });

  let acc = 0;
  let locked = 0;
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const now = performance.now();
    if (now < locked) return;
    const s = wheelStep(acc, Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX);
    acc = s.acc;
    if (!s.dir) return;
    locked = now + 200;
    const next = stepTab(tabs, current ?? 'home', s.dir, false);
    if (next !== current) onpick(next);
  }
</script>

<nav class="bar" aria-label="Başlat menüsü sekmeleri" {onwheel}>
  <div class="tabs" bind:this={row}>
    <span class="mark" bind:this={mark} hidden aria-hidden="true"></span>
    {#each tabs as t (t.id)}
      {@const on = t.id === current}
      <button class="tab" class:on aria-pressed={on} aria-label={t.name} onclick={() => onpick(t.id)}>
        <StartIcon name={t.id} />
        {#if on}<span>{t.name}</span>{:else}<span class="tip" aria-hidden="true">{t.name}</span>{/if}
      </button>
    {/each}
  </div>
  <div class="end">
    {#if onedit}<button class="tab" aria-label="Widget’ları düzenle" onclick={onedit}><StartIcon name="pen" /><span class="tip" aria-hidden="true">Widget’ları düzenle</span></button>{/if}
    <button class="tab" aria-label="Zodyvel ayarları" onclick={onsettings}><StartIcon name="settings" /><span class="tip" aria-hidden="true">Zodyvel ayarları</span></button>
    <button class="tab" aria-label="Windows Ayarları" onclick={onwindows}><StartIcon name="windows" /><span class="tip" aria-hidden="true">Windows Ayarları</span></button>
    <button class="tab" class:open={power} data-power aria-label="Güç" aria-haspopup="menu" aria-expanded={power} onclick={onpower}><StartIcon name="power" />{#if !power}<span class="tip right" aria-hidden="true">Güç</span>{/if}</button>
  </div>
</nav>

<style>
  .bar {
    position: relative;
    flex: none;
    height: 36px;
    margin-top: 12px;
    display: flex;
    justify-content: center;
  }
  .tabs {
    position: relative;
    display: flex;
    gap: 4px;
  }
  .mark {
    position: absolute;
    left: 0;
    top: 0;
    height: 36px;
    border-radius: 11px;
    background: var(--wa-15);
    transform-origin: 0 0;
  }
  .tab {
    position: relative;
    min-width: 42px;
    height: 36px;
    padding: 0 12px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    color: var(--text-2);
    font-size: 13.5px;
    white-space: nowrap;
  }
  .tab:hover {
    color: var(--text);
    background: var(--wa-6);
  }
  .tab.on {
    color: var(--text);
    font-weight: 600;
    background: none;
  }
  .end {
    position: absolute;
    right: 0;
    top: 0;
    display: flex;
    gap: 2px;
  }
  .tab.open {
    color: var(--text);
    background: var(--wa-10);
  }
  .tip {
    position: absolute;
    z-index: 2;
    left: 50%;
    bottom: calc(100% + 8px);
    transform: translateX(-50%);
    padding: 4px 10px;
    border-radius: 8px;
    background: #2a2c37;
    color: var(--text);
    font-size: 12px;
    opacity: 0;
    pointer-events: none;
  }
  .tip.right {
    left: auto;
    right: 0;
    transform: none;
  }
  .tab:hover .tip,
  .tab:focus-visible .tip {
    opacity: 1;
  }
</style>
