<script lang="ts">
  // Üst çubuk, Sade B Ü1 "iki kat" (Kullanıcı seçimi 30.11.2026; design/sade-B-ust-cubuk-karsilama.html): üst satırda
  // solda yalnız gruplar (Zody · AI · Medya · Gün · Araçlar), sağda uygulama kısayolları (en çok 4, tek tık) ve
  // dişli. Alt sayfalar yalnız ayrıntıda, ikinci ince satırda (levels.ts barFor); mini adada alt sayfa yok, gruba
  // dokunmak ayrıntıyı açar. Ses düğmesi kalktı (Medya'da var). Renk yok: seçili grup beyaz yazı
  // (ayrıntıda hafif zemin), dikkat isteyen grup küçük gri nokta. Sekme kimlikleri değişmedi (lib/tabs.ts).
  //
  // Z5 (design/zody-tema.html "Üst bar"): Zody ve Saat'te Zody · AI · Yapılacaklar · Medya · Gün · Araçlar; seçili
  // grubun altında kayan hap gösterge (yalnız transform; konumu bar.ts ile bir sonraki ekrana taşınır, çubuk her
  // sekmede yeniden kurulsa da gösterge eski yerinden kayar). Tekerlek ve ← → sırayla geçer (oncycle).
  import { onMount, untrack } from 'svelte';
  import { entryOf, locate, subsOf, subTitle, visibleGroups, wheelStep, type GroupId, type Sub } from '../../lib/groups';
  import type { Tab } from '../../lib/tabs';
  import type { AppShortcut } from '../../lib/types';
  import { data, openSettings, unfoldApprovals, type IslandContext } from '../../lib/store.svelte';
  import { hub } from '../../lib/sources.svelte';
  import { away } from '../../lib/cockpit.svelte';
  import { bar, barReach, IND_BASE } from '../bar';
  import { WINDOW } from '../levels';
  import BarApps from './BarApps.svelte';
  import BarPrivacy from './BarPrivacy.svelte';

  interface Props {
    ctx: IslandContext;
    tab: Tab;
    /** AI ayrıntısında açık kaynak (GitHub ise Araçlar › GitHub seçili görünür). */
    source?: string | null;
    /** Alt sayfaya git: sekme, GitHub kaynağı ya da yazma sahnesi. */
    onsub: (sub: Sub) => void;
    /** Yazma sahnesi açılabilir mi (özellik açıksa). */
    canWrite?: boolean;
    /** Mini ada: alt satır yok; seçili gruba dokunmak da ayrıntıyı açar. */
    mini?: boolean;
    /** Ayrıntıda alt sayfa satırı (levels.ts barFor ile aynı karar: pencere boyu ona göre). */
    subrow?: boolean;
    /** Çubuğun sağındaki uygulama kısayolları (Uygulamalar sayfasında boş gelir). */
    apps?: AppShortcut[];
    onlaunch?: () => void;
    onmanage?: () => void;
    /** Z5: sıradaki (1) ya da önceki (-1) gruba geç. */
    oncycle?: (dir: 1 | -1) => void;
  }
  let { ctx, tab, source = null, onsub, canWrite = false, mini = false, subrow = false, apps = [], onlaunch = () => {}, onmanage = () => {}, oncycle }: Props = $props();

  const reach = $derived(barReach(ctx.tabs, canWrite));
  const here = $derived(locate(tab, source, reach.layout, mini));
  const groups = $derived(visibleGroups(reach));
  const subs = $derived(subsOf(here.group, reach));
  $effect(() => {
    if (here.sub !== 'write') bar.last[here.group] = here.sub;
  });

  function go(group: GroupId) {
    // Z5: ilk açılan alandayken Zody'ye dokunmak sohbeti açar (Zody'nin "ayrıntısı").
    if (group === here.group && here.sub === 'home') {
      if (subsOf('zody', reach).includes('zody')) onsub('zody');
      return;
    }
    const sub = entryOf(group, reach, bar.last[group] ?? null);
    // Aynı grupta zaten girişteyse bir şey yapma; Kokpit'te AI ayrıntısından Kokpit'e dokunmak ana ekrana döner.
    if (group === here.group && !mini && sub === here.sub) return;
    if (sub) {
      const from = groups.findIndex(g => g.id === here.group);
      const to = groups.findIndex(g => g.id === group);
      bar.dir = from < 0 || to === from ? 0 : to > from ? 1 : -1;
      onsub(sub);
    }
  }

  // ---- Z5 kayan gösterge (Z9'dan beri her temada) ----
  let nav = $state<HTMLElement>();
  const btns: Partial<Record<GroupId, HTMLButtonElement>> = {};
  // Isıtılan (görünmeyen) kopya belleğe yazmaz, tuş dinlemez.
  let live = false;
  let ind = $state<{ x: number; w: number } | null>(null);
  let glide = $state(false);

  function measure(): { x: number; w: number } | null {
    const el = btns[here.group];
    // offsetLeft/Width düzen ölçüsüdür: açılış animasyonunun scale'i yanıltmaz.
    return el && el.offsetWidth ? { x: el.offsetLeft, w: el.offsetWidth } : null;
  }
  // Ekran pencerede ortalı (mini 620, ayrıntı 720 px): bellekte pencereye göre yer tutulur ki mini → ayrıntı
  // geçişinde gösterge çubuğun kaydığı kadar doğru yerden başlasın.
  const shift = () => (WINDOW.w - (nav?.offsetWidth ?? WINDOW.w)) / 2;
  const remember = (p: { x: number; w: number }) => (bar.ind = { x: p.x + shift(), w: p.w });

  onMount(() => {
    live = !nav?.closest('[inert]');
    if (live && bar.ind) ind = { x: bar.ind.x - shift(), w: bar.ind.w };
  });

  $effect(() => {
    void here.group;
    void groups.length;
    const el = btns[here.group];
    if (!el) return;
    let raf = 0;
    const same = (a: { x: number; w: number } | null, b: { x: number; w: number }) => !!a && a.x === b.x && a.w === b.w;
    untrack(() => {
      const next = measure();
      if (!next) return;
      if (live) remember(next);
      if (!ind) ind = next;
      else if (!same(ind, next))
        // İlk kare eski yerde çizilsin, sonra kayarak yeni yere (iki kare bekleme: geçiş başlangıcı kesin boyansın).
        raf = requestAnimationFrame(() => (raf = requestAnimationFrame(() => ((glide = true), (ind = next)))));
    });
    // Sayaç değişip sekme genişleyince gösterge uyar (yalnız seçili sekme izlenir).
    let first = true;
    const ro = new ResizeObserver(() => {
      // İlk bildirim gözlem başlarken gelir: kayma sürerken göstergeyi yerine atlatmasın.
      if (first) return void (first = false);
      const next = measure();
      if (next && ind && !same(ind, next)) {
        ind = next;
        if (live) remember(next);
      }
    });
    ro.observe(el);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  });

  // ---- Z5 sırayla geçiş: tekerlek (çubuğun üstünde) ve ← → (ada odaktayken, yazı kutusu dışında) ----
  let wheelAcc = 0;
  let wheelLock = 0;
  function onwheel(e: WheelEvent) {
    if (!oncycle) return;
    const now = performance.now();
    if (now < wheelLock) return;
    const step = wheelStep(wheelAcc, Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX);
    wheelAcc = step.acc;
    if (!step.dir) return;
    // Bir adımda tek sekme: ada yeni boya açılırken gelen tekerlek artığı ikinci adımı atlatmasın.
    wheelLock = now + 320;
    oncycle(step.dir);
  }
  function onkeydown(e: KeyboardEvent) {
    if (!live || !oncycle || e.altKey || e.ctrlKey || e.metaKey || e.repeat) return;
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
    const t = e.target as HTMLElement | null;
    if (t?.closest('input, textarea, select, [contenteditable], [role="slider"]')) return;
    e.preventDefault();
    oncycle(e.key === 'ArrowRight' ? 1 : -1);
  }

  // Yapılacaklar: açık iş sayısı (Bugün'deki listeyle aynı kaynak).
  const todoLeft = $derived(ctx.today?.todos.filter(t => !t.done).length ?? 0);

  // Dikkat isteyen alt sayfa: grup adında küçük gri nokta (renk yalnız durum sahnesinde).
  const busy = $derived<Partial<Record<Sub, boolean>>>({
    ai: ctx.approvals.length > 0 || ctx.folded.length > 0,
    agenda: Boolean(ctx.eventDue),
    mail: hub.list.some(s => s.id === 'mail' && s.status === 'ok' && s.badge > 0),
    github: hub.list.some(s => s.id === 'github' && s.status === 'ok' && s.urgency >= 2),
    meters: Boolean(ctx.timerDone?.meter),
    modes: Boolean(ctx.modeDone),
    shelf: data.shelfDrag !== null,
  });
  const groupBusy = (g: GroupId) => subsOf(g, reach).some(s => busy[s]);
  // Gelenler (K4): okunmamış sayısı adın yanında (haptaki rozetle aynı kaynak). Yalnız sekme varken okunur.
  const unread = $derived(ctx.tabs.includes('inbox') ? away() : 0);
