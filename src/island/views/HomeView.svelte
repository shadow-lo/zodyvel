<script lang="ts">
  // Sekmeler › Karşılama Ekranı (18.12.2026; modüler hâli 19.12.2026): üstte küçük Zody satırı (Dots, selam, tek
  // cümle, saat), altında ince çizgilerle bölünmüş tek şeritte en çok 4 parça (lib/home.ts), en altta Günlük/İş
  // dizilişi ve düzenleme. Kapalı modülün parçası hiç kurulmaz, verisi okunmaz; parça azsa kalanlar genişler.
  // Hareket: açılınca parçalar sırayla bir kez yukarı süzülür (transform/opacity), sonra boşta hiçbir şey kıpırdamaz.
  // Onay ve uzaktan kontrol sahnesinde bu ekran yok (IslandStage mini AI'yı çizer).
  import { fadeText } from '../../lib/fade-text';
  import { greeting } from '../../lib/cockpit';
  import { idleSay } from '../../lib/glance';
  import { aiCard, cleanPieces, HOME_MAX, HOME_PIECES, HOME_PRESETS, homeDefaults, limitCard, movePiece, pieceInfo, pieceOn, spendCard, togglePiece } from '../../lib/home';
  import { call } from '../../lib/ipc';
  import { data, saveSettings, watchUsage, type IslandContext } from '../../lib/store.svelte';
  import type { DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';
  import type { Tab } from '../../lib/tabs';
  import { todoListOn, type HomePiece, type HomePrefs, type HomePreset, type Settings } from '../../lib/types';
  import HomeDay from '../parts/home/HomeDay.svelte';
  import HomeMusic from '../parts/home/HomeMusic.svelte';
  import HomeWater from '../parts/home/HomeWater.svelte';
  import HomeWeather from '../parts/home/HomeWeather.svelte';
  import ZodyDots from '../parts/ZodyDots.svelte';
  import Px from '../parts/Px.svelte';

  interface Props {
    ctx: IslandContext;
    zdots: { state: DotState; slot: DotsSlot } | null;
    /** AI Yöneticisi ayrıntısı. */
    onopen: () => void;
    onmusic: () => void;
    ontab: (tab: Tab) => void;
    onsession: (id: string) => void;
  }
  let { ctx, zdots, onopen, onmusic, ontab, onsession }: Props = $props();

  const now = $derived(Math.max(data.minute, Date.now()));
  const m = $derived(data.settings.modules);
  const f = $derived(data.settings.features);

  const prefs = $derived<HomePrefs>(data.settings.appearance.home ?? homeDefaults());
  const chosen = $derived(cleanPieces(prefs[prefs.preset]));
  const pieces = $derived(chosen.filter(id => pieceOn(data.settings, id)));
  let editing = $state(false);

  // Harcama yalnız Limit parçası ekrandayken, limit verisi yokken ve Kullanım özeti açıkken okunur.
  const limitShown = $derived(!editing && pieces.includes('limit'));
  const limit = $derived(limitShown && f.planLimit ? limitCard(data.limits, now) : null);
  $effect(() => {
    if (limitShown && f.usage && !limit) return watchUsage();
  });
  const spend = $derived(limitShown && !limit && f.usage && data.usage ? spendCard(data.usage.summary.today) : null);
  const ai = $derived(!editing && pieces.includes('ai') ? aiCard(ctx.agents, now) : null);

  const hello = $derived(greeting(new Date(now).getHours(), data.settings.appearance.name));
  const say = $derived(
    editing
      ? `En çok ${HOME_MAX} parça seç, oklarla sırala.`
      : idleSay({ asleep: data.asleep, tired: ctx.tired, openTodos: todoListOn(m) ? (ctx.today?.todos.filter(t => !t.done).length ?? 0) : 0, playing: Boolean(ctx.music?.playing) }),
  );
  const clock = $derived(new Date(data.minute || Date.now()));
  const hhmm = $derived(clock.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const day = $derived(clock.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long', weekday: 'long' }));

  async function save(change: (home: HomePrefs) => void) {
    const next = structuredClone($state.snapshot(data.settings)) as Settings;
    next.appearance.home ??= homeDefaults();
    change(next.appearance.home);
    await saveSettings(next);
  }
  const setPreset = (id: HomePreset) => void save(h => (h.preset = id));
  const setPieces = (list: HomePiece[]) => void save(h => (h[h.preset] = list));
  const openModules = () => void call('open_settings', { page: 'sekmeler' });
</script>

<div class="body">
  <section class="hero">
    {#if zdots}<span class="me"><ZodyDots state={zdots.state} slot={zdots.slot} face={30} stack framed greet /></span>{/if}
    <span class="txt">
      <span class="hi" use:fadeText={hello}>{hello}</span>
      <span class="say">{say}</span>
    </span>
    <span class="clock">
      <span class="hm">{hhmm}</span>
      <span class="day">{day}</span>
    </span>
  </section>

  {#if editing}
    <div class="strip" style:--cols={chosen.length ? `repeat(${chosen.length}, minmax(0, 1fr))` : '1fr'}>
      {#each chosen as id, i (id)}
        <div class="piece edit">
          <b>{pieceInfo(id).title}</b>
          <small>{pieceOn(data.settings, id) ? `${i + 1}. sırada` : 'Modülü kapalı'}</small>
          <span class="ord">
            <button aria-label="{pieceInfo(id).title} sola" disabled={i === 0} onclick={() => setPieces(movePiece(chosen, id, -1))}>‹</button>
            <button aria-label="{pieceInfo(id).title} sağa" disabled={i === chosen.length - 1} onclick={() => setPieces(movePiece(chosen, id, 1))}>›</button>
            <button class="x" aria-label="{pieceInfo(id).title} parçasını çıkar" onclick={() => setPieces(togglePiece(chosen, id))}>×</button>
          </span>
        </div>
      {:else}
        <div class="empty">Aşağıdan bir parça ekle.</div>
      {/each}
    </div>
  {:else if pieces.length}
    {#key prefs.preset}
      <div class="strip" style:--cols={pieces.map(id => `minmax(0, ${pieceInfo(id).weight}fr)`).join(' ')}>
        {#each pieces as id, i (id)}
          <section class="piece" style:--i={i} aria-label={pieceInfo(id).title}>
            {#if id === 'music'}
              <HomeMusic music={ctx.music} onopen={onmusic} />
            {:else if id === 'day'}
              <HomeDay {now} events={m.agenda ? (ctx.today?.events ?? []) : null} todos={todoListOn(m) ? (ctx.today?.todos ?? []) : null} {ontab} />
            {:else if id === 'weather'}
              <HomeWeather />
            {:else if id === 'water'}
              <HomeWater {now} />
            {:else if id === 'ai' && ai}
              <button class="fill" data-tone={ai.tone} onclick={() => (ai.session ? onsession(ai.session) : onopen())}>
                <span class="k"><i class="dot"></i>AI</span>
                <span class="v" title={ai.title}>{ai.title}</span>
                <span class="s" title={ai.sub}>{ai.sub}</span>
                <span class="chips">
                  {#if ai.counts.work}<span data-tone="work"><i></i>{ai.counts.work}</span>{/if}
                  {#if ai.counts.wait}<span data-tone="wait"><i></i>{ai.counts.wait}</span>{/if}
                  {#if ai.counts.done}<span data-tone="done"><i></i>{ai.counts.done}</span>{/if}
                  {#if ai.counts.error}<span data-tone="error"><i></i>{ai.counts.error}</span>{/if}
                </span>
              </button>
            {:else if id === 'limit'}
              <button class="fill" onclick={onopen}>
                {#if limit}
                  <span class="k">Kalan limit</span>
                  <span class="big" data-tone={limit.tone}>%{limit.left}</span>
                  <span class="s" title={limit.sub}>{limit.sub}</span>
                  <span class="bars">
                    {#each limit.bars as b, j (j)}<span class="bar" data-tone={b.tone}><i style:transform="scaleX({b.left / 100})"></i></span>{/each}
                  </span>
                {:else if spend}
                  <span class="k">Bugün AI</span>
                  <span class="big">{spend.cost}</span>
                  <span class="s">{spend.sub}</span>
                  <span class="foot">tahmini API maliyeti</span>
                {:else}
                  <span class="k">Limit</span>
                  <span class="v">Veri yok</span>
                  <span class="s">Claude çalışınca dolar</span>
                {/if}
              </button>
            {/if}
          </section>
        {/each}
      </div>
    {/key}
  {:else}
    <button class="strip empty" onclick={chosen.length ? openModules : () => (editing = true)}>
      {chosen.length ? "Bu dizilişin modülleri kapalı. Sekmeler'i aç" : 'Burası boş. Parça ekle'}
    </button>
  {/if}

  <footer class="foot-row">
    {#if editing}
      <span class="pool">
        {#each HOME_PIECES.filter(p => !chosen.includes(p.id)) as p (p.id)}
          {#if pieceOn(data.settings, p.id)}
            <button class="chip" disabled={chosen.length >= HOME_MAX} onclick={() => setPieces(togglePiece(chosen, p.id))}>+ {p.title}</button>
          {:else}
            <button class="chip off" title="{p.module} modülü kapalı; Ayarlar'dan aç" onclick={openModules}>{p.title} · kapalı</button>
          {/if}
        {/each}
      </span>
    {:else}
      <span class="presets" role="radiogroup" aria-label="Diziliş">
        {#each HOME_PRESETS as p (p.id)}
          <button class="chip" class:on={prefs.preset === p.id} role="radio" aria-checked={prefs.preset === p.id} onclick={() => setPreset(p.id)}>{p.title}</button>
        {/each}
      </span>
    {/if}
    <button class="chip pen" class:on={editing} aria-label={editing ? 'Düzenlemeyi bitir' : 'Ana sayfayı düzenle'} title={editing ? undefined : 'Parçaları seç ve sırala'} onclick={() => (editing = !editing)}>
      {#if editing}Bitti{:else}<Px name="pen"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19z" /><path d="M14.5 6.5l3 3" /></svg></Px>{/if}
    </button>
  </footer>
</div>

<style>
  .body {
    height: calc(100% - var(--bar-h, 36px));
    padding: 0 22px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  /* Küçük Zody satırı: mini AI'nın hero'sunun sıkı hâli. */
  .hero {
    flex: none;
    height: 50px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .me {
    flex: none;
    width: 48px;
    display: flex;
    justify-content: center;
    --dot-size: 4.5px;
    --dot-gap: 3.5px;
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .hi {
    font-size: 16px;
    font-weight: 650;
    letter-spacing: -0.01em;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .say {
    margin-top: 2px;
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .clock {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }
  .hm {
    font-size: 22px;
    font-weight: 600;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .day {
    margin-top: 4px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }

  /* Tek şerit, ince çizgilerle bölünür; parça azsa kalanlar payları kadar genişler. */
  .strip {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: var(--cols, 1fr);
    border-radius: 18px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .piece {
    position: relative;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 10px 13px;
  }
  .piece + .piece::before {
    content: '';
    position: absolute;
    left: 0;
    top: 14px;
    bottom: 14px;
    width: 1px;
    background: var(--line);
  }
  .fill {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
    text-align: left;
    --c: var(--text-3);
  }
  .fill:hover .v {
    color: var(--accent);
  }
  .edit {
    align-items: center;
    justify-content: center;
    gap: 3px;
  }
  .edit b {
    font-size: 13.5px;
    font-weight: 650;
    color: var(--text);
  }
  .edit small {
    font-size: 10.5px;
    color: var(--text-3);
  }
  .ord {
    margin-top: 6px;
    display: flex;
    gap: 4px;
  }
  .ord button {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    font-size: 15px;
    line-height: 1;
    color: var(--text-2);
    background: var(--surface-2);
  }
  .ord button:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-3);
  }
  .ord button:disabled {
    opacity: 0.3;
  }
  .ord .x:hover:not(:disabled) {
    color: var(--bad);
  }
  .empty {
    display: grid;
    place-items: center;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .foot-row {
    flex: none;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .presets,
  .pool {
    display: flex;
    gap: 5px;
    min-width: 0;
  }
  .chip {
    height: 26px;
    padding: 0 12px;
    border-radius: 999px;
    font-size: var(--fs-11);
    font-weight: 650;
    white-space: nowrap;
    color: var(--text-2);
    background: var(--surface);
    border: 1px solid var(--line);
    transition: transform var(--t-fast) var(--ease);
  }
  .chip:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--line-strong);
  }
  .chip:active:not(:disabled) {
    transform: scale(0.96);
  }
  .chip:disabled,
  .chip.off {
    opacity: 0.5;
  }
  .chip.on {
    color: var(--text);
    background: var(--surface-3);
    border-color: var(--line-strong);
  }
  .pen {
    flex: none;
    display: grid;
    place-items: center;
  }
  .pen:not(.on) {
    width: 26px;
    padding: 0;
  }
  .pen svg {
    width: 13px;
    height: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  [data-tone='work'] {
    --c: var(--st-working);
  }
  [data-tone='wait'] {
    --c: var(--st-approval);
  }
  [data-tone='done'] {
    --c: var(--st-done);
  }
  [data-tone='error'] {
    --c: var(--st-error);
  }
  .k {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--c);
  }
  .v {
    margin-top: 2px;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .s {
    font-size: var(--fs-11);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .foot {
    margin-top: auto;
    font-size: var(--fs-11);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .big {
    margin-top: 2px;
    font-size: 22px;
    font-weight: 650;
    line-height: 1.05;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .big[data-tone='warn'] {
    color: var(--st-approval);
  }
  .big[data-tone='bad'] {
    color: var(--st-error);
  }
  .chips {
    margin-top: auto;
    display: flex;
    gap: 4px;
  }
  .chips span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--wa-6);
    font-size: 10.5px;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .chips i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--c);
  }
  .bars {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .bar {
    height: 4px;
    border-radius: 4px;
    background: var(--wa-10);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--text);
    transform-origin: left;
    transition: transform var(--t-base) var(--ease);
  }
  .bar[data-tone='warn'] i {
    background: var(--st-approval);
  }
  .bar[data-tone='bad'] i {
    background: var(--st-error);
  }
  /* Açılışta ve diziliş değişince parçalar sırayla bir kez yukarı süzülür (yay eğrisi, hafif taşma). Hareket Kapalı'da base.css söndürür. */
  @media (prefers-reduced-motion: no-preference) {
    .piece:not(.edit) {
      animation: card-in 440ms var(--spring) backwards;
      animation-delay: calc(60ms + var(--i) * 55ms);
    }
    .hero {
      animation: hero-in 320ms var(--ease) backwards;
    }
  }
  :global(.less-motion) .piece:not(.edit) {
    animation-duration: 200ms;
    animation-delay: 0ms;
  }
  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(12px) scale(0.96);
    }
  }
  @keyframes hero-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
</style>
