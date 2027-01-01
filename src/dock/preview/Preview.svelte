<script lang="ts">
  // Dock pencere önizleme kartı (design/dock-tepsi-widget.html bölüm 2). Ayrı, odak almayan pencere
  // (src-tauri/src/dock/peek.rs). Burada yalnız çerçeve, başlık ve X çizilir; pencere görüntüsünü DWM, bildirilen
  // yuvanın üstüne kendisi çizer. Hareket yok (eskiz durağan). Ortak store.svelte.ts içe alınmaz: izinler dar kalsın.
  import { onMount, tick } from 'svelte';
  import { call, on } from '../../lib/ipc';
  import { pinLetter } from '../../lib/pins';
  import type { Settings } from '../../lib/types';
  import Pix from '../flyout/Pix.svelte';
  import { panelLook } from '../panel-look.svelte';
  import { onMiddle, toSlot } from './slots';

  type Card = { hwnd: number; title: string };
  type Show = { turn: number; key: string; name: string; cards: Card[]; cardW: number };

  let show = $state<Show | null>(null);
  let icon = $state<string | null>(null);
  let iconKey = '';
  let list: HTMLElement | undefined = $state();

  const look = panelLook();
  const theme = (s: Settings | undefined) => s && look.settings(s);

  async function apply(next: Show | null | undefined) {
    if (!next) return;
    show = next;
    if (next.key !== iconKey) {
      iconKey = next.key;
      icon = null;
      void call<string | null>('dock_icon', { key: next.key }).then(url => {
        if (iconKey === next.key) icon = url ?? null;
      });
    }
    await tick();
    requestAnimationFrame(() => report(next.turn));
  }

  // Görüntü yuvaları Rust'a (fiziksel piksel). Pencere ilk kez bu bildirimle görünür.
  function report(turn: number) {
    if (!show || show.turn !== turn || !list) return;
    const dpr = window.devicePixelRatio || 1;
    const slots = [...list.querySelectorAll<HTMLElement>('[data-hwnd]')].map(el => toSlot(Number(el.dataset.hwnd), el.getBoundingClientRect(), dpr));
    void call('dock_preview_slots', { turn, slots });
  }
  // X ve orta tuş aynı yoldan: yalnız o pencereye normal kapatma isteği (uygulama kaydetmeyi sorabilir).
  const close = (hwnd: number) => void call('dock_preview_close', { hwnd });
  // Başka ölçekli ekrana geçince yuvalar yeniden bildirilir.
  const resized = () => show && report(show.turn);

  onMount(() => {
    void call<Settings>('get_settings').then(theme);
    void call<Show | null>('dock_preview_state').then(apply);
    const stops = [on<Settings>('settings://changed', theme), on<Show>('preview://show', apply)];
    window.addEventListener('resize', resized);
    return () => {
      stops.forEach(stop => stop());
      window.removeEventListener('resize', resized);
    };
  });
</script>

<div
  class="prev {look.class}"
  data-tone={look.tone}
  style={look.style}
  role="presentation"
  onpointerenter={() => void call('dock_preview_hover', { inside: true })}
  onpointerleave={() => void call('dock_preview_hover', { inside: false })}
>
  {#if show}
    <div class="cards" bind:this={list}>
      {#each show.cards as card (card.hwnd)}
        <div class="pcard" style:width="{show.cardW}px" role="button" tabindex="-1" title={card.title || show.name} onclick={() => void call('dock_preview_focus', { hwnd: card.hwnd })} onkeydown={() => {}} {...onMiddle(() => close(card.hwnd))}>
          <div class="phead">
            {#if icon}<img class="ic" src={icon} alt="" draggable="false" />{:else}<b class="ic">{pinLetter(show.name)}</b>{/if}
            <span class="n">{card.title || show.name}</span>
            <button
              class="x"
              title="Pencereyi kapat"
              aria-label="Pencereyi kapat"
              onclick={e => {
                e.stopPropagation();
                close(card.hwnd);
              }}
            >
              <Pix name="x" box={13}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" /></svg></Pix>
            </button>
          </div>
          <div class="thumb" data-hwnd={card.hwnd}></div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
    margin: 0;
    user-select: none;
  }
  /* Yüzey Flyout paneliyle aynı: --dock-pop zemin, --dock-line kenar, 16 px köşe.
     Ölçüler peek.rs ile aynı: iç boşluk 8 + kenarlık 1, kart 142 px yüksek (6+1 boşluk/kenar, 24 başlık, 4 ara, 100 görüntü), aralık 8. */
  .prev {
    position: fixed;
    inset: 0;
    padding: 8px;
    background: var(--dock-pop);
    border: 1px solid var(--dock-line);
    border-radius: 16px;
    color: var(--text);
    font-size: 13px;
  }
  .cards {
    display: flex;
    gap: 8px;
  }
  .pcard {
    box-sizing: border-box;
    flex: none;
    height: 142px;
    padding: 6px;
    border-radius: 11px;
    border: 1px solid transparent;
    transition:
      background var(--t-fast),
      border-color var(--t-fast);
  }
  .pcard:hover {
    background: var(--wa-6);
    border-color: var(--line);
  }
  .phead {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding-left: 2px;
  }
  .ic {
    width: 16px;
    height: 16px;
    flex: none;
    border-radius: 5px;
  }
  b.ic {
    display: grid;
    place-items: center;
    background: var(--surface-3);
    font-size: 9px;
  }
  .n {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .x {
    width: 24px;
    height: 24px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 7px;
    color: var(--text-3);
    transition:
      background var(--t-fast),
      color var(--t-fast);
  }
  .x:hover {
    background: var(--wa-14, rgb(255 255 255 / 0.14));
    color: var(--text);
  }
  .x svg {
    width: 13px;
    height: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
  }
  /* Pencere görüntüsünün yuvası: görüntü gelene kadar (ya da en-boy oranı boşluk bırakınca) koyu zemin. */
  .thumb {
    box-sizing: border-box;
    height: 100px;
    margin-top: 4px;
    border-radius: 8px;
    background: var(--dock-tile);
    border: 1px solid var(--line);
  }
</style>
