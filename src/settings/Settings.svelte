<script lang="ts">
  // Ayarlar penceresi (Denetim Merkezi): solda 8 üst sayfa, sağda seçili üst sayfanın bölümleri alt alta.
  // Değişiklikler hemen kaydedilir ve adaya ulaşır. Üst sayfalar ve bölümleri pages.ts GROUPS/BLOCKS'ta.
  import { onMount, tick } from 'svelte';
  import Zody from '../mascot/Zody.svelte';
  import { on } from '../lib/ipc';
  import { data, loadSettings, watchAgents, watchSettings } from '../lib/store.svelte';
  import { applyTheme } from '../lib/theme';
  import type { Autostart } from '../lib/types';
  import Icon from './Icon.svelte';
  import About from './pages/About.svelte';
  import Appearance from './pages/Appearance.svelte';
  import Connections from './pages/Connections.svelte';
  import Dock from './pages/Dock.svelte';
  import Features from './pages/Features.svelte';
  import IslandPage from './pages/IslandPage.svelte';
  import ZodyAssistant from './pages/ZodyAssistant.svelte';
  import Jobs from './pages/Jobs.svelte';
  import Modules from './pages/Modules.svelte';
  import Notifications from './pages/Notifications.svelte';
  import Overview from './pages/Overview.svelte';
  import RingMenu from './pages/RingMenu.svelte';
  import Shortcuts from './pages/Shortcuts.svelte';
  import Sources from './pages/Sources.svelte';
  import StartMenu from './pages/StartMenu.svelte';
  import Startup from './pages/Startup.svelte';
  import Widgets from './pages/Widgets.svelte';
  import { BLOCKS, GROUPS, PAGES, topOf, type Top } from './pages';
  import Search from './Search.svelte';
  import { connectionIssues, go, loadAutostart, refreshConnections, reveal, ui, type Page } from './state.svelte';
  import { fold } from '../lib/search';
  import { AI_PAGES, noAi } from '../lib/modules';


  const badges = $derived<Partial<Record<Top, number>>>({ sistem: connectionIssues(ui.connections) });
  // T1: "AI kullanmıyorum" açıkken Zody asistanı ve Zody'nin işleri bölümleri çizilmez.
  const hidden = $derived<readonly Page[]>(noAi(data.settings) ? AI_PAGES : []);
  const top = $derived(topOf(ui.page));
  const group = $derived(GROUPS.find(g => g.id === top)!);
  const blocks = $derived(BLOCKS[top].filter(b => !hidden.includes(b.page)));
  /** Birden çok bölümü olan üst sayfada başta küçük bölüm kısayolları (tıkla → o bölüme kaydır). */
  const chips = $derived(blocks.filter(b => !b.part).map(b => PAGES.find(p => p.id === b.page)!));

  $effect(() => applyTheme(data.settings.appearance.theme, data.settings.appearance.surface, data.settings.appearance.layout, data.settings.appearance.pixelTone));

  let main: HTMLElement | undefined = $state();
  // Üst sayfanın ilk bölümü istendiyse başa, değilse o bölüme kaydırır (aramadan gelindiyse flash ayrıca kaydırır).
  $effect(() => {
    const page = ui.page;
    void tick().then(() => {
      const el = main?.querySelector<HTMLElement>(`[data-block="${page}"]`);
      if (!el || el === main?.querySelector('[data-block]')) main?.scrollTo({ top: 0 });
      else el.scrollIntoView({ block: 'start' });
    });
  });

  // Uzun açıklamalar iki satırda kesilir (settings.css); tamamı fareyle üzerine gelince ipucu olarak görünür.
  $effect(() => {
    void top;
    void blocks.length;
    void tick().then(() => {
      for (const el of main?.querySelectorAll<HTMLElement>('.row .tx small') ?? []) {
        if (!el.title && el.scrollHeight > el.clientHeight + 1) el.title = el.textContent?.trim() ?? '';
      }
    });
  });

  // Aramadan gelindi: sayfa çizildikten sonra ayarı bulup ortaya kaydırır ve kısa süre vurgular (yalnız opacity).
  let lastReveal = 0;
  $effect(() => {
    const { title, tick: n } = reveal;
    void ui.page;
    if (!title || n === lastReveal) return;
    lastReveal = n;
    void tick().then(() => requestAnimationFrame(() => flash(title)));
  });

  function flash(title: string): void {
    const want = fold(title);
    const label = [...(main?.querySelectorAll<HTMLElement>('.tx b, .name b, .group > h3') ?? [])].find(el => fold(el.textContent ?? '') === want);
    const target = label?.closest<HTMLElement>('.row, .theme, .group') ?? null;
    if (!target) return;
    // "Gelişmiş" altında kapalı duran ayar aranınca katlama açılır.
    const fold_ = target.closest('details');
    if (fold_) fold_.open = true;
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    target.scrollIntoView({ block: 'center', behavior: calm ? 'auto' : 'smooth' });
    target.classList.remove('hit');
    void target.offsetWidth;
    target.classList.add('hit');
    target.addEventListener('animationend', () => target.classList.remove('hit'), { once: true });
  }

  onMount(() => {
    void loadSettings();
    void loadAutostart();
    void refreshConnections();
    const stops = [
      watchSettings(),
      watchAgents(),
      on<Autostart>('autostart://changed', a => (ui.autostart = a)),
      // Arama çubuğundan (F6) bir sayfa istendi; pencere zaten açıktı.
      on<string>('settings://goto', p => {
        const page = PAGES.find(x => x.id === p);
        if (page) go(page.id);
      }),
    ];
    return () => stops.forEach(stop => stop());
  });
</script>

