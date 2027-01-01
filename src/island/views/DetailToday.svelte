<script lang="ts">
  // Bugün ayrıntısı: solda kısa saat, ortada yapılacaklar, sağda bugünün planları. Zodymetreler sade B Faz 3'te
  // Gün › Zodymetre'ye taşındı (MetersView); saat kartı iki satırı kaplar.
  // Haftalık takvim Faz 5b'de Ajanda sekmesine taşındı (K3); burada yalnız bugünün planlarının kısa listesi kalır
  // (Ajanda modülü açıksa). Hava kartı yok, takvim yalnız Zodyvel içinde (K10).
  import { hm, isoDay, minuteOf, plansOn } from '../../lib/agenda';
  import { heldText, MAX_HELD } from '../../lib/notice';
  import { dayCounts, daySummary } from '../../lib/cockpit';
  import { cockpit } from '../../lib/cockpit.svelte';
  import { closeMorning, doneToday, doneYesterday, isMorning, morningClosed, morningNote } from '../../lib/morning';
  import { sourceState } from '../../lib/sources.svelte';
  import { data, type IslandContext } from '../../lib/store.svelte';
  import ClockCard from '../parts/ClockCard.svelte';
  import TodoList from '../parts/TodoList.svelte';
  import { todosOn } from '../../lib/types';

  let { ctx }: { ctx: IslandContext } = $props();

  const listOn = $derived(todosOn(data.settings.modules));
  const agendaOn = $derived(data.settings.modules.agenda);
  const plans = $derived(ctx.today && agendaOn ? plansOn(ctx.today.events, isoDay(new Date())) : []);
  const nowMin = new Date().getHours() * 60 + new Date().getMinutes();
  const time = (t: string | null) => (t === null ? 'Gün boyu' : hm(minuteOf(t) ?? 0));

  // Sabah notu (F4): bölüm açılırken 06:00–11:00 arasıysa ve bugün kapatılmadıysa bir kez kurulur.
  // Zamanlayıcı yok; bölüm açık kalırken saat 11'i geçse de kart kapatılana dek durur.
  const features = $derived(data.settings.features);
  let morningOff = $state(morningClosed());
  const showMorning = isMorning(new Date());
  const morning = $derived.by(() => {
    if (!features.morningNote || !showMorning || morningOff || !ctx.today) return null;
    const mail = features.sources && features.sourceMail ? sourceState('mail') : null;
    return morningNote({
      now: new Date(),
      events: agendaOn ? ctx.today.events : null,
      todos: listOn ? ctx.today.todos : null,
      unread: mail && mail.status === 'ok' ? mail.badge : null,
      battery: data.battery,
      doneYesterday: doneYesterday(),
    });
  });
  function dismiss() {
    closeMorning();
    morningOff = true;
  }

  // Sonuç bekler (F2): çentikte sırayla en çok MAX_HELD bekler; fazlası burada liste. İki düğme de yalnız
  // bildirimi kapatır (Zodyvel dosyalara dokunmaz).
  const extraHeld = $derived(features.resultHold ? data.held.slice(MAX_HELD) : []);
  const release = (key: string) => (data.held = data.held.filter(h => h.key !== key));

  // AI durum özeti (G6): bugün biten, onay bekleyen, çalışan. Kokpit temasında sayılar Kokpit'in selam satırıyla
  // aynı kaynaktan (Gelenler kaydı, dayCounts); diğer temalarda "bitti" günlük sayaçtan. Oturum listesi
  // değişince ve dakikalık tikte (gece yarısı dahil) yeniden okunur; yeni zamanlayıcı yok.
  const summary = $derived.by(() => {
    if (!data.settings.modules.agents) return '';
    void data.minute; // dakikalık tike bağlan (localStorage okuması izlenmez)
    const counts = dayCounts(cockpit.log, ctx.agents, ctx.approvals.length);
    if (data.settings.appearance.layout !== 'cockpit') counts.done = doneToday();
    return daySummary(counts);
  });
</script>

