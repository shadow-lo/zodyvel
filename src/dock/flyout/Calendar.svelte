<script module lang="ts">
  import { call, callOrThrow, inTauri } from '../../lib/ipc';
  import type { CalEvent } from '../../lib/types';
  import type { WeatherCard, WeatherReply } from './widgets';

  // Son hava ve planlar bellekte kalır: panel dolu ve doğru boyda açılır, yenisi gelince değişir. Bildirimler burada
  // tutulmaz (metinleri yalnız panel açıkken okunur).
  const last: { wx: WeatherCard | null; events: CalEvent[] } = { wx: null, events: [] };

  /** Panel gizli hazırlanırken: ilk tıklama hem veriyi hem Türkçe tarih biçimlerinin ilk yüklenmesini beklemesin. */
  export async function warm(agenda: boolean): Promise<void> {
    new Date().toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
    const [reply, day] = await Promise.all([
      call<WeatherReply>('weather_get', { refresh: false }),
      agenda ? call<{ events: CalEvent[] }>('today_snapshot') : undefined,
    ]);
    last.wx ??= reply?.card ?? null;
    if (day && last.events.length === 0) last.events = day.events;
  }
</script>

<script lang="ts">
  // Takvim paneli (D4): üstte bugünün tarihi, ay görünümü (pazartesiden), Ajanda açıksa "Sıradaki" kartı ve
  // seçili günün planları. Ajanda verisi yalnız okunur. Alttaki bağlantı Windows bildirim merkezini açar (Win+N).
  // Eskiz bölüm 4 ve 6 (design/dock-tepsi-widget.html): "Sıradaki"nin altında hava kartı (şehir seçili değilse ya da
  // veri yoksa gizli), planların altında Windows bildirimleri. Bildirimler yalnız panel açılınca okunur; bildirim metni
  // hiçbir yere yazılmaz.
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { isoDay, monthGrid, nextPlan, plansOn, untilText } from '../../lib/agenda';
  import { led } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import { WX_PIXELS } from '../../start/pixel-start';
  import Pix from './Pix.svelte';
  import WxIcon from './WxIcon.svelte';
  import { deg, hourIsDay, initial, nextHours, notifTime, tint, unreadIds, wxKind, wxWarm } from './widgets';
  import type { Access, Notif } from './widgets';

  let { agenda }: { agenda: boolean } = $props();
  const px = usePixel();

  // --- Hava (bölüm 4) ---
  let wx = $state<WeatherCard | null>(last.wx);
  const wxNow = $derived(wx ? wxKind(wx.weather.code, wx.weather.isDay) : null);
  const strip = $derived(wx ? nextHours(wx.weather.hourly, 4) : []);

  async function loadWeather() {
    // Önce önbellek (anında), 30 dk'dan eskiyse ya da yoksa yenileme.
    const cached = await call<WeatherReply>('weather_get', { refresh: false });
    if (!cached?.configured) {
      wx = last.wx = null;
      return;
    }
    if (cached.card) wx = last.wx = cached.card;
    if (cached.card && !cached.card.stale) return;
    const fresh = await call<WeatherReply>('weather_get', { refresh: true });
    if (fresh?.card) wx = last.wx = fresh.card;
  }

  // --- Bildirimler (bölüm 6) ---
  const SHOWN = 4;
  const SEEN_KEY = 'zodyvel.flyout.notifSeen';
  const TINTS = ['var(--blue)', 'var(--coral)', 'var(--teal)', 'var(--accent-soft)', 'var(--green)'];
  let access = $state<Access | null>(null);
  let notes = $state<Notif[]>([]);
  let unread = $state(new Set<number>());
  let appIcons = $state<Record<string, string | null>>({});
  let asking = $state(false);

  function seen(): number | null {
    try {
      const v = Number(localStorage.getItem(SEEN_KEY));
      return Number.isFinite(v) && v > 0 ? v : null;
    } catch {
      return null;
    }
  }
  function markSeen(list: Notif[], last: number | null) {
    const top = Math.max(last ?? 0, ...list.map(n => n.at), Date.now());
    try {
      localStorage.setItem(SEEN_KEY, String(top));
    } catch {
      // Depolama kapalıysa okunmamış noktası gösterilmez; önemli değil.
    }
  }
  async function loadNotes() {
    access = (await call<Access>('notifs_status')) ?? null;
    if (access !== 'allowed') return;
    const list = (await call<Notif[]>('notifs_list')) ?? [];
    const last = seen();
    unread = unreadIds(list, last);
    notes = list;
    markSeen(list, last);
    for (const aumid of new Set(list.slice(0, SHOWN).map(n => n.aumid))) {
      if (!aumid || aumid in appIcons) continue;
      appIcons[aumid] = null;
      void call<string | null>('notifs_icon', { aumid }).then(url => (appIcons[aumid] = url ?? null));
    }
  }
  async function askAccess() {
    asking = true;
    access = (await call<Access>('notifs_request_access')) ?? access;
    asking = false;
    if (access === 'allowed') void loadNotes();
  }
  function dismiss(n: Notif) {
    notes = notes.filter(x => x.id !== n.id);
    void call('notifs_remove', { id: n.id });
    // Gizli kalanlardan biri görünür olduysa simgesi de gelsin.
    const next = notes[SHOWN - 1];
    if (next?.aumid && !(next.aumid in appIcons)) {
      appIcons[next.aumid] = null;
      void call<string | null>('notifs_icon', { aumid: next.aumid }).then(url => (appIcons[next.aumid] = url ?? null));
    }
  }
  async function clearAll() {
    notes = [];
    await call('notifs_clear');
    // Kaldırılamayan ya da bu arada gelen varsa yeniden görünür: liste Windows'takiyle aynı kalsın.
    void loadNotes();
  }
  // Açılamayan bildirim: nedeni kısa süre kendi satırında yazar.
  let failed = $state<{ id: number; why: string } | null>(null);
  let failTimer = 0;
  async function open(n: Notif) {
    if (!inTauri) return;
    try {
      await callOrThrow('notifs_open', { id: n.id });
    } catch (why) {
      failed = { id: n.id, why: String(why) };
      window.clearTimeout(failTimer);
      failTimer = window.setTimeout(() => (failed = null), 4000);
    }
  }
  // Kapanan satır: yalnız opacity ve transform (kural 2); altındakiler flip ile (transform) yukarı oturur.
  function leave(_node: Element) {
    return { duration: 180, css: (t: number) => `opacity: ${t}; transform: translateX(${(1 - t) * 24}px)` };
  }

  let now = $state(new Date());
  const todayIso = $derived(isoDay(now));
  let year = $state(new Date().getFullYear());
  let month = $state(new Date().getMonth());
  let selected = $state(isoDay(new Date()));
  let events = $state.raw<CalEvent[]>(last.events);

  const cells = $derived(monthGrid(year, month));
  const title = $derived(new Date(year, month, 1).toLocaleDateString('tr-TR', { month: 'long', year: 'numeric' }));
  const weekday = $derived(now.toLocaleDateString('tr-TR', { weekday: 'long' }));
  const dateText = $derived(now.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long', year: 'numeric' }));
  const busy = $derived(new Set(agenda ? cells.filter(d => plansOn(events, d).length > 0) : []));
  const plans = $derived(agenda ? plansOn(events, selected) : []);
  const next = $derived(agenda ? nextPlan(events, now, { horizon: 30, running: true }) : null);
  const selectedText = $derived(
    selected === todayIso
      ? 'Bugün'
      : new Date(`${selected}T12:00:00`).toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long' }),
  );
  const away = $derived(year !== now.getFullYear() || month !== now.getMonth() || selected !== todayIso);

  function shift(by: number) {
    const d = new Date(year, month + by, 1);
    year = d.getFullYear();
    month = d.getMonth();
  }
  function goToday() {
    year = now.getFullYear();
    month = now.getMonth();
    selected = todayIso;
  }

  onMount(() => {
    if (agenda) void call<{ events: CalEvent[] }>('today_snapshot').then(t => t && (events = last.events = t.events));
    void loadWeather();
    void loadNotes();
    // Panel açık kaldıkça geri sayım güncel kalsın.
    const timer = window.setInterval(() => (now = new Date()), 30_000);
    return () => {
      window.clearInterval(timer);
      window.clearTimeout(failTimer);
    };
  });
</script>

<header class="hero">
  <span class="wk">{weekday}</span>
  <b>{dateText}</b>
</header>

{#if next}
  <div class="next" style:--dot={next.event.color || 'var(--accent)'}>
    <span class="label">Sıradaki</span>
    <span class="what">{next.event.title}</span>
    <span class="when">{next.start === null ? 'Gün boyu' : next.event.time} · {untilText(next, now)}</span>
  </div>
{/if}

{#if wx && wxNow}
  <div class="wx" title={wx.stale ? 'Son veri (güncellenemedi)' : undefined}>
    <div class="wx-top">
      <span class="big" class:warm={wxWarm(wxNow)}><Pix name={WX_PIXELS[wxNow]} box={40}><WxIcon kind={wxNow} size={40} /></Pix></span>
      <span class="wx-meta">
        <b class="temp" {...led(!!px?.on, deg(wx.weather.temp), undefined, true)}>{deg(wx.weather.temp)}</b>
        <span class="city">{wx.city}</span>
        <span class="cond">{wx.weather.text}</span>
      </span>
      {#if wx.weather.todayMax != null || wx.weather.todayMin != null}
        <span class="hl"><b>Y {deg(wx.weather.todayMax)}</b><span>D {deg(wx.weather.todayMin)}</span></span>
      {/if}
    </div>
    {#if strip.length}
      <div class="strip">
        {#each strip as h (h.time)}
          {@const k = wxKind(h.code, hourIsDay(h.time))}
          <span class="hr"><small>{h.label}</small><span class:warm={wxWarm(k)}><Pix name={WX_PIXELS[k]}><WxIcon kind={k} /></Pix></span><b>{deg(h.temp)}</b></span>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<div class="month">
  <span class="mtitle">{title}</span>
  <span class="nav">
    {#if away}<button class="pill" onclick={goToday}>Bugün</button>{/if}
    <button aria-label="Önceki ay" onclick={() => shift(-1)}>
      <Pix name="left" box={16}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14.5 6l-6 6 6 6" /></svg></Pix>
    </button>
    <button aria-label="Sonraki ay" onclick={() => shift(1)}>
      <Pix name="right" box={16}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.5 6l6 6-6 6" /></svg></Pix>
    </button>
  </span>
</div>

<div class="grid" role="grid" aria-label={title}>
  {#each ['Pt', 'Sa', 'Ça', 'Pe', 'Cu', 'Ct', 'Pa'] as d, i (i)}
    <span class="wd">{d}</span>
  {/each}
  {#each cells as d (d)}
    <button
      class="day"
      class:out={Number(d.slice(5, 7)) - 1 !== month}
      class:now={d === todayIso}
      class:sel={d === selected}
      onclick={() => (selected = d)}
    >
      <span>{Number(d.slice(8))}</span>
      {#if busy.has(d)}<i></i>{/if}
    </button>
  {/each}
</div>

<section class="plans">
  <b>{selectedText}</b>
  {#if !agenda}
    <small>Planları görmek için Ajanda modülünü aç.</small>
  {:else if plans.length === 0}
    <small>Plan yok.</small>
  {:else}
    {#each plans.slice(0, 3) as p (p.id)}
      <span class="plan" style:--dot={p.color || 'var(--accent)'}>
        <em>{p.time ?? 'Gün boyu'}</em>{p.title}
      </span>
    {/each}
    {#if plans.length > 3}<small>+{plans.length - 3} plan daha</small>{/if}
  {/if}
</section>

{#if access === 'allowed' && notes.length > 0}
  <section class="notes">
    <div class="sec-h">
      <span>Bildirimler<span class="cnt">{notes.length}</span></span>
      <button onclick={clearAll}>Tümünü temizle</button>
    </div>
    {#each notes.slice(0, SHOWN) as n (n.id)}
      <div class="nt" class:new={unread.has(n.id)} out:leave animate:flip={{ duration: 200 }}>
        <button class="nt-open" onclick={() => void open(n)} title={n.app}>
          {#if appIcons[n.aumid]}
            <img class="ic" src={appIcons[n.aumid]} alt="" />
          {:else}
            <span class="ic letter" style:background={TINTS[tint(n.app || n.title)]}>{initial(n.app || n.title)}</span>
          {/if}
          <span class="ti">{n.title || n.app}</span>
          <span class="tx" role="status">{failed?.id === n.id ? failed.why : n.body || n.app}</span>
        </button>
        <span class="tm">{notifTime(n.at, now)}</span>
        <button class="x" aria-label="Bildirimi kapat" onclick={() => dismiss(n)}>
          <Pix name="x" box={12}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg></Pix>
        </button>
      </div>
    {/each}
    {#if notes.length > SHOWN}
      <button class="more" onclick={() => void call('dock_windows_calendar')}>+ {notes.length - SHOWN} bildirim daha</button>
    {/if}
  </section>
{:else if access === 'unspecified'}
  <section class="notes">
    <div class="ask">
      <span>Windows bildirimlerini burada gör.</span>
      <button disabled={asking} onclick={askAccess}>İzin ver</button>
    </div>
  </section>
{/if}

<button class="win" onclick={() => void call('dock_windows_calendar')}>
  Windows takvimi ve bildirimler
  <Pix name="right" box={16}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.5 6l6 6-6 6" /></svg></Pix>
</button>

<style>
  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .hero {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 2px 4px 12px;
  }
  .wk {
    font-size: 12px;
    color: var(--accent-soft);
    text-transform: capitalize;
    font-weight: 600;
  }
  .hero b {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .next {
    display: grid;
    grid-template-columns: 3px 1fr;
    column-gap: 10px;
    padding: 9px 12px 9px 10px;
    margin-bottom: 12px;
    border-radius: 12px;
    background: var(--wa-6);
    border: 1px solid var(--line);
  }
  .next::before {
    content: '';
    grid-row: 1 / 4;
    border-radius: 2px;
    background: var(--dot);
  }
  .label {
    font-size: 11px;
    color: var(--text-3);
  }
  .what {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .when {
    font-size: 12px;
    color: var(--text-2);
  }
  .month {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2px 4px 4px;
  }
  .mtitle {
    font-weight: 600;
    text-transform: capitalize;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .nav button {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
  }
  .nav .pill {
    width: auto;
    padding: 0 10px;
    font-size: 12px;
    color: var(--accent-soft);
  }
  .nav button:hover,
  .day:hover,
  .win:hover {
    background: var(--wa-8);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    row-gap: 2px;
  }
  .wd {
    text-align: center;
    font-size: 11px;
    color: var(--text-3);
    padding: 4px 0;
  }
  .day {
    position: relative;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    width: 30px;
    justify-self: center;
    font-variant-numeric: tabular-nums;
    transition: background var(--t-fast, 120ms);
  }
  .day.out {
    color: var(--text-3);
    opacity: 0.6;
  }
  .day.now {
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 700;
  }
  .day.sel:not(.now) {
    box-shadow: inset 0 0 0 1.5px var(--accent-soft);
  }
  .day i {
    position: absolute;
    left: 50%;
    bottom: 3px;
    width: 4px;
    height: 4px;
    margin-left: -2px;
    border-radius: 50%;
    background: var(--accent-soft);
  }
  .day.now i {
    background: var(--on-accent);
  }
  .plans {
    margin-top: 10px;
    padding: 10px 4px 0;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 5px;
    /* Panel içeriğe göre boylanır (fit.ts): doğal boyunda kalır. */
    flex: none;
  }
  .plans b {
    font-weight: 600;
    font-size: 12px;
    color: var(--text-2);
    text-transform: capitalize;
  }
  .plans small {
    color: var(--text-3);
  }
  .plan {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .plan em {
    flex: none;
    font-style: normal;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    padding: 1px 7px;
    border-radius: 6px;
    color: var(--text);
    background: color-mix(in srgb, var(--dot) 28%, transparent);
  }
  /* Hava kartı (eskiz bölüm 4): zemin ve kenar "Sıradaki" ile aynı, renkli çizgi yok. */
  .wx {
    margin-bottom: 12px;
    padding: 10px 11px;
    border-radius: 12px;
    background: var(--wa-6);
    border: 1px solid var(--line);
  }
  .wx-top {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .big {
    display: grid;
    color: var(--text-2);
  }
  .big :global(svg) {
    stroke-width: 1.5;
  }
  .warm {
    color: var(--warn);
  }
  .wx-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .temp {
    font-size: 28px;
    font-weight: 600;
    line-height: 1;
    font-variant-numeric: tabular-nums;
  }
  .city {
    margin-top: 3px;
    font-size: 12px;
    color: var(--text-3);
  }
  .city,
  .cond {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cond {
    font-size: 12px;
    color: var(--text-2);
  }
  .hl {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .hl b {
    color: var(--text);
    font-weight: 600;
  }
  .strip {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    margin-top: 9px;
    padding-top: 9px;
    border-top: 1px solid var(--line);
  }
  .hr {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    font-variant-numeric: tabular-nums;
  }
  .hr small {
    font-size: 11px;
    color: var(--text-3);
  }
  .hr span {
    display: grid;
    color: var(--text-2);
  }
  .hr span.warm {
    color: var(--warn);
  }
  .hr b {
    font-size: 12px;
    font-weight: 600;
  }
  /* Bildirimler (eskiz bölüm 6). */
  .notes {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .sec-h {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 2px 2px 2px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-3);
  }
  .cnt {
    font-weight: 400;
    margin-left: 6px;
  }
  .sec-h button,
  .ask button {
    font-size: 12px;
    color: var(--accent-soft);
    padding: 3px 8px;
    border-radius: 8px;
  }
  .nt {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    column-gap: 4px;
    padding: 0 6px 0 0;
    border-radius: 12px;
    background: var(--wa-6);
    border: 1px solid var(--line);
  }
  .nt.new::after {
    content: '';
    position: absolute;
    left: -3px;
    top: 50%;
    width: 6px;
    height: 6px;
    margin-top: -3px;
    border-radius: 50%;
    background: var(--red);
  }
  .nt-open {
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr);
    column-gap: 10px;
    align-items: center;
    padding: 8px 0 8px 10px;
    text-align: left;
    min-width: 0;
    border-radius: 12px 0 0 12px;
  }
  .ic {
    grid-row: 1 / 3;
    width: 24px;
    height: 24px;
    border-radius: 7px;
  }
  img.ic {
    object-fit: contain;
  }
  .letter {
    display: grid;
    place-items: center;
    font-weight: 700;
    font-size: 12px;
    color: var(--island);
  }
  .ti,
  .tx {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ti {
    font-weight: 600;
    font-size: 12.5px;
  }
  .tx {
    font-size: 12px;
    color: var(--text-2);
  }
  .tm {
    font-size: 11px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .x {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    color: var(--text-3);
  }
  .x svg {
    width: 12px;
    height: 12px;
  }
  .x:hover {
    background: var(--wa-14);
    color: var(--text);
  }
  .nt-open:hover,
  .sec-h button:hover,
  .ask button:not(:disabled):hover,
  .more:hover {
    background: var(--wa-8);
  }
  .more {
    align-self: center;
    font-size: 12px;
    color: var(--text-3);
    padding: 4px 10px;
    border-radius: 8px;
  }
  .ask {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 8px 8px 10px;
    border-radius: 12px;
    background: var(--wa-6);
    border: 1px solid var(--line);
    font-size: 12px;
    color: var(--text-2);
  }
  .ask button:disabled {
    opacity: 0.5;
  }
  .win {
    margin-top: 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 9px 10px;
    border-radius: 10px;
    color: var(--text-2);
    font-size: 12px;
  }
</style>
