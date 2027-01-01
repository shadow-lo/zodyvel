<script lang="ts">
  // Ayarlar penceresi: solda konular, sağda tek sayfa. Alt sayfanın başında geri düğmesi olur. Değişiklikler hemen
  // kaydedilir ve adaya ulaşır. Sayfalar pages.ts'te, satırlar rows.ts'te.
  import { onMount, tick, type Component } from 'svelte';
  import Zody from '../mascot/Zody.svelte';
  import { on } from '../lib/ipc';
  import { AI_PAGES, noAi } from '../lib/modules';
  import { data, loadSettings, watchAgents, watchSettings } from '../lib/store.svelte';
  import { applyTheme } from '../lib/theme';
  import type { Autostart } from '../lib/types';
  import Icon from './Icon.svelte';
  import { PAGES, pageOf, resolvePage, topOf, type Page } from './pages';
  import Ada from './pages/Ada.svelte';
  import Ai from './pages/Ai.svelte';
  import Baslat from './pages/Baslat.svelte';
  import Bildirim from './pages/Bildirim.svelte';
  import Cember from './pages/Cember.svelte';
  import Centik from './pages/Centik.svelte';
  import Dock from './pages/Dock.svelte';
  import Ekran from './pages/Ekran.svelte';
  import Github from './pages/Github.svelte';
  import Gorunum from './pages/Gorunum.svelte';
  import Gunluk from './pages/Gunluk.svelte';
  import Isler from './pages/Isler.svelte';
  import Kisayol from './pages/Kisayol.svelte';
  import Limit from './pages/Limit.svelte';
  import Mail from './pages/Mail.svelte';
  import Mesaj from './pages/Mesaj.svelte';
  import Pc from './pages/Pc.svelte';
  import Profil from './pages/Profil.svelte';
  import Sekmeler from './pages/Sekmeler.svelte';
  import Sistem from './pages/Sistem.svelte';
  import Widget from './pages/Widget.svelte';
  import ZodyPage from './pages/ZodyPage.svelte';
  import { here, many, watch as watchOwnProfiles } from './profiles.svelte';
  import { findRow } from './rows';
  import Search from './Search.svelte';
  import { connectionIssues, go, loadAutostart, refreshConnections, reveal, ui } from './state.svelte';

  const VIEWS: Record<Page, Component> = {
    ekran: Ekran, profil: Profil, ada: Ada, sekmeler: Sekmeler, centik: Centik, widget: Widget, dock: Dock, baslat: Baslat, cember: Cember,
    gorunum: Gorunum, ai: Ai, limit: Limit, zody: ZodyPage, isler: Isler, mesaj: Mesaj, mail: Mail, github: Github,
    gunluk: Gunluk, pc: Pc, bildirim: Bildirim, kisayol: Kisayol, sistem: Sistem,
  };
  const MENU = PAGES.filter(p => !p.parent);

  const issues = $derived(connectionIssues(noAi(data.settings) ? ui.connections.filter(c => c.installed || c.error) : ui.connections));
  // Yapay zekâ kapalıyken alt sayfaları açılmaz: onu açan anahtarın sayfası gelir.
  const page = $derived(pageOf(noAi(data.settings) && (AI_PAGES as readonly string[]).includes(ui.page) ? 'ai' : ui.page));
  const top = $derived(topOf(page.id));
  const View = $derived(VIEWS[page.id]);

  $effect(() => applyTheme(data.settings.appearance.theme, data.settings.appearance.surface, data.settings.appearance.layout, data.settings.appearance.pixelTone));

  let main: HTMLElement | undefined = $state();
  $effect(() => {
    void page.id;
    main?.scrollTo({ top: 0 });
  });

  // Aramadan gelindi: sayfa çizildikten sonra satırı ortaya kaydırır ve kısa süre vurgular (yalnız opacity). Satır şu an
  // görünmüyorsa (bağlı olduğu ayar kapalı) onu açan satır vurgulanır.
  let lastReveal = 0;
  $effect(() => {
    const { row, tick: n } = reveal;
    void page.id;
    if (!row || n === lastReveal) return;
    lastReveal = n;
    void tick().then(() => requestAnimationFrame(() => void flash(row)));
  });

  async function flash(id: string): Promise<void> {
    const seen = new Set<string>();
    for (let row = findRow(id); row && !seen.has(row.id); row = findRow(row.needs ?? '')) {
      seen.add(row.id);
      if (row.page !== page.id) {
        // Anahtar başka sayfada (ör. tema): oraya geçilir.
        go(row.page);
        await tick();
      }
      if (row.more) {
        ui.more[row.page] = true;
        await tick();
      }
      const target = main?.querySelector<HTMLElement>(`[data-row="${CSS.escape(row.id)}"]`);
      if (!target) continue;
      const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
      target.scrollIntoView({ block: 'center', behavior: calm ? 'auto' : 'smooth' });
      target.classList.remove('hit');
      void target.offsetWidth;
      target.classList.add('hit');
      target.addEventListener('animationend', () => target.classList.remove('hit'), { once: true });
      return;
    }
  }

  onMount(() => {
    void loadSettings();
    void loadAutostart();
    void refreshConnections();
    const stops = [
      watchSettings(),
      watchAgents(),
      watchOwnProfiles(),
      on<Autostart>('autostart://changed', a => (ui.autostart = a)),
      // Arama çubuğundan ya da adadan bir sayfa istendi; pencere zaten açıktı.
      on<string>('settings://goto', p => {
        const id = resolvePage(p);
        if (id) go(id);
      }),
    ];
    return () => stops.forEach(stop => stop());
  });