<div class="shell">
  <nav class="side" aria-label="Ayarlar bölümleri">
    <div class="brand">
      <Zody mood="idle" size={34} alive interactive />
      <span><b>Zodyvel</b><small>Denetim Merkezi</small></span>
    </div>
    {#each GROUPS as g (g.id)}
      <button class="nav" class:on={top === g.id} aria-current={top === g.id ? 'page' : undefined} onclick={() => go(g.pages[0]!)}>
        <Icon name={g.icon} />
        {g.title}
        {#if badges[g.id]}<span class="badge" title="Bakman gereken {badges[g.id]} şey var">{badges[g.id]}</span>{/if}
      </button>
    {/each}
    <span class="grow"></span>
    <p class="foot" class:bad={ui.failed}>
      {ui.failed ? 'Ayarlar kaydedilemedi.' : ui.saving ? 'Kaydediliyor…' : 'Değişiklikler hemen uygulanır.'}
    </p>
  </nav>

  <div class="col">
  <header class="top"><Search /></header>
  <main bind:this={main}>
    {#if blocks.length > 1}
      <header class="top-head">
        <h1>{group.title}</h1>
        {#if group.note}<p>{group.note}</p>{/if}
        {#if chips.length > 1}
          <nav class="chips" aria-label="{group.title} bölümleri">
            {#each chips as c (c.id)}
              <button class="chip" class:on={ui.page === c.id} onclick={() => go(c.id)}>{c.name}</button>
            {/each}
          </nav>
        {/if}
      </header>
    {/if}
    {#each blocks as b (b.page + (b.part ?? ''))}
      <div class="blk" class:solo={blocks.length === 1} class:part={!!b.part} class:same={!b.part && PAGES.find(p => p.id === b.page)?.name === group.title} data-block={b.part ? undefined : b.page}>
        {#if b.part}
          <Features part={b.part} />
        {:else if b.page === 'genel'}
          <Overview />
        {:else if b.page === 'gorunum'}
          <Appearance />
        {:else if b.page === 'ada'}
          <IslandPage />
        {:else if b.page === 'moduller'}
          <Modules />
        {:else if b.page === 'kaynaklar'}
          <Sources />
        {:else if b.page === 'zody'}
          <ZodyAssistant />
        {:else if b.page === 'isler'}
          <Jobs />
        {:else if b.page === 'bildirim'}
          <Notifications />
        {:else if b.page === 'baglanti'}
          <Connections />
        {:else if b.page === 'kisayol'}
          <Shortcuts />
        {:else if b.page === 'widget'}
          <Widgets />
        {:else if b.page === 'dock'}
          <Dock />
        {:else if b.page === 'baslat'}
          <StartMenu />
        {:else if b.page === 'cember'}
          <RingMenu />
        {:else if b.page === 'baslangic'}
          <Startup />
        {:else if b.page === 'hakkinda'}
          <About />
        {/if}
      </div>
    {/each}
  </main>
  </div>
</div>

<style>
  .shell {
    height: 100vh;
    display: flex;
  }
  .side {
    width: 214px;
    flex: none;
    padding: 16px 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 8%, var(--bg)), var(--bg) 45%);
    border-right: 1px solid var(--line);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 2px 8px 16px;
  }
  .brand b {
    display: block;
    font-size: var(--fs-15);
  }
  .brand small {
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .nav {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border-radius: 10px;
    color: var(--text-2);
    text-align: left;
    transition:
      background var(--t-fast),
      color var(--t-fast);
  }
  .nav:hover {
    background: var(--surface);
    color: var(--text);
  }
  .nav.on {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--text);
  }
  .nav.on::before {
    content: '';
    position: absolute;
    left: -10px;
    top: 8px;
    bottom: 8px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--accent);
  }
  .nav.on :global(svg) {
    color: var(--accent);
  }
  .badge {
    margin-left: auto;
    min-width: 18px;
    text-align: center;
    font-size: var(--fs-10);
    font-weight: 700;
    color: var(--on-amber);
    background: var(--amber);
    border-radius: 9px;
    padding: 1px 5px;
  }
  /* Üst sayfa başlığı ve bölüm kısayolları. Bölümlerin kendi başlıkları (page-head) küçük bölüm başlığına iner. */
  .top-head h1 {
    margin: 0 0 4px;
    font-size: 22px;
    font-weight: 650;
  }
  .top-head p {
    margin: 0 0 12px;
    color: var(--text-2);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 18px;
  }
  .chip {
    padding: 4px 11px;
    border-radius: 999px;
    border: 1px solid var(--line);
    color: var(--text-2);
    font-size: var(--fs-12);
    transition:
      background var(--t-fast),
      color var(--t-fast);
  }
  .chip:hover {
    color: var(--text);
    background: var(--surface);
  }
  .chip.on {
    color: var(--text);
    border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  }
  .blk {
    scroll-margin-top: 8px;
  }
  .blk:not(.solo):not(.part) :global(.page-head) {
    padding-top: 6px;
  }
  .blk:not(.solo):not(.part) :global(.page-head h1) {
    font-size: var(--fs-15);
    margin-bottom: 2px;
  }
  .blk:not(.solo):not(.part) :global(.page-head p) {
    margin-bottom: 12px;
    font-size: var(--fs-12);
    color: var(--text-3);
  }
  .blk.same:not(.solo) :global(.page-head h1) {
    display: none;
  }
  .blk + .blk:not(.part) {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  .grow {
    flex: 1;
  }
  .foot {
    margin: 0;
    padding: 10px 10px 0;
    border-top: 1px solid var(--line);
    color: var(--text-3);
    font-size: var(--fs-11);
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
    padding: 14px 28px 10px;
  }
  main {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 8px 28px 28px;
  }
</style>