<div class="body" class:with-note={!!morning || extraHeld.length > 0 || !!summary}>
  {#if summary}<p class="ai-sum" aria-label="AI durum özeti">{summary}</p>{/if}
  {#if extraHeld.length}
    <section class="morning" aria-label="Bekleyen sonuçlar">
      <div class="mhead"><span class="k">Bekleyen sonuçlar · {extraHeld.length}</span></div>
      <ul class="held">
        {#each extraHeld as h (h.key)}
          {@const text = heldText(h)}
          <li>
            <span class="n" title={text.detail}>{text.short}</span>
            <button class="hb" onclick={() => release(h.key)} title="Yalnız bildirimi kapatır">Vazgeç</button>
            <button class="hb ok" onclick={() => release(h.key)} title="İşlendi say">Uygula</button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if morning}
    <section class="morning" aria-label="Sabah notu">
      <div class="mhead">
        <span class="k">Sabah notu</span>
        <button class="x" onclick={dismiss} aria-label="Sabah notunu bugün için kapat" title="Bugün için kapat">×</button>
      </div>
      <p class="big">{morning.headline}</p>
      {#if morning.lines.length}
        <ul class="mlines">
          {#each morning.lines as l (l.key)}
            <li><span>{l.label}</span><b title={l.value}>{l.value}</b></li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
  {#if ctx.today}
    <div class="grid" class:solo={!agendaOn} class:nolist={!listOn}>
      <div class="clock"><ClockCard big={!listOn} /></div>
      {#if listOn}<div class="todos"><TodoList todos={ctx.today.todos} /></div>{/if}
      {#if agendaOn}
        <section class="plans">
          <h4>Bugünün planı<small>{plans.length ? `${plans.length} plan` : 'boş'}</small></h4>
          <ul data-scroll>
            {#each plans as e (e.id)}
              {@const s = minuteOf(e.time)}
              <li style:--k={e.color || 'var(--accent)'} class:past={s !== null && s + (e.minutes || 0) <= nowMin}>
                <span class="t">{time(e.time)}</span><span class="n" title={e.title}>{e.title}</span>
              </li>
            {:else}
              <li class="rest">Ajanda'dan plan ekleyebilirsin.</li>
            {/each}
          </ul>
        </section>
      {/if}
    </div>
  {:else}
    <p class="none">Yükleniyor…</p>
  {/if}
</div>

<style>
  .body {
    height: calc(100% - var(--bar-h, 36px));
    padding: 0 10px 10px;
    display: flex;
    min-height: 0;
    overflow: hidden;
  }
  /* Üstte not/özet satırı varken kartlar ezilip birbirinin içine girmesin: kart ızgarası en az 172 px kalır,
     sığmazsa gövde kayar (ızgara kendi içinde sıkışmaz). */
  .body.with-note {
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .with-note .grid {
    flex: 1 0 172px;
  }
  .ai-sum {
    flex: none;
    margin: 0;
    padding: 0 4px;
    font-size: var(--fs-11);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .morning {
    flex: none;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 8px 12px 6px;
  }
  .mhead {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .k {
    font-size: var(--fs-11);
    color: var(--text-3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .x {
    border: 0;
    background: none;
    color: var(--text-3);
    font-size: 16px;
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
  }
  .x:hover {
    color: var(--text);
  }
  .big {
    margin: 2px 0 4px;
    font-size: var(--fs-14, 14px);
    font-weight: 650;
  }
  .mlines {
    display: grid;
    grid-template-columns: 1fr 1fr;
    flex: none;
    overflow: visible;
    gap: 0 16px;
  }
  .mlines li {
    justify-content: space-between;
    background: none;
    box-shadow: none;
    border-top: 1px solid var(--line);
    border-radius: 0;
    padding: 3px 0;
    color: var(--text-2);
  }
  .held {
    flex: none;
    max-height: 72px;
  }
  .held li {
    align-items: center;
    background: none;
    box-shadow: none;
    padding: 2px 0;
  }
  .held .n {
    flex: 1;
  }
  .hb {
    flex: none;
    font-size: var(--fs-11-5);
    padding: 2px 10px;
    border-radius: 8px;
    color: var(--text);
    background: var(--surface-2);
  }
  .hb.ok {
    background: var(--st-done, var(--green));
    color: var(--on-green);
    font-weight: 650;
  }
  .mlines b {
    color: var(--text);
    font-weight: 600;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grid {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) 230px;
    grid-template-rows: minmax(0, 1fr);
    gap: 8px;
    min-height: 0;
  }
  .grid > :global(*) {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .grid > div > :global(*) {
    flex: 1;
  }
  .clock {
    grid-column: 1;
    grid-row: 1;
  }
  .todos {
    grid-column: 2;
    grid-row: 1;
  }
  .grid.solo .todos {
    grid-column: 2 / span 2;
  }
  /* Yapılacaklar kapalı: planlar boşalan yeri de alır; Ajanda da kapalıysa saat bütün genişliği. */
  .grid.nolist {
    grid-template-columns: 230px minmax(0, 1fr);
  }
  .grid.nolist .plans {
    grid-column: 2;
  }
  .grid.nolist.solo {
    grid-template-columns: minmax(0, 1fr);
  }
  .plans {
    grid-column: 3;
    grid-row: 1;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 10px 12px;
    gap: 6px;
  }
  h4 {
    margin: 0;
    font-size: var(--fs-12-5);
    font-weight: 650;
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  h4 small {
    color: var(--text-3);
    font-weight: 500;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  li {
    display: flex;
    gap: 8px;
    padding: 3px 8px;
    border-radius: 8px;
    background: var(--surface-2);
    box-shadow: inset 2px 0 var(--line-strong);
    font-size: var(--fs-12);
  }
  li.past {
    opacity: 0.55;
  }
  .t {
    flex: none;
    width: 58px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .n {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  li.rest {
    background: none;
    box-shadow: none;
    color: var(--text-3);
    font-size: var(--fs-11-5);
    padding-left: 0;
  }
  .none {
    margin: auto;
    color: var(--text-3);
  }
</style>
