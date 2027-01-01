<script lang="ts">
  // Zody'nin işleri: yeni iş, kayıtlı işler, Defter (geçmiş işler ve sonuçları) ve Zody'nin GitHub okuması. Veri Rust'ta,
  // DPAPI ile şifreli; sayfa yalnız açılışta ve "jobs-changed" olayında yeniler (yoklama yok).
  import { onMount, tick } from 'svelte';
  import ForkReport from './ForkReport.svelte';
  import MergeResult from './MergeResult.svelte';
  import { call, callOrThrow, on } from '../../lib/ipc';
  import { requestAction } from '../../lib/actions';
  import { TEMPLATES } from '../../lib/job-match';
  import { whenLabel, type SavedJob } from '../../lib/small-jobs';
  import { ACTIVE, EFFORTS, GITHUB_FEEDS, LEVELS, MODELS, STATE_NAME, WATCH_CHECKS, githubFeed, type GithubCheck, type GithubFeedKind, type GithubStatus, type JobDetail, type JobEffort, type JobLevel, type JobMeta, type JobModel } from '../../lib/jobs';
  import { ui } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const OPEN_KEY = 'zodyvel.jobs.open';
  const REVIEW = [
    { id: false, name: 'Sor' },
    { id: true, name: 'Kendiliğinden incele' },
  ] as const;

  let list = $state<JobMeta[]>([]);
  let prompt = $state('');
  let level = $state<JobLevel>('yaz');
  let model = $state<JobModel>('sonnet');
  let effort = $state<JobEffort>('medium');
  let folder = $state<string | null>(null);
  /** Hata, düğmesine basılan kümede görünür. */
  type Area = 'new' | 'open' | 'log' | 'gh' | 'token';
  let error = $state<{ at: Area; text: string } | null>(null);
  const fail = (at: Area, e: unknown) => (error = { at, text: String(e) });
  let busy = $state(false);
  let showArchived = $state(false);
  let showSaved = $state(false);
  let showLog = $state(false);
  let openBox: HTMLElement | undefined = $state();
  let open = $state<{ meta: JobMeta; detail: JobDetail } | null>(null);
  let confirmClear = $state(false);

  // GitHub verisi. Durum ağsız okunur; "Bağlantıyı dene" ve depo listesi yalnız tıklanınca ağa çıkar.
  let gh = $state<GithubStatus | null>(null);
  let ghCheck = $state<GithubCheck | null>(null);
  let ghBusy = $state(false);
  let ghToken = $state('');
  let ghTokenOpen = $state(false);
  let feedKind = $state<GithubFeedKind>('none');
  let repo = $state('');
  let repos = $state<string[] | null>(null);
  const feed = $derived(githubFeed(feedKind, repo));
  const needsRepo = $derived(feedKind !== 'none' && feedKind !== 'repos' && feedKind !== 'allforks');

  async function ghRefresh(): Promise<void> {
    gh = (await call<GithubStatus>('zody_github_status')) ?? null;
  }

  async function ghEnable(on: boolean): Promise<void> {
    await act('gh', 'zody_github_enable', { on });
    await ghRefresh();
    if (!on) feedKind = 'none';
  }

  // Zody'nin nöbeti. Açılışta günde bir kez, AI'sız bakar; yalnız yeni bir şey varsa sorar.
  async function watchEnable(on: boolean): Promise<void> {
    await act('gh', 'zody_watch_enable', { on });
    await ghRefresh();
  }

  async function ghTry(): Promise<void> {
    ghBusy = true;
    try {
      ghCheck = await callOrThrow<GithubCheck>('zody_github_check');
    } catch (e) {
      ghCheck = { via: 'none', problem: String(e) };
    } finally {
      ghBusy = false;
    }
  }

  async function ghSaveToken(): Promise<void> {
    error = null;
    const t = ghToken;
    ghToken = '';
    try {
      await callOrThrow('zody_github_token_save', { token: t });
      ghTokenOpen = false;
      await ghRefresh();
      void ghTry();
    } catch (e) {
      fail('token', e);
    }
  }

  async function ghForgetToken(): Promise<void> {
    await act('token', 'zody_github_token_forget', {});
    ghCheck = null;
    await ghRefresh();
  }

  async function loadRepos(): Promise<void> {
    if (repos) return;
    try {
      repos = await callOrThrow<string[]>('zody_github_repos');
      if (!repo && repos.length) repo = repos[0] ?? '';
    } catch (e) {
      fail('new', e);
    }
  }

  function pickFeed(kind: GithubFeedKind): void {
    feedKind = kind;
    if (kind !== 'none') level = 'yaz';
    if (kind !== 'none' && kind !== 'repos') void loadRepos();
  }

  const isFresh = (j: JobMeta) => !j.seen && (j.state === 'done' || j.state === 'failed' || j.state === 'interrupted');
  const freshCount = $derived(list.filter(isFresh).length);
  const shown = $derived(list.filter(j => showArchived || !j.archived));
  const archivedCount = $derived(list.filter(j => j.archived).length);

  async function refresh(): Promise<void> {
    list = (await call<JobMeta[]>('jobs_list')) ?? [];
    if (open) {
      const fresh = list.find(j => j.id === open?.meta.id);
      if (!fresh) open = null;
      else if (fresh.state !== open.meta.state || fresh.note !== open.meta.note) void view(fresh.id, false);
    }
  }

  /** `jump`: açılan iş ekrana kaydırılır (kendi kendine yenilenince değil). */
  async function view(id: number, jump = true): Promise<void> {
    error = null;
    try {
      open = await callOrThrow<{ meta: JobMeta; detail: JobDetail }>('jobs_get', { id });
      if (!jump) return;
      await tick();
      const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
      openBox?.scrollIntoView({ block: 'start', behavior: calm ? 'auto' : 'smooth' });
    } catch (e) {
      fail('open', e);
    }
  }

  function takeOpenRequest(): void {
    try {
      const id = Number(localStorage.getItem(OPEN_KEY));
      localStorage.removeItem(OPEN_KEY);
      if (id > 0) {
        // Adadan "Defter'de aç": iş açılır, Defter de görünür.
        showLog = true;
        void view(id);
      }
    } catch {
      // depo yok
    }
  }

  onMount(() => {
    void refresh();
    void ghRefresh();
    takeOpenRequest();
    const storage = (e: StorageEvent) => e.key === OPEN_KEY && e.newValue && takeOpenRequest();
    window.addEventListener('storage', storage);
    const stop = on('jobs-changed', () => void refresh());
    void loadSaved();
    const stopSaved = on<SavedJob[]>('jobs-saved-changed', l => (savedJobs = l));
    return () => {
      window.removeEventListener('storage', storage);
      stop();
      stopSaved();
    };
  });

  // Kayıtlı işlerim (şifreli; yalnız açılışta ve değişince okunur).
  let savedJobs = $state<SavedJob[]>([]);
  async function loadSaved(): Promise<void> {
    savedJobs = (await call<SavedJob[]>('jobs_saved_list')) ?? [];
  }

  // "Sıradaki adım" → yapılacaklar (yerel, onaysız güvenli eylem; Bugün'den geri silinir).
  let added = $state<number | null>(null);
  async function addNext(id: number, text: string): Promise<void> {
    error = null;
    try {
      const out = await requestAction('today.todo_add', { text: text.slice(0, 120) }, 'zody');
      if (out.status === 'done') added = id;
      else fail('open', 'Yapılacaklara eklenemedi.');
    } catch (e) {
      fail('open', e);
    }
  }

  async function pickFolder(): Promise<void> {
    const picked = await call<string | null>('jobs_pick_folder');
    if (picked) folder = picked;
  }

  async function start(): Promise<void> {
    error = null;
    busy = true;
    try {
      const id = await callOrThrow<number>('jobs_start', { req: { prompt, level, model, effort, folder: level === 'oku' ? folder : null, github: level === 'yaz' ? feed : null } });
      prompt = '';
      await refresh();
      void view(id);
    } catch (e) {
      fail('new', e);
    } finally {
      busy = false;
    }
  }

  /** Yarıda kalan, olmayan ya da biten işi aynı istekle yeniden başlatır; yeni iş eskisine (parent) bağlanır. */
  async function restart(): Promise<void> {
    if (!open) return;
    const { meta: m, detail: d } = open;
    error = null;
    try {
      const id = await callOrThrow<number>('jobs_start', { req: { prompt: d.prompt, level: m.level, model: m.model, effort: m.effort, folder: d.folder ?? null, github: d.github ?? null, parent: m.id } });
      await refresh();
      void view(id);
    } catch (e) {
      fail('open', e);
    }
  }

  async function act(at: Area, cmd: string, args: Record<string, unknown>): Promise<void> {
    error = null;
    try {
      await callOrThrow(cmd, args);
      await refresh();
    } catch (e) {
      fail(at, e);
    }
  }

  async function clearAll(): Promise<void> {
    if (!confirmClear) {
      confirmClear = true;
      setTimeout(() => (confirmClear = false), 4000);
      return;
    }
    confirmClear = false;
    open = null;
    await act('log', 'jobs_clear', {});
  }

  const when = (ms?: number | null) => (ms ? new Date(ms).toLocaleString('tr-TR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }) : '');
  function askToken(): void {
    ui.more.isler = true;
    ghTokenOpen = true;
  }
  const modelName = (m: JobModel) => MODELS.find(x => x.id === m)?.name ?? m;
  const levelName = (l: JobLevel) => (l === 'calis' ? 'Çalış' : (LEVELS.find(x => x.id === l)?.name ?? l));
</script>

{#snippet oops(at: Area)}
  {#if error?.at === at}<div class="sub"><span class="err">{error.text}</span></div>{/if}
{/snippet}

<Group title="Yeni iş">
  <Row id="isler.ne-yapsin" wide>
    <textarea class="ask" rows="3" maxlength="20000" placeholder="Ör. Bu haftaki notlarımdan kısa bir durum raporu çıkar" bind:value={prompt} aria-label="İş"></textarea>
  </Row>
  <Row id="isler.izin" text={LEVELS.find(l => l.id === level)?.hint}>
    <Seg label="İzin seviyesi" options={LEVELS} value={level} onpick={l => ((level = l), l !== 'yaz' && (feedKind = 'none'))} />
  </Row>
  {#if level === 'oku'}
    <Row id="isler.klasor" text={folder ?? 'Henüz seçilmedi'}>
      <button class="btn" onclick={pickFolder}>Seç…</button>
    </Row>
  {/if}
  {#if gh?.enabled}
    <Row id="isler.github-verisi" text={GITHUB_FEEDS.find(f => f.id === feedKind)?.hint || "İşe GitHub'dan okunan bilgi ekle (yalnız okuma)."}>
      <select class="pick" aria-label="GitHub verisi" value={feedKind} onchange={e => pickFeed(e.currentTarget.value as GithubFeedKind)}>
        {#each GITHUB_FEEDS as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
      </select>
      {#if needsRepo}
        <select class="pick" aria-label="Depo" bind:value={repo} disabled={!repos}>
          {#if !repos}<option value="">Yükleniyor…</option>{/if}
          {#each repos ?? [] as r (r)}<option value={r}>{r}</option>{/each}
        </select>
      {/if}
    </Row>
  {/if}
  <Row id="isler.model-ve-caba">
    <select class="pick" aria-label="Model" bind:value={model}>
      {#each MODELS as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
    </select>
    <select class="pick" aria-label="Çaba" bind:value={effort}>
      {#each EFFORTS as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
    </select>
  </Row>
  <Row id="isler.isi-baslat">
    <button class="btn primary" disabled={busy || !prompt.trim() || (level === 'oku' && !folder) || (needsRepo && !repo)} onclick={start}>Başlat</button>
  </Row>
  {@render oops('new')}
</Group>

{#if open}
  {@const m = open.meta}
  <div class="open-box" bind:this={openBox}>
    <Group title={m.title}>
      <div class="row">
        <span class="tx">
          <b>{STATE_NAME[m.state]}{m.error ? ` · ${m.error}` : ''}</b>
          <small>{levelName(m.level)} · {modelName(m.model)} · {when(m.created)}{m.folderName ? ` · ${m.folderName}` : ''}{m.source ? ` · ${m.source}` : ''}{m.voice ? ' · sesle istendi' : ''}{m.turns ? ` · ${m.turns} tur` : ''}</small>
        </span>
        <span class="ctl">
          {#if ACTIVE.includes(m.state)}
            <button class="btn" onclick={() => act('open', 'jobs_stop', { id: m.id })}>Durdur</button>
          {:else if !open.detail.merge}
            <button class="btn" onclick={restart}>{m.state === 'done' ? 'Yeniden çalıştır' : 'Yeniden başlat'}</button>
          {/if}
          <button class="btn" onclick={() => (open = null)}>Kapat</button>
        </span>
      </div>
      <div class="sub">
        <small class="label">İstek</small>
        <pre class="text">{open.detail.prompt}</pre>
      </div>
      {#if open.detail.merge}
        <MergeResult meta={m} plan={open.detail.merge} out={open.detail.mergeOut ?? null} />
        {#if open.detail.result}<div class="sub"><small class="label">Sonuç</small><pre class="text result">{open.detail.result}</pre></div>{/if}
      {:else if open.detail.forks}
        <ForkReport id={m.id} report={open.detail.forks} />
      {:else if open.detail.result}
        <div class="sub">
          <small class="label">Sonuç</small>
          <pre class="text result">{open.detail.result}</pre>
        </div>
        {#if m.next}
          <div class="row">
            <span class="tx"><b>Sıradaki adım</b><small>{m.next}</small></span>
            {#if added === m.id}<small>Eklendi ✓</small>{:else}<button class="btn" onclick={() => m.next && addNext(m.id, m.next)}>Yapılacaklara ekle</button>{/if}
          </div>
        {/if}
      {:else if ACTIVE.includes(m.state)}
        <div class="sub"><small>Bitince burada görünecek; sen işine devam et.</small></div>
      {/if}
      {@render oops('open')}
    </Group>
  </div>
{:else if error?.at === 'open'}
  <Group>{@render oops('open')}</Group>
{/if}

<Group title="Kayıtlar">
  <Row id="isler.kayitli-islerim">
    <button class="btn" aria-expanded={showSaved} onclick={() => (showSaved = !showSaved)}>{showSaved ? 'Gizle' : 'Göster'}</button>
  </Row>
  {#if showSaved}
    <div class="sub list">
      {#each savedJobs as s (s.id)}
        <div class="item">
          <span class="what">
            <b>{s.name}</b>
            <small>{TEMPLATES[s.template]?.name ?? s.template}{s.repo ? ` · ${s.repo === '*' ? 'tüm depolarım' : s.repo}` : ''}{s.when ? ` · ${whenLabel(s.when)}` : ''} · Zody'ye "{s.name} çalıştır" de</small>
          </span>
          <button class="btn" onclick={() => act('log', 'jobs_saved_remove', { id: s.id })}>Sil</button>
        </div>
      {:else}
        <small>Henüz yok. Bir işi başlattıktan sonra Zody'ye "bunu her pazartesi yap" ya da "bunu kaydet" de.</small>
      {/each}
    </div>
  {/if}
  <Row id="isler.defter">
    {#if freshCount}<span class="pill ok">{freshCount} yeni</span>{/if}
    <button class="btn" aria-expanded={showLog} onclick={() => (showLog = !showLog)}>{showLog ? 'Gizle' : 'Göster'}</button>
  </Row>
  {#if showLog}
    <div class="sub list">
      {#each shown as j (j.id)}
        <div class="item" class:fresh={isFresh(j)}>
          <button class="what" onclick={() => view(j.id)}>
            <b>{j.pinned ? '📌 ' : ''}{j.warn ? '⚠ ' : ''}{j.title}</b>
            <small>{STATE_NAME[j.state]} · {levelName(j.level)} · {modelName(j.model)} · {when(j.created)}{j.note ? ` · ${j.note}` : ''}{j.archived ? ' · arşivde' : ''}</small>
          </button>
          <button class="btn" onclick={() => act('log', 'jobs_pin', { id: j.id, on: !j.pinned })}>{j.pinned ? 'Bırak' : 'Sabitle'}</button>
          {#if !ACTIVE.includes(j.state)}
            <button class="btn" onclick={() => act('log', 'jobs_delete', { id: j.id }).then(() => open?.meta.id === j.id && (open = null))}>Sil</button>
          {/if}
        </div>
      {:else}
        <small>Defter boş. Zody'ye verdiğin işler ve sonuçları burada şifreli durur.</small>
      {/each}
      {#if list.length}
        <div class="acts">
          {#if archivedCount}<button class="btn" onclick={() => (showArchived = !showArchived)}>{showArchived ? 'Arşivi gizle' : `Arşiv (${archivedCount})`}</button>{/if}
          <button class="btn danger" onclick={clearAll}>{confirmClear ? 'Emin misin? Hepsini sil' : "Defter'i boşalt"}</button>
        </div>
      {/if}
    </div>
  {/if}
  {@render oops('log')}
</Group>

<Group title="Zody ve GitHub">
  <Row id="isler.zody-githubi-okuyabilsin" checked={gh?.enabled ?? false} onchange={v => void ghEnable(v)} />
  {#if gh?.enabled}
    <Row id="isler.baglantiyi-dene" text={gh.gh ? 'GitHub CLI ile' : gh.token ? 'Salt okuma token ile' : 'Erişim yok'}>
      {#snippet below()}
        <small>
          {#if ghCheck?.login}Bağlı: {ghCheck.login}{ghCheck.via === 'token' ? ' (token)' : ' (gh)'}
          {:else if ghCheck?.problem}{ghCheck.problem}
          {:else if gh?.gh}Token Zodyvel'e hiç gelmez; GitHub CLI kendi girişini kullanır.
          {:else if !gh?.token}GitHub CLI bulunamadı. Kurup terminalde <code>gh auth login</code> de, ya da salt okuma token ekle.{/if}
        </small>
        {#if !gh?.gh && !gh?.token && !ghTokenOpen}<button class="link" onclick={askToken}>Token ekle</button>{/if}
      {/snippet}
      <button class="btn" disabled={ghBusy || (!gh.gh && !gh.token)} onclick={ghTry}>{ghBusy ? 'Deneniyor…' : 'Bağlantıyı dene'}</button>
    </Row>
    <Row id="isler.zody-githubi-kendiliginden-kontrol-etsin" checked={gh.watch} onchange={v => void watchEnable(v)} />
    {#if gh.watch}
      <Row id="isler.yeni-fork-bulunca">
        <Seg label="Yeni fork bulunca" options={REVIEW} value={gh.watchReview} onpick={on => void act('gh', 'zody_watch_auto_review', { on }).then(ghRefresh)} />
      </Row>
      <Row id="isler.neye-baksin" wide>
        <span class="checks">
          {#each WATCH_CHECKS as c (c.id)}
            <label><input type="checkbox" checked={gh.watchChecks[c.id]} onchange={e => gh && act('gh', 'zody_watch_checks', { checks: { ...gh.watchChecks, [c.id]: e.currentTarget.checked } }).then(ghRefresh)} />{c.name}</label>
          {/each}
        </span>
      </Row>
    {/if}
  {/if}
  {@render oops('gh')}
</Group>

<More page="isler">
  {#if gh?.enabled}
    <Row
      id="isler.yedek-salt-okuma-token"
      help={gh.token ? "Kayıtlı (Windows Kimlik Bilgisi Yöneticisi'nde)." : 'Yalnız fine-grained (github_pat_), izinler: Metadata, Contents, Issues, Pull requests: Read-only. Klasik token kabul edilmez.'}
    >
      {#if gh.token}
        <span class="pill ok">Kayıtlı</span>
        <button class="btn danger" onclick={ghForgetToken}>Tokenı sil</button>
      {:else if !ghTokenOpen}
        <button class="btn" onclick={() => (ghTokenOpen = true)}>Token ekle</button>
      {/if}
    </Row>
    {#if ghTokenOpen && !gh.token}
      <form class="sub token" onsubmit={e => (e.preventDefault(), ghSaveToken())}>
        <small>Yalnız fine-grained (github_pat_), izinler: Metadata, Contents, Issues, Pull requests: Read-only. Klasik token kabul edilmez.</small>
        <input class="tf" type="password" autocomplete="off" spellcheck="false" placeholder="github_pat_…" aria-label="Salt okuma token" bind:value={ghToken} />
        <button class="btn primary" type="submit" disabled={!ghToken.trim()}>Kaydet</button>
        <button class="btn" type="button" onclick={() => ((ghTokenOpen = false), (ghToken = ''))}>Vazgeç</button>
      </form>
    {/if}
    {@render oops('token')}
  {/if}
</More>

<style>
  .open-box {
    scroll-margin-top: 8px;
  }
  .sub small {
    color: var(--text-3);
    font-size: var(--fs-12-5);
  }
  .ask {
    width: 100%;
    min-height: 64px;
    padding: 10px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-13-5);
    resize: vertical;
  }
  .sub .label {
    display: block;
    margin-bottom: 4px;
    font-weight: 600;
  }
  .text {
    margin: 0;
    max-height: 320px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: inherit;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .text.result {
    max-height: 480px;
    color: var(--text);
  }
  .list {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .item,
  .acts,
  .token {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .acts {
    justify-content: flex-end;
  }
  .what {
    flex: 1 1 210px;
    min-width: 0;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .what b,
  .what small {
    display: block;
  }
  .what b {
    font-size: var(--fs-13);
    font-weight: 600;
  }
  button.what:hover b {
    text-decoration: underline;
  }
  .fresh .what b::after {
    content: ' •';
    color: var(--green);
  }
  .btn.danger {
    color: var(--red);
  }
  .checks {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: var(--fs-13);
  }
  .checks label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .checks input {
    accent-color: var(--accent);
  }
  .token small {
    flex-basis: 100%;
  }
  .token input {
    flex: 1 1 200px;
    max-width: none;
  }
</style>
