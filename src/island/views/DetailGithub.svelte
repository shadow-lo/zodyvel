<script lang="ts">
  // Büyük ada, GitHub ayrıntısı (T5 yeni görünüm): üstte hesap ve durum hapı, altında dört özet kartı (Depolarım ·
  // Kırık CI · İnceleme · Bildirim; büyük sayı, tıklayınca o liste), sonra liste. PR/CI satırları kart (GithubRow),
  // depolar iki sütunlu kartlar (LocalRepos). Satıra dokunmak tarayıcıda açar. Satırlar yalnız bellekte (en çok 20).
  // "Depolarım" bilgisayardaki depoları (Yerel Git) ve GitHub'da son push edilenleri gösterir; Yerel Git token
  // olmadan da çalışır. Depolar ayrıntı açılınca bir kez ve "Yenile"de taranır. Sekmeler temasında GitHub kendi
  // sekmesi olduğundan "‹ geri" düğmesi yok.
  import { untrack } from 'svelte';
  import { firstTab, inTab, TABS, type GithubTab } from '../../lib/github';
  import { dirtyCount } from '../../lib/localgit';
  import { git, loadGit, localGitOn } from '../../lib/localgit.svelte';
  import type { SourceState } from '../../lib/sources';
  import { hub, sourceRefresh } from '../../lib/sources.svelte';
  import { data } from '../../lib/store.svelte';
  import type { PixelIcon } from '../../lib/pixel';
  import { themeOf } from '../../lib/theme';
  import GithubRow from '../parts/GithubRow.svelte';
  import LocalRepos from '../parts/LocalRepos.svelte';
  import SourceZody from '../parts/SourceZody.svelte';
  import { isWarm } from '../../lib/warm';
  import Px from '../parts/Px.svelte';

  interface Props {
    state: SourceState;
    /** Kaynaklar düzenine dön (AI ayrıntısı). */
    onback: () => void;
  }
  // `state` adı `$state` rünüyle çakışmasın diye içeride `source`.
  let { state: source, onback }: Props = $props();

  // Mini karttaki "Depolarım ›" bu sekmeyle açar; bir kez okunur.
  let chosen = $state<GithubTab | null>(untrack(() => hub.githubTab));
  hub.githubTab = null;
  const flat = $derived(themeOf(data.settings.appearance.layout).groups === 'flat');
  const local = $derived(localGitOn());
  const dirty = $derived(local ? dirtyCount(git.overview) : 0);
  const connected = $derived(source.status === 'ok');
  // Bağlı değilken yalnız "Depolarım" (Yerel Git açıksa).
  const tabs = $derived(connected ? TABS : TABS.filter(t => t.id === 'repos'));
  const tab = $derived(connected ? (chosen ?? firstTab(source.items, dirty)) : 'repos');
  const rows = $derived(inTab(source.items, tab));
  /** Kartlardaki sayı: Depolarım'da değişikliği olan depo, ötekilerde o türün satırı (CI'da yalnız kırıklar). */
  const counts = $derived(
    Object.fromEntries(
      TABS.map(t => [t.id, t.id === 'repos' ? dirty : t.id === 'ci' ? source.items.filter(i => i.tag === 'ci_failed').length : inTab(source.items, t.id).length]),
    ) as Record<GithubTab, number>,
  );
  const unread = $derived(Object.fromEntries(TABS.map(t => [t.id, t.id !== 'repos' && inTab(source.items, t.id).some(i => i.unread)])) as Record<GithubTab, boolean>);
  /** Piksel temasındaki simgeler. */
  const PIXEL: Record<GithubTab, PixelIcon> = { repos: 'book', ci: 'x', review: 'eye', notif: 'bell' };
  const LABEL: Record<GithubTab, string> = { repos: 'Depolarım', ci: 'Kırık CI', review: 'İnceleme', notif: 'Bildirim' };
  const SUB: Record<GithubTab, string> = { repos: 'değişiklikli', ci: 'PR ve dallar', review: 'seni bekliyor', notif: 'okunmamış dahil' };
  // Ayrıntı açılınca depolar bir kez taranır (yoklama yok).
  const warm = isWarm();
  $effect(() => {
    if (local && !warm) untrack(() => void loadGit());
  });
  const EMPTY: Record<GithubTab, string> = {
    repos: '',
    ci: 'Kırık CI yok. Açık PR’ların ve ana dalların temiz.',
    review: 'Senden inceleme bekleyen PR yok.',
    notif: 'Okunmamış bildirim yok.',
  };
  const NOTE: Record<string, string> = { off: 'GitHub kapalı.', needs_setup: 'Ayarlar › Mesaj ve mail › GitHub’dan token ile bağla.', connecting: 'Bağlanıyor…' };
  const STATUS: Record<string, { text: string; tone: string }> = {
    ok: { text: 'Bağlı', tone: 'ok' },
    connecting: { text: 'Bağlanıyor', tone: 'wait' },
    error: { text: 'Hata', tone: 'bad' },
    needs_setup: { text: 'Token yok', tone: 'off' },
    off: { text: 'Kapalı', tone: 'off' },
  };
  const status = $derived(STATUS[source.status] ?? STATUS.off!);
  let refreshing = $state(false);
  const spinning = $derived(refreshing || git.loading);

  async function refresh() {
    refreshing = true;
    await Promise.all([connected ? sourceRefresh('github') : null, tab === 'repos' && local ? loadGit() : null]);
    refreshing = false;
  }
