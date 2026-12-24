<script lang="ts">
  // Üst çubuğun sağındaki uygulama kısayolları (Sade B Ü1, design/sade-B-ust-cubuk-karsilama.html): eklenen
  // kısayollar (en çok 4) 24 px, tek tıkla açılır (ada kapanır). Ekleme, kaldırma, düzenleme Araçlar ›
  // Uygulamalar'da kalır: sağ tık oraya götürür. Renk yok, boşta hareket yok; yalnız basınca küçülme (transform).
  // Önceki sağ kenar dikey şeridinin (AppRail) yerini aldı; ekran gövdesi artık tam genişlik.
  import { appIcon, appLetter, isWebApp, launchApp } from '../../lib/apps.svelte';
  import type { AppShortcut } from '../../lib/types';
  import Px from './Px.svelte';

  /** `max`: gösterilecek kısayol (üst çubukta 4, Sekmeler'in alt satırında daha çok); liste Dock ile ortak, 12'ye kadar. */
  let { apps, onlaunch, onmanage, max = 4 }: { apps: AppShortcut[]; onlaunch: () => void; onmanage: () => void; max?: number } = $props();

  let failed = $state<string | null>(null);
  let failTimer: ReturnType<typeof setTimeout> | undefined;
  async function open(event: MouseEvent, app: AppShortcut) {
    event.stopPropagation();
    const error = await launchApp(app);
    clearTimeout(failTimer);
    if (error) {
      failed = app.id;
      failTimer = setTimeout(() => (failed = null), 3000);
    } else onlaunch();
  }
  function manage(event: MouseEvent) {
    event.preventDefault();
    event.stopPropagation();
    onmanage();
  }
</script>

<span class="apps" role="toolbar" aria-label="Uygulamalar">
  {#each apps.slice(0, max) as app (app.id)}
    {@const icon = appIcon(app)}
    <button
      class="app"
      class:failed={failed === app.id}
      title={failed === app.id ? `${app.name} açılamadı` : `${app.name} (sağ tık: düzenle)`}
      aria-label={app.name}
      onclick={event => open(event, app)}
      oncontextmenu={manage}
    >
      {#if icon}
        <img src={icon} alt="" draggable="false" />
      {:else if isWebApp(app)}
        <Px name="globe"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" /><path d="M4 12h16M12 4c2.4 2.4 2.4 13.6 0 16M12 4c-2.4 2.4-2.4 13.6 0 16" /></svg></Px>
      {:else}
        <b>{appLetter(app)}</b>
      {/if}
    </button>
  {/each}
</span>

<style>
  .apps {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }
  .app {
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 7px;
    display: grid;
    place-items: center;
    background: var(--wa-5);
    color: var(--text);
    overflow: hidden;
    transition: transform 120ms ease;
  }
  .app:hover {
    background: var(--wa-12);
  }
  .app:active {
    transform: scale(0.9);
  }
  .app.failed {
    box-shadow: inset 0 0 0 1px var(--line-strong);
    color: var(--text-3);
  }
  img {
    width: 16px;
    height: 16px;
  }
  b {
    font-size: var(--fs-11);
    font-weight: 650;
  }
  svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
</style>