</script>

<svelte:window {onkeydown} />

<nav class="bar" class:detail={!mini} aria-label="Ada bölümleri" bind:this={nav}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="top" onwheel={oncycle ? onwheel : undefined}>
    {#if ind}
      <span class="ind" class:glide style:transform="translateX({ind.x}px) scaleX({ind.w / IND_BASE})" aria-hidden="true"></span>
    {/if}
    {#each groups as g (g.id)}
      <button class="grp" class:on={here.group === g.id} aria-pressed={here.group === g.id} title={g.title} onclick={() => go(g.id)} bind:this={btns[g.id]}>
        {#if g.id === 'zody'}
          <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3.5" y="5" width="17" height="14" rx="4.2" /><path class="eye" d="M9.4 10.4v3.2M14.6 10.4v3.2" /></svg>
        {/if}
        <span class="name">{g.title}</span>
        {#if g.id === 'inbox' && unread}<span class="cnt" aria-label="{unread} okunmamış">{unread}</span>{:else if g.id === 'todo' && todoLeft}<span class="cnt soft" aria-label="{todoLeft} açık iş">{todoLeft}</span>{:else if groupBusy(g.id)}<span class="dot" aria-label="yeni"></span>{/if}
      </button>
    {/each}
    <span class="sp"></span>
    <!-- "Sonra ⌄" ile katlanan kartlar: istek beklemeye devam eder, buradan geri açılır. -->
    {#if ctx.folded.length}
      <button class="fold" onclick={() => (unfoldApprovals(), onsub('ai'))} title="Katlanan onay kartını geri aç">{ctx.folded.length} onay bekliyor</button>
    {/if}
    {#if apps.length > 0}
      <BarApps {apps} {onlaunch} {onmanage} />
      <span class="sep" aria-hidden="true"></span>
    {/if}
    <BarPrivacy />
    <button class="ico" title="Ayarlar" aria-label="Ayarlar" onclick={openSettings}>
      <svg viewBox="0 0 24 24" aria-hidden="true"
        ><circle cx="12" cy="12" r="3" /><path
          d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"
        /></svg
      >
    </button>
  </div>
  {#if subrow}
    <div class="subrow">
      {#each subs as s (s)}
        <button class="sub" class:on={here.sub === s} aria-pressed={here.sub === s} onclick={() => here.sub !== s && onsub(s)}>{subTitle(s)}</button>
      {/each}
    </div>
  {/if}
</nav>

<style>
  .top {
    position: relative;
    /* Mikrofon/kamera kartı alttaki ekranın üstünde kalır. */
    z-index: 3;
    height: 36px;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 12px 0 14px;
    white-space: nowrap;
  }
  .grp,
  .sub {
    position: relative;
    height: 26px;
    border-radius: 8px;
    color: var(--text-3);
    display: inline-flex;
    align-items: center;
  }
  .grp {
    padding: 0 8px;
    gap: 6px;
    font-size: var(--fs-13);
    font-weight: 600;
  }
  /* Uzun dillerde grup adları kısalır, sağdaki uygulamalar ve Ayarlar yerinde kalır. Seçili grup tam yazılır. */
  :global(html:not([lang='tr'])) .grp:not(.on) {
    flex: 0 1 auto;
    min-width: 30px;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grp svg,
  .grp .cnt {
    flex: none;
  }
  .grp:hover,
  .sub:hover {
    color: var(--text-2);
  }
  .grp.on {
    color: var(--text);
  }
  /* Z5 kayan gösterge: tek hap, seçili grubun altında; yalnız transform canlanır (Hareket ayarı .reduce-motion
     ile süreyi sıfırlar). Genişlik IND_BASE (72 px) tabanından scaleX ile. */
  .ind {
    position: absolute;
    left: 0;
    top: 5px;
    width: 72px;
    height: 26px;
    border-radius: 8px;
    background: var(--wa-9);
    transform-origin: 0 50%;
    pointer-events: none;
  }
  .ind.glide {
    transition: transform 420ms var(--spring);
  }
  .cnt.soft {
    color: var(--text);
    background: var(--wa-12);
  }
  .grp svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
  .grp .eye {
    stroke-width: 2.4;
  }
  /* Alt sayfa satırı: 28 px, renksiz yazılar; seçili beyaz ve altında ince çizgi. */
  .subrow {
    height: 28px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 22px;
    white-space: nowrap;
    overflow: hidden;
  }
  .sub {
    height: 24px;
    font-size: var(--fs-12);
  }
  .sub.on {
    color: var(--text);
  }
  .sub.on::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 1px;
    height: 2px;
    border-radius: 2px;
    background: var(--text);
  }
  .sep {
    width: 1px;
    height: 16px;
    margin: 0 6px 0 8px;
    background: var(--line-strong);
    flex: none;
  }
  .cnt {
    margin-left: 5px;
    min-width: 15px;
    height: 15px;
    padding: 0 4px;
    border-radius: 8px;
    font: 600 10px/15px var(--num, inherit);
    text-align: center;
    color: var(--on-accent);
    background: var(--st-done);
    font-variant-numeric: tabular-nums;
  }
  .dot {
    position: absolute;
    top: 3px;
    right: 1px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--text-2);
  }
  .sp {
    flex: 1;
  }
  .ico {
    width: 30px;
    height: 28px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--text-3);
    flex: none;
  }
  .ico:hover {
    color: var(--text-2);
  }
  .ico svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .fold {
    margin-right: 8px;
    padding: 3px 10px;
    border-radius: 999px;
    font-size: var(--fs-11);
    color: var(--text);
    background: var(--wa-8);
    flex: none;
  }
</style>
