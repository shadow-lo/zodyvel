<script module lang="ts">
  // Kayan işaretin son yeri (px, simge sırasının solundan). Ekran her sekmede yeniden kurulur; yeni çubuk buradan
  // kayarak başlar. Düz değişken: okumak/yazmak yeniden çizim tetiklemez.
  let lastX: number | null = null;
  /** Piksel teması: en son gösterilen sekme; değişince yeni sekmenin çevresinde kareler sıçrar (pixel-pop.ts). */
  let lastTab: string | null = null;
</script>

<script lang="ts">
  // T2 Sekmeler teması üst çubuğu (design/tema-sekmeler.html §1; A yönü design/sekmeler-v2.html, 22.12.2026):
  // tek sıra; seçili sekme adını yazar, diğerlerinin adı üzerine gelince hemen altında çıkar. İlk simge Zody'nin yüzü
  // (AI Yöneticisi) ve yanında oturum başına bir nokta (durum renginde, en acil solda). Sıra Ayarlar › Modüller'den
  // (lib/tabbar.ts). Seçili sekmenin zemini kayan işarettir, yalnız transform canlanır. Simgeler sığmazsa önce aralar
  // daralır, sonra en sağda "…" listesi açılır. Sağda sabit uygulamalar, ince ayraçtan sonra Ara ve Ayarlar.
  // Tekerlek ve ← → sırayla geçer (oncycle; router.cycle).
  import { onMount, tick, untrack } from 'svelte';
  import { barItems, currentItem, dotsRoom, fit, itemName, itemTitle, NAME_ROOM, pinCount, type BarItem } from '../../lib/tabbar';
  import { sessionDots } from '../../lib/cockpit';
  import type { AppShortcut } from '../../lib/types';
  import BarApps from './BarApps.svelte';
  import BarPrivacy from './BarPrivacy.svelte';
  import { privacyTone } from '../../lib/privacy.svelte';
  import { tabDef, type Tab } from '../../lib/tabs';
  import { wheelStep } from '../../lib/groups';
  import { data, openSettings, unfoldApprovals, type IslandContext } from '../../lib/store.svelte';
  import { hub, hubOn } from '../../lib/sources.svelte';
  import { bar, barSource } from '../bar';
  import { usePixel } from '../../lib/pixel-look';
  import { pixelPop } from '../pixel-pop';
  import TabIcon from './TabIcon.svelte';

  interface Props {
    ctx: IslandContext;
    tab: Tab;
    /** Simgeye dokununca: sekme ya da GitHub kaynağı (router.goSub). */
    onsub: (item: BarItem) => void;
    /** Arama çubuğu (F6); kapalıysa simge yok. */
    onsearch?: () => void;
    /** Sıradaki (1) ya da önceki (-1) simgeye geç. */
    oncycle?: (dir: 1 | -1) => void;
    /** Sabitlenen uygulamalar (Sabitlenenler sekmesindeki sırayla); sığmayanı o sekmede. */
    apps?: AppShortcut[];
    onlaunch: () => void;
    onmanage: () => void;
    /** Sade: çubuktaki sekmeler ve açık ekran; çubukta olmayan ekranın simgesi ve adı "…" yerinde yazar.
     *  `home`: ilk sekme şu an Ana sayfa (lib/sade.ts firstIsHome). */
    compact?: { bar: Tab[]; here: Tab | 'search'; home?: boolean };
    onmore?: () => void;
  }
  let { ctx, tab, onsub, onsearch, oncycle, apps = [], onlaunch, onmanage, compact, onmore }: Props = $props();

  const github = $derived(hubOn() && data.settings.features.sourceGithub);
  const items = $derived<BarItem[]>(compact ? compact.bar : barItems(data.settings.modules.order, ctx.tabs, github));
  const here = $derived<BarItem | 'search'>(compact?.here ?? currentItem(tab, barSource(tab)));
  /** Sade: açık ekran ızgaradan geldi (ya da ızgaranın kendisi). */
  const inMore = $derived(compact !== undefined && !items.includes(here as BarItem));

  /** AI sekmesindeki oturum noktaları. */
  const MAX_TAB_DOTS = 4;
  const dots = $derived(items.includes('ai') ? sessionDots(ctx.agents, 1, MAX_TAB_DOTS) : []);

  // Sığdırma: çubuğun genişliği ölçülür; seçili ad ve oturum noktalarının payı her sekmede ayrılır (geçişte simge
  // sayısı oynamasın). Kalan yere sabit uygulamalar, sekmelere de onlardan artan yer.
  let wide = $state(0);
  let room = $state(0);
  /** Simge sırasının gerçek genişliği: aralar ya da ad sonradan değişince işaret yeniden ölçülür. */
  let span = $state(0);
  const extra = $derived(NAME_ROOM + dotsRoom(dots.length));
  /** Sağdaki ayraç ve araç simgeleri (34 px'lik kutular) ile çubuğun kenar payları. */
  const tools = $derived(26 + 15 + 34 * (1 + (onsearch ? 1 : 0) + (ctx.folded.length ? 1 : 0)) + (privacyTone() ? 22 : 0));
  const pins = $derived(wide ? pinCount(apps.length, items.length, wide - tools - extra) : 0);
  const lay = $derived(compact ? { shown: items.length, more: false, gap: 4 } : fit(items.length, room ? room - extra : 9999));
  const shown = $derived(items.slice(0, lay.shown));
  const hidden = $derived(items.slice(lay.shown));

  // Isıtılan (görünmeyen) kopya belleğe yazmaz, tuş dinlemez.
  let nav = $state<HTMLElement>();
  let row = $state<HTMLElement>();
  let live = false;
  let ind = $state<number | null>(null);
  let indW = $state(32);
  let glide = $state(false);
  onMount(() => {
    live = !nav?.closest('[inert]');
    if (live && lastX !== null) ind = lastX;
  });
  // İşaret yeni yerine kayarken (180 ms) bir kez. Isıtılan kopyada ve Animasyon Az ya da Kapalı iken yok.
  const px = usePixel();
  onMount(() => {
    if (!live) return;
    const was = lastTab;
    lastTab = here;
    if (!px?.on || was === null || was === here || nav?.closest<HTMLElement>('.island')?.dataset.motion !== 'full') return;
    const timer = setTimeout(() => {
      const on = row?.querySelector<HTMLElement>('.ic.on');
      if (on) pixelPop(on);
    }, 170);
    return () => clearTimeout(timer);
  });
  // İşaret seçili düğmenin yerini ve genişliğini alır (seçili görünmüyorsa "…" düğmesinin); genişlik canlanmaz.
  $effect(() => {
    void [here, shown.length, lay.gap, dots.length, span];
    if (!room) return;
    let raf = 0;
    let dead = false;
    void tick().then(() => {
      if (dead) return;
      const on = row?.querySelector<HTMLElement>('.ic.on');
      if (!on) return void (ind = null);
      const next = on.offsetLeft;
      indW = on.offsetWidth;
      if (live) lastX = next;
      const was = untrack(() => ind);
      if (was === null || was === next) return void (ind = next);
      // İlk kare eski yerde çizilsin, sonra kayarak yeni yere.
      raf = requestAnimationFrame(() => (raf = requestAnimationFrame(() => ((glide = true), (ind = next)))));
    });
    return () => {
      dead = true;
      cancelAnimationFrame(raf);
    };
  });

  let menu = $state(false);
  function go(item: BarItem) {
    menu = false;
    if (item === here) return;
    if (compact) bar.dir = !inMore && items.indexOf(item) > items.indexOf(here as BarItem) ? 1 : -1;
    onsub(item);
  }
  function more() {
    if (here === 'more') return;
    bar.dir = inMore ? -1 : 1;
    onmore?.();
  }

  // Dikkat isteyen simge: küçük gri nokta; onay bekleyen AI'da sarı (durum rengi).
  const waiting = $derived(ctx.approvals.length > 0 || ctx.folded.length > 0);
  const busy = $derived<Partial<Record<BarItem, boolean>>>({
    agenda: Boolean(ctx.eventDue),
    mail: hub.list.some(s => s.id === 'mail' && s.status === 'ok' && s.badge > 0),
    github: hub.list.some(s => s.id === 'github' && s.status === 'ok' && s.urgency >= 2),
    meters: Boolean(ctx.timerDone?.meter),
    modes: Boolean(ctx.modeDone),
    shelf: data.shelfDrag !== null,
  });
  const atHome = (item: BarItem | 'search') => item === 'ai' && compact?.home === true;
  const title = (item: BarItem) => (atHome(item) ? 'Ana sayfa' : itemTitle(item, item === 'github' ? 'GitHub' : tabDef(item).title));
  const name = (item: BarItem) => (atHome(item) ? 'Ana sayfa' : itemName(item, title(item)));
  const moreName = $derived(here === 'search' ? 'Ara' : name(here));
  const label = (item: BarItem) =>
    title(item) + (item === 'ai' && dots.length ? `, ${ctx.agents.length} oturum` : '') + (item === 'ai' && waiting ? ', onay bekliyor' : busy[item] ? ', yeni' : '');

  let wheelAcc = 0;
  let wheelLock = 0;
  function onwheel(e: WheelEvent) {
    if (!oncycle) return;
    const now = performance.now();
    if (now < wheelLock) return;
    const s = wheelStep(wheelAcc, Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX);
    wheelAcc = s.acc;
    if (!s.dir) return;
    wheelLock = now + 320;
    oncycle(s.dir);
  }
  function onkeydown(e: KeyboardEvent) {
    if (!live || e.altKey || e.ctrlKey || e.metaKey || e.repeat) return;
    if (e.key === 'Escape' && menu) return void ((menu = false), e.stopPropagation());
    if (!oncycle || (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft')) return;
    const t = e.target as HTMLElement | null;
    if (t?.closest('input, textarea, select, [contenteditable], [role="slider"]')) return;
    e.preventDefault();
    oncycle(e.key === 'ArrowRight' ? 1 : -1);
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<nav class="tbar" class:small={compact} aria-label="Ada bölümleri" bind:this={nav} bind:clientWidth={wide} onwheel={oncycle ? onwheel : undefined}>
  <div class="row" bind:clientWidth={room}>
    <div class="items" style:--gap="{lay.gap}px" bind:this={row} bind:clientWidth={span}>
      {#if ind !== null}
        <span class="ind" class:glide style:width="{indW}px" style:transform="translateX({ind}px)" aria-hidden="true"></span>
      {/if}
      {#each shown as item (item)}
        {@const on = here === item}
        <button class="ic" class:on class:named={on} aria-pressed={on} aria-label={label(item)} onclick={() => go(item)}>
          <TabIcon name={atHome(item) ? 'home' : item} />
          {#if on}<span class="nm once">{name(item)}</span>{/if}
          {#if item === 'ai' && dots.length}
            <span class="ss" aria-hidden="true">{#each dots as c, i (i)}<i style:--d={c}></i>{/each}</span>
          {:else if item === 'ai' && waiting}
            <span class="dot wait"></span>
          {:else if busy[item]}
            <span class="dot"></span>
          {/if}
          {#if !on}<span class="tip" aria-hidden="true">{title(item)}</span>{/if}
        </button>
      {/each}
      {#if compact}
        <button class="ic" class:on={inMore} class:named={inMore} aria-pressed={here === 'more'} aria-label={inMore && here !== 'more' ? `${moreName}, diğer sekmelere dön` : 'Diğer sekmeler'} onclick={more}>
          <TabIcon name={inMore ? here : 'more'} />
          {#if inMore}<span class="nm once">{moreName}</span>{:else}<span class="tip" aria-hidden="true">Diğer sekmeler</span>{/if}
        </button>
      {/if}
      {#if lay.more}
        <button class="ic" class:on={hidden.includes(here as BarItem)} title="Diğer sekmeler" aria-label="Diğer sekmeler" aria-expanded={menu} onclick={() => (menu = !menu)}>
          <TabIcon name="more" />
          {#if hidden.some(i => busy[i] || (i === 'ai' && waiting))}<span class="dot" aria-label="yeni"></span>{/if}
        </button>
      {/if}
    </div>
  </div>
  {#if pins}<BarApps {apps} {onlaunch} {onmanage} max={pins} />{/if}
  {#if !compact || ctx.folded.length}<span class="sep" aria-hidden="true"></span>{/if}
  {#if ctx.folded.length}
    <button class="ic" title="Katlanan onay kartını geri aç ({ctx.folded.length})" aria-label="Katlanan onay kartını geri aç" onclick={() => (unfoldApprovals(), onsub('ai'))}>
      <TabIcon name="ai" /><span class="dot wait"></span>
    </button>
  {/if}
  <BarPrivacy />
  {#if onsearch}
    <button class="ic" title="Ara" aria-label="Ara" onclick={onsearch}><TabIcon name="search" /></button>
  {/if}
  {#if !compact}<button class="ic" title="Ayarlar" aria-label="Ayarlar" onclick={openSettings}><TabIcon name="settings" /></button>{/if}
  {#if menu && hidden.length}
    <div class="menu" role="menu">
      {#each hidden as item (item)}
        <button class="mi" class:on={here === item} role="menuitem" onclick={() => go(item)}>
          <TabIcon name={item} /><span>{title(item)}</span>
          {#if item === 'ai' && waiting}<span class="dot wait in"></span>{:else if busy[item]}<span class="dot in"></span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</nav>

<style>
  /* 36 px çubuk + 10 px nefes payı (levels.ts FLAT_GAP): simgeler üstte 2 px boşlukla durur, cam kapsül
     (4 px gölge halkası) çubuğun içinde kalır ve altındaki kartlara binmez. */
  .tbar {
    position: relative;
    /* İpucu ve "…" listesi alttaki ekranın üstünde kalır. */
    z-index: 3;
    height: 46px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 12px 8px 14px;
  }
  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    justify-content: center;
  }
  .items {
    position: relative;
    display: flex;
    gap: var(--gap);
  }
  .ic {
    position: relative;
    min-width: 32px;
    height: 32px;
    padding: 0 7px;
    flex: none;
    border-radius: 9px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--text-3);
    white-space: nowrap;
  }
  .named {
    padding: 0 11px 0 9px;
  }
  .nm {
    font-size: var(--fs-13);
    font-weight: 600;
    animation: name 160ms var(--ease) 60ms both;
  }
  /* Sade'nin 420 px çubuğu: uzun ad (Almanca, Rusça) kısalır, simge düşmez. */
  .small .items {
    min-width: 0;
  }
  .small .named {
    flex: 0 1 auto;
  }
  .small .nm {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @keyframes name {
    from {
      opacity: 0;
    }
  }
  :global(.reduce-motion) .nm {
    animation: none;
  }
  .ss {
    display: flex;
    gap: 3px;
  }
  .ss i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--d);
  }
  /* Sekmenin adı: fare gelince ya da klavyeyle odaklanınca hemen, düğmenin altında. */
  .tip {
    position: absolute;
    top: 36px;
    left: 50%;
    transform: translateX(-50%);
    padding: 3px 8px;
    border-radius: 7px;
    background: color-mix(in srgb, var(--island), #fff 14%);
    color: var(--text);
    font-size: var(--fs-11-5);
    font-weight: 500;
    opacity: 0;
    pointer-events: none;
  }
  .ic:hover .tip,
  .ic:focus-visible .tip {
    opacity: 1;
  }
  .ic:hover {
    color: var(--text-2);
  }
  .ic.on {
    color: var(--text);
  }
  .ic:focus-visible {
    outline: 1.5px solid var(--wa-20, var(--line-strong));
    outline-offset: -1.5px;
  }
  /* Kayan işaret: seçili simgenin zemini; yalnız transform canlanır (Hareket ayarı süreyi sıfırlar). */
  .ind {
    position: absolute;
    left: 0;
    top: 0;
    height: 32px;
    border-radius: 9px;
    background: var(--wa-9);
    pointer-events: none;
  }
  .ind.glide {
    transition: transform 180ms var(--ease);
  }
  :global(.reduce-motion) .ind.glide {
    transition: none;
  }
  .dot {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-2);
    box-shadow: 0 0 0 1.5px var(--island);
  }
  .dot.wait {
    background: var(--st-approval);
  }
  .dot.in {
    position: static;
    margin-left: auto;
    box-shadow: none;
  }
  .sep {
    width: 1px;
    height: 16px;
    margin: 0 6px;
    background: var(--line-strong);
    flex: none;
  }
  .menu {
    position: absolute;
    z-index: 4;
    top: 40px;
    right: 90px;
    min-width: 190px;
    padding: 5px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--island), #fff 6%);
    box-shadow:
      0 0 0 1px var(--wa-8),
      0 10px 24px var(--ka-35, rgb(0 0 0 / 0.35));
    display: flex;
    flex-direction: column;
  }
  .mi {
    height: 32px;
    padding: 0 10px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-2);
    font-size: var(--fs-13);
    text-align: left;
  }
  .mi:hover,
  .mi.on {
    color: var(--text);
    background: var(--wa-8);
  }
  /* Ada camı: ipucu koyu ve opak (arkasındaki yazı karışmasın). */
  :global(.island.glass) .tip,
  :global(.island.glass) .menu {
    background: rgb(43 45 56);
  }
  :global(.island.glass) .tbar :global(.app) {
    background: rgb(255 255 255 / 0.07);
  }
  :global(.island.glass) .tbar :global(.app:hover) {
    background: rgb(255 255 255 / 0.14);
  }
  /* Ada camı (Sekmeler teması): simge sırası ince bir cam kapsülde, seçili simgenin altında buzlu hap. Yalnız
     gölge ve renk: yerleşim değişmez, kayan işaretin hesabı aynı kalır. */
  :global(.island.glass) .items {
    border-radius: 9px;
    box-shadow:
      0 0 0 3px rgb(255 255 255 / 0.045),
      0 0 0 4px rgb(255 255 255 / 0.07);
    background: rgb(255 255 255 / 0.045);
  }
  :global(.island.glass) .ind {
    background: rgb(255 255 255 / 0.14);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 0.2),
      0 2px 8px rgb(0 0 0 / 0.25);
  }
  :global(.island.glass) .dot {
    box-shadow: 0 0 0 1.5px rgb(0 0 0 / 0.45);
  }
</style>