</script>

<div class="shell">
  <nav class="side" aria-label="Ayarlar bölümleri">
    <div class="brand"><Zody mood="idle" size={32} alive interactive /><span>Zodyvel</span></div>
    {#each MENU as p (p.id)}
      <button class="nav" class:on={top === p.id} aria-current={top === p.id ? 'page' : undefined} onclick={() => go(p.id)}>
        <Icon name={p.icon} size={18} />
        <span>{p.name}</span>
        {#if p.id === 'ai' && issues}<span class="badge" title="Bakman gereken {issues} şey var">{issues}</span>{/if}
      </button>
    {/each}
    <p class="foot" class:bad={ui.failed}>
      {ui.failed ? 'Ayarlar kaydedilemedi.' : ui.saving ? 'Kaydediliyor…' : 'Değişiklikler hemen uygulanır.'}
    </p>
  </nav>

  <div class="col">
    <header class="top"><Search /></header>
    <main bind:this={main}>
      {#key page.id}
        <div class="pg">
          {#if page.parent}
            <button class="back" onclick={() => go(page.parent!)}><Icon name="left" size={18} />{pageOf(page.parent).name}</button>
          {/if}
          <h1>{page.name}</h1>
          <p class="lead">{page.lead}</p>
          {#if page.look && many()}<p class="saves">Görünüm değişiklikleri "{here()!.name}" profiline kaydedilir</p>{/if}
          <View />
        </div>
      {/key}
    </main>
  </div>
</div>

<style>
  .shell {
    height: 100vh;
    display: flex;
  }
  .side {
    width: 208px;
    flex: none;
    padding: 16px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: auto;
    background: color-mix(in srgb, var(--accent) 3%, var(--bg));
    border-right: 1px solid var(--line);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 16px;
    font-size: var(--fs-15);
    font-weight: 650;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 38px;
    padding: 6px 10px;
    border-radius: 10px;
    color: var(--text-2);
    text-align: left;
  }
  .nav > span:first-of-type {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .nav:hover {
    background: var(--surface);
    color: var(--text);
  }
  .nav.on {
    background: color-mix(in srgb, var(--accent) 17%, transparent);
    color: var(--text);
  }
  .nav.on > :global(svg) {
    color: var(--accent);
  }
  .badge {
    flex: none;
    margin-left: auto;
    min-width: 18px;
    padding: 1px 5px;
    border-radius: 9px;
    background: var(--amber);
    color: var(--on-amber);
    font-size: var(--fs-10);
    font-weight: 700;
    text-align: center;
  }
  .foot {
    margin: auto 0 0;
    padding: 14px 10px 0;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .foot.bad {
    color: var(--red);
  }
  .col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .top {
    flex: none;
    position: relative;
    z-index: 5;
    padding: 16px 28px 6px;
  }
  main {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 14px 28px 36px;
  }
  .pg {
    max-width: 680px;
    margin: 0 auto;
    animation: page-in 0.2s var(--ease);
  }
  @keyframes page-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 4px -6px;
    padding: 4px 10px 4px 4px;
    border-radius: 8px;
    color: var(--text-2);
  }
  .back:hover {
    background: var(--surface);
    color: var(--text);
  }
  h1 {
    margin: 0;
    font-size: 25px;
    font-weight: 650;
    line-height: 1.25;
  }
  .lead {
    margin: 2px 0 18px;
    color: var(--text-2);
  }
  .saves {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: -8px 0 16px;
    color: var(--text-2);
    font-size: var(--fs-13);
  }
  .saves::before {
    content: '';
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .pg {
      animation: none;
    }
  }
</style>