</script>

{#snippet icon(id: GithubTab)}
  <Px name={PIXEL[id]}><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if id === 'repos'}
      <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H19v15H6.5A2.5 2.5 0 0 0 4 20.5z" /><path d="M4 20.5A2.5 2.5 0 0 0 6.5 23H19v-5" /><path d="M9 8h6" />
    {:else if id === 'ci'}
      <circle cx="12" cy="12" r="9" /><path d="m9 9 6 6M15 9l-6 6" />
    {:else if id === 'review'}
      <path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" />
    {:else}
      <path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0" />
    {/if}
  </svg></Px>
{/snippet}

<div class="detail">
  <header>
    {#if !flat}<button class="back" onclick={onback} title="Kaynaklara dön">‹</button>{/if}
    <SourceZody tile="github" tone={source.urgency >= 3 ? 'alert' : source.badge ? 'attention' : 'calm'} size={28} />
    <span class="who">
      <b>GitHub</b>
      {#if source.account}<small>{source.account}</small>{/if}
    </span>
    <span class="status {status.tone}"><i></i>{status.text}</span>
    <button class="refresh" class:spin={spinning} onclick={refresh} disabled={spinning || !(connected || local)} title="Şimdi yenile" aria-label="Yenile">
      <Px name="loop"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
        ><path d="M21 12a9 9 0 1 1-3-6.7L21 8" /><path d="M21 3v5h-5" /></svg
      ></Px>
    </button>
  </header>

  {#if connected || local}
    <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
    <nav class="cards" role="tablist" aria-label="GitHub bölümleri">
      {#each tabs as t (t.id)}
        <button class="card {t.id}" class:on={tab === t.id} class:hot={t.id === 'ci' && counts.ci > 0} role="tab" aria-selected={tab === t.id} onclick={() => (chosen = t.id)}>
          <span class="ic">{@render icon(t.id)}</span>
          <span class="num">{counts[t.id]}{#if unread[t.id]}<i class="new" aria-label="okunmamış var"></i>{/if}</span>
          <span class="lb"><b>{LABEL[t.id]}</b><small>{SUB[t.id]}</small></span>
        </button>
      {/each}
    </nav>
    <div class="list">
      {#if tab === 'repos'}
        <LocalRepos remote={source.repos} {connected} />
        {#if !connected && source.status !== 'off'}
          <p class="calm">{source.status === 'error' ? (source.error ?? 'GitHub’a ulaşılamıyor.') : NOTE[source.status]}</p>
        {/if}
      {:else}
        {#each rows as item (item.id)}
          <GithubRow {item} expanded />
        {:else}
          <div class="empty">
            <span class="ic big">{@render icon(tab)}</span>
            <p>{EMPTY[tab]}</p>
          </div>
        {/each}
      {/if}
    </div>
  {:else if source.status === 'error'}
    <div class="empty">
      <p class="bad">{source.error ?? 'GitHub’a ulaşılamıyor.'}</p>
      <button class="solo" onclick={refresh} disabled={refreshing}>Yeniden dene</button>
    </div>
  {:else}
    <div class="empty"><p>{NOTE[source.status]}</p></div>
  {/if}
</div>

<style>
  .detail {
    display: grid;
    grid-template-rows: auto auto 1fr;
    gap: 10px;
    min-height: 0;
    height: calc(100% - var(--bar-h, 36px));
    padding: 6px 10px 8px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .who {
    display: flex;
    align-items: baseline;
    gap: 7px;
    min-width: 0;
  }
  .who b {
    font-size: var(--fs-14, 14px);
    font-weight: 700;
  }
  .who small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 20px;
    padding: 0 8px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-2);
    font-size: var(--fs-11);
    font-weight: 600;
  }
  .status i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .status.ok i {
    background: var(--green);
  }
  .status.wait i {
    background: var(--amber);
  }
  .status.bad {
    color: var(--red);
  }
  .status.bad i {
    background: var(--red);
  }
  .back {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    font-size: 18px;
    color: var(--text-2);
  }
  .back:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .refresh {
    margin-left: auto;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--text-2);
    background: var(--surface-2);
  }
  .refresh:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-3);
  }
  .refresh svg {
    width: 15px;
    height: 15px;
  }
  .refresh.spin svg {
    animation: spin 0.9s linear infinite;
  }
  .refresh:disabled:not(.spin) {
    opacity: 0.45;
  }
  :global(.reduce-motion) .refresh.spin svg {
    animation: none;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  /* Özet kartları: dört eşit kart, seçili olan belirgin; Kırık CI sayısı varsa kırmızı. */
  .cards {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .card {
    position: relative;
    display: grid;
    grid-template-columns: auto 1fr;
    grid-template-rows: auto auto;
    align-items: center;
    column-gap: 8px;
    row-gap: 2px;
    min-width: 0;
    padding: 9px 11px;
    border-radius: 12px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    color: var(--text-2);
    text-align: left;
    transition:
      background 140ms var(--ease, ease),
      box-shadow 140ms var(--ease, ease);
  }
  .card:hover {
    background: var(--surface-2);
  }
  .card.on {
    background: var(--surface-3);
    box-shadow:
      inset 0 0 0 1px var(--wa-20, var(--line-strong)),
      inset 0 1px 0 var(--wa-12);
    color: var(--text);
  }
  .card .ic {
    grid-row: 1;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .card .ic svg {
    width: 14px;
    height: 14px;
  }
  .card.on .ic {
    color: var(--accent);
  }
  .card.hot .ic,
  .card.hot .num {
    color: var(--red);
  }
  .num {
    position: relative;
    justify-self: end;
    font-size: 20px;
    font-weight: 700;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .new {
    position: absolute;
    top: -2px;
    right: -7px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
  .lb {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .lb b {
    font-size: var(--fs-12);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lb small {
    color: var(--text-3);
    font-size: var(--fs-10-5);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list {
    display: grid;
    align-content: start;
    gap: 6px;
    min-height: 0;
    overflow-y: auto;
    padding-right: 2px;
  }
  p {
    margin: 0;
    font-size: var(--fs-12);
  }
  .calm {
    padding: 0 4px;
    color: var(--text-2);
  }
  .bad {
    color: var(--red);
  }
  .empty {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 10px;
    min-height: 120px;
    color: var(--text-2);
    text-align: center;
  }
  .ic.big {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: 14px;
    background: var(--surface-2);
    color: var(--text-3);
  }
  .ic.big svg {
    width: 20px;
    height: 20px;
  }
  .solo {
    height: 28px;
    padding: 0 12px;
    border-radius: 9px;
    background: var(--surface-3);
    font-size: var(--fs-12);
    font-weight: 600;
  }
</style>
