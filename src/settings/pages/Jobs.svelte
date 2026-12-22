<script lang="ts">
  // Zody'nin işleri (J1): Zody'ye iş ver + Defter (geçmiş işler ve sonuçları). Veri Rust'ta, DPAPI ile şifreli;
  // sayfa yalnız açılışta ve "jobs-changed" olayında yeniler (yoklama yok). Tam Defter penceresi ve başlatma
  // kartı J2'de (eskize göre); bu sayfa onun sade ilk hâli. GitHub bağlantısı (J3) da burada.
  import { onMount } from 'svelte';
  import ForkReport from './ForkReport.svelte';
  import MergeResult from './MergeResult.svelte';
  import { call, callOrThrow, on } from '../../lib/ipc';
  import { requestAction } from '../../lib/actions';
  import { TEMPLATES } from '../../lib/job-match';
  import { whenLabel, type SavedJob } from '../../lib/small-jobs';
  import { ACTIVE, EFFORTS, GITHUB_FEEDS, LEVELS, MODELS, STATE_NAME, WATCH_CHECKS, githubFeed, type GithubCheck, type GithubFeedKind, type GithubStatus, type JobDetail, type JobEffort, type JobLevel, type JobMeta, type JobModel } from '../../lib/jobs';

  const OPEN_KEY = 'zodyvel.jobs.open';

  let list = $state<JobMeta[]>([]);
  let prompt = $state('');
  let level = $state<JobLevel>('yaz');
  let model = $state<JobModel>('sonnet');
  let effort = $state<JobEffort>('medium');
  let folder = $state<string | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let showArchived = $state(false);
  let open = $state<{ meta: JobMeta; detail: JobDetail } | null>(null);
  let confirmClear = $state(false);

  // J3: GitHub verisi. Durum ağsız okunur; "Bağlantıyı dene" ve depo listesi yalnız tıklanınca ağa çıkar.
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
    await act('zody_github_enable', { on });
    await ghRefresh();
    if (!on) feedKind = 'none';
  }

  // N1: Zody'nin nöbeti. Açılışta günde bir kez, AI'sız bakar; yalnız yeni bir şey varsa sorar.
  async function watchEnable(on: boolean): Promise<void> {
    await act('zody_watch_enable', { on });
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
      error = String(e);
    }
  }

  async function ghForgetToken(): Promise<void> {
    await act('zody_github_token_forget', {});
    ghCheck = null;
    await ghRefresh();
  }

  async function loadRepos(): Promise<void> {
    if (repos) return;
    try {
      repos = await callOrThrow<string[]>('zody_github_repos');
      if (!repo && repos.length) repo = repos[0] ?? '';
    } catch (e) {
      error = String(e);
    }
  }

  function pickFeed(kind: GithubFeedKind): void {
    feedKind = kind;
    if (kind !== 'none') level = 'yaz';
    if (kind !== 'none' && kind !== 'repos') void loadRepos();
  }

  const shown = $derived(list.filter(j => showArchived || !j.archived));
  const archivedCount = $derived(list.filter(j => j.archived).length);

  async function refresh(): Promise<void> {
    list = (await call<JobMeta[]>('jobs_list')) ?? [];
    if (open) {
      const fresh = list.find(j => j.id === open?.meta.id);
      if (!fresh) open = null;
      else if (fresh.state !== open.meta.state || fresh.note !== open.meta.note) void view(fresh.id);
    }
  }

  async function view(id: number): Promise<void> {
    error = null;
    try {
      open = await callOrThrow<{ meta: JobMeta; detail: JobDetail }>('jobs_get', { id });
    } catch (e) {
      error = String(e);
    }
  }

  function takeOpenRequest(): void {
    try {
      const id = Number(localStorage.getItem(OPEN_KEY));
      localStorage.removeItem(OPEN_KEY);
      if (id > 0) void view(id);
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

  // J6: kayıtlı işlerim (şifreli; yalnız açılışta ve değişince okunur).
  let savedJobs = $state<SavedJob[]>([]);
  async function loadSaved(): Promise<void> {
    savedJobs = (await call<SavedJob[]>('jobs_saved_list')) ?? [];
  }

  // J6: "Sıradaki adım" → yapılacaklar (yerel, onaysız güvenli eylem; Bugün'den geri silinir).
  let added = $state<number | null>(null);
  async function addNext(id: number, text: string): Promise<void> {
    error = null;
    try {
      const out = await requestAction('today.todo_add', { text: text.slice(0, 120) }, 'zody');
      if (out.status === 'done') added = id;
      else error = 'Yapılacaklara eklenemedi.';
    } catch (e) {
      error = String(e);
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
      error = String(e);
    } finally {
      busy = false;
    }
  }

  /** J1b: yarıda kalan, olmayan ya da biten işi aynı istekle yeniden başlatır; yeni iş eskisine (parent) bağlanır. */
  async function restart(): Promise<void> {
    if (!open) return;
    const { meta: m, detail: d } = open;
    error = null;
    try {
      const id = await callOrThrow<number>('jobs_start', { req: { prompt: d.prompt, level: m.level, model: m.model, effort: m.effort, folder: d.folder ?? null, github: d.github ?? null, parent: m.id } });
      await refresh();
      void view(id);
    } catch (e) {
      error = String(e);
    }
  }

  async function act(cmd: string, args: Record<string, unknown>): Promise<void> {
    error = null;
    try {
      await callOrThrow(cmd, args);
      await refresh();
    } catch (e) {
      error = String(e);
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
    await act('jobs_clear', {});
  }

  const when = (ms?: number | null) => (ms ? new Date(ms).toLocaleString('tr-TR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }) : '');
  const modelName = (m: JobModel) => MODELS.find(x => x.id === m)?.name ?? m;
  const levelName = (l: JobLevel) => (l === 'calis' ? 'Çalış' : (LEVELS.find(x => x.id === l)?.name ?? l));
</script>

<section class="group">
  <h3>Zody'ye iş ver</h3>
  <div class="row col">
    <textarea class="ask" rows="3" maxlength="20000" placeholder="Ör. Bu haftaki notlarımdan kısa bir durum raporu çıkar" bind:value={prompt} aria-label="İş"></textarea>
  </div>
  <div class="row">
    <span class="tx"><b>İzin</b><small>{LEVELS.find(l => l.id === level)?.hint}</small></span>
    <div class="seg" role="radiogroup" aria-label="İzin seviyesi">
      {#each LEVELS as l (l.id)}
        <button role="radio" aria-checked={level === l.id} class:on={level === l.id} onclick={() => ((level = l.id), l.id !== 'yaz' && (feedKind = 'none'))}>{l.name}</button>
      {/each}
    </div>
  </div>
  {#if level === 'oku'}
    <div class="row">
      <span class="tx"><b>Klasör</b><small class="path">{folder ?? 'Henüz seçilmedi'}</small></span>
      <button class="btn" onclick={pickFolder}>Seç…</button>
    </div>
  {/if}
  {#if gh?.enabled}
    <div class="row">
      <span class="tx"><b>GitHub verisi</b><small>{GITHUB_FEEDS.find(f => f.id === feedKind)?.hint || 'İşe GitHub\'dan okunan bilgi ekle (yalnız okuma).'}</small></span>
      <select class="pick" aria-label="GitHub verisi" value={feedKind} onchange={e => pickFeed(e.currentTarget.value as GithubFeedKind)}>
        {#each GITHUB_FEEDS as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
      </select>
      {#if needsRepo}
        <select class="pick" aria-label="Depo" bind:value={repo} disabled={!repos}>
          {#if !repos}<option value="">Yükleniyor…</option>{/if}
          {#each repos ?? [] as r (r)}<option value={r}>{r}</option>{/each}
        </select>
      {/if}
    </div>
  {/if}
  <div class="row">
    <span class="tx"><b>Model</b><small>İş Claude aboneliğinden harcar (aynı limit).</small></span>
    <select class="pick" aria-label="Model" bind:value={model}>
      {#each MODELS as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
    </select>
    <select class="pick" aria-label="Çaba" bind:value={effort}>
      {#each EFFORTS as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
    </select>
  </div>
  <div class="row">
    <span class="tx"><small>Aynı anda tek iş çalışır, gerisi sıraya girer. Bu işler hiçbir dosyayı değiştiremez ve dışarı bir şey gönderemez.</small></span>
    <button class="btn primary" disabled={busy || !prompt.trim() || (level === 'oku' && !folder) || (needsRepo && !repo)} onclick={start}>Başlat</button>
  </div>
  {#if error}<div class="row"><span class="err">{error}</span></div>{/if}
</section>

{#if open}
  {@const m = open.meta}
  <section class="group">
    <h3>{m.title}</h3>
    <div class="row">
      <span class="tx">
        <b>{STATE_NAME[m.state]}{m.error ? ` · ${m.error}` : ''}</b>
        <small>{levelName(m.level)} · {modelName(m.model)} · {when(m.created)}{m.folderName ? ` · ${m.folderName}` : ''}{m.source ? ` · ${m.source}` : ''}{m.voice ? ' · sesle istendi' : ''}{m.turns ? ` · ${m.turns} tur` : ''}</small>
      </span>
      {#if ACTIVE.includes(m.state)}
        <button class="btn" onclick={() => act('jobs_stop', { id: m.id })}>Durdur</button>
      {:else if !open.detail.merge}
        <button class="btn" onclick={restart}>{m.state === 'done' ? 'Yeniden çalıştır' : 'Yeniden başlat'}</button>
      {/if}
      <button class="btn" onclick={() => (open = null)}>Kapat</button>
    </div>
    <div class="row col">
      <small class="label">İstek</small>
      <pre class="text">{open.detail.prompt}</pre>
    </div>
    {#if open.detail.merge}
      <MergeResult meta={m} plan={open.detail.merge} out={open.detail.mergeOut ?? null} />
      {#if open.detail.result}<div class="row col"><small class="label">Sonuç</small><pre class="text result">{open.detail.result}</pre></div>{/if}
    {:else if open.detail.forks}
      <ForkReport id={m.id} report={open.detail.forks} />
    {:else if open.detail.result}
      <div class="row col">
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
      <div class="row"><span class="tx"><small>Bitince burada görünecek; sen işine devam et.</small></span></div>
    {/if}
  </section>
{/if}

<section class="group">
  <h3>GitHub bağlantısı</h3>
  <div class="row">
    <span class="tx">
      <b>Zody GitHub'ı okuyabilsin</b>
      <small>Kapalıyken hiçbir istek yapılmaz. Açıkken yalnız okur: depolar, forklar, issue ve PR'lar. Yazma, push, PR açma yok.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" aria-label="Zody GitHub erişimi" checked={gh?.enabled ?? false} onchange={e => ghEnable(e.currentTarget.checked)} />
  </div>
  {#if gh?.enabled}
    <div class="row">
      <span class="tx">
        <b>{gh.gh ? 'GitHub CLI ile' : gh.token ? 'Salt okuma token ile' : 'Erişim yok'}</b>
        <small>
          {#if ghCheck?.login}Bağlı: {ghCheck.login}{ghCheck.via === 'token' ? ' (token)' : ' (gh)'}
          {:else if ghCheck?.problem}{ghCheck.problem}
          {:else if gh.gh}Token Zodyvel'e hiç gelmez; GitHub CLI kendi girişini kullanır.
          {:else}GitHub CLI bulunamadı. Kurup terminalde <code>gh auth login</code> de, ya da salt okuma token ekle.{/if}
        </small>
      </span>
      <button class="btn" disabled={ghBusy || (!gh.gh && !gh.token)} onclick={ghTry}>{ghBusy ? 'Deneniyor…' : 'Bağlantıyı dene'}</button>
    </div>
    <div class="row">
      <span class="tx">
        <b>Zody GitHub'ı kendiliğinden kontrol etsin</b>
        <small>Bilgisayar açılınca günde bir kez, AI kullanmadan forklarına bakar. Yeni bir şey yoksa sessiz kalır, varsa "inceleyeyim mi?" diye sorar. Yalnız okur.</small>
      </span>
      <input class="switch" type="checkbox" role="switch" aria-label="Zody'nin nöbeti" checked={gh.watch} onchange={e => watchEnable(e.currentTarget.checked)} />
    </div>
    {#if gh.watch}
      <div class="row">
        <span class="tx">
          <b>Yeni fork bulunca</b>
          <small>İnceleme salt okumadır ve Claude limitini kullanır. Forku projeye eklemek her zaman ayrıca onay ister.</small>
        </span>
        <select class="pick" aria-label="Yeni fork bulunca" value={gh.watchReview ? 'auto' : 'ask'} onchange={e => act('zody_watch_auto_review', { on: e.currentTarget.value === 'auto' }).then(ghRefresh)}>
          <option value="ask">Sor</option>
          <option value="auto">Kendiliğinden incele</option>
        </select>
      </div>
      <div class="row">
        <span class="tx">
          <b>Neye baksın</b>
          <small>Hepsi AI'sız ve aynı bakışta. Push edilmemiş iş yalnız Depolarım'daki yerel klasörlere bakar, ağa çıkmaz.</small>
        </span>
        <span class="checks">
          {#each WATCH_CHECKS as c (c.id)}
            <label><input type="checkbox" checked={gh.watchChecks[c.id]} onchange={e => gh && act('zody_watch_checks', { checks: { ...gh.watchChecks, [c.id]: e.currentTarget.checked } }).then(ghRefresh)} />{c.name}</label>
          {/each}
        </span>
      </div>
    {/if}
    <div class="row">
      <span class="tx">
        <b>Yedek: salt okuma token</b>
        <small>{gh.token ? "Kayıtlı (Windows Kimlik Bilgisi Yöneticisi'nde)." : 'Yalnız fine-grained (github_pat_), izinler: Metadata, Contents, Issues, Pull requests: Read-only. Klasik token kabul edilmez.'}</small>
      </span>
      {#if gh.token}
        <button class="btn danger" onclick={ghForgetToken}>Tokenı sil</button>
      {:else if !ghTokenOpen}
        <button class="btn" onclick={() => (ghTokenOpen = true)}>Token ekle</button>
      {/if}
    </div>
    {#if ghTokenOpen && !gh.token}
      <form class="row" onsubmit={e => (e.preventDefault(), ghSaveToken())}>
        <input class="tokenin" type="password" autocomplete="off" spellcheck="false" placeholder="github_pat_…" aria-label="Salt okuma token" bind:value={ghToken} />
        <button class="btn primary" type="submit" disabled={!ghToken.trim()}>Kaydet</button>
        <button class="btn" type="button" onclick={() => ((ghTokenOpen = false), (ghToken = ''))}>Vazgeç</button>
      </form>
    {/if}
  {/if}
</section>

<section class="group">
  <h3>Kayıtlı işlerim</h3>
  {#each savedJobs as s (s.id)}
    <div class="row">
      <span class="tx">
        <b>{s.name}</b>
        <small>{TEMPLATES[s.template]?.name ?? s.template}{s.repo ? ` · ${s.repo === '*' ? 'tüm depolarım' : s.repo}` : ''}{s.when ? ` · ${whenLabel(s.when)}` : ''} · Zody'ye "{s.name} çalıştır" de</small>
      </span>
      <button class="btn danger" onclick={() => act('jobs_saved_remove', { id: s.id })}>Sil</button>
    </div>
  {:else}
    <div class="row"><span class="tx"><small>Henüz yok. Bir işi başlattıktan sonra Zody'ye "bunu her pazartesi yap" ya da "bunu kaydet" de.</small></span></div>
  {/each}
</section>

<section class="group">
  <h3>Defter</h3>
  {#each shown as j (j.id)}
    <div class="row job" class:fresh={!j.seen && (j.state === 'done' || j.state === 'failed' || j.state === 'interrupted')}>
      <button class="tx open" onclick={() => view(j.id)}>
        <b>{j.pinned ? '📌 ' : ''}{j.warn ? '⚠ ' : ''}{j.title}</b>
        <small>{STATE_NAME[j.state]} · {levelName(j.level)} · {modelName(j.model)} · {when(j.created)}{j.note ? ` · ${j.note}` : ''}{j.archived ? ' · arşivde' : ''}</small>
      </button>
      <button class="btn" onclick={() => act('jobs_pin', { id: j.id, on: !j.pinned })}>{j.pinned ? 'Bırak' : 'Sabitle'}</button>
      {#if !ACTIVE.includes(j.state)}
        <button class="btn" onclick={() => act('jobs_delete', { id: j.id }).then(() => open?.meta.id === j.id && (open = null))}>Sil</button>
      {/if}
    </div>
  {:else}
    <div class="row"><span class="tx"><small>Defter boş. Zody'ye verdiğin işler ve sonuçları burada şifreli durur.</small></span></div>
  {/each}
  <div class="row">
    <span class="tx"><small>Kayıtlar yalnız bu Windows hesabıyla açılır. 90 günden eski işler arşive alınır, silinmez; sabitlenen hiç arşive girmez.</small></span>
    {#if archivedCount}<button class="btn" onclick={() => (showArchived = !showArchived)}>{showArchived ? 'Arşivi gizle' : `Arşiv (${archivedCount})`}</button>{/if}
    {#if list.length}<button class="btn danger" onclick={clearAll}>{confirmClear ? 'Emin misin? Hepsini sil' : 'Defter\'i boşalt'}</button>{/if}
  </div>
</section>

<style>
  .checks {
    display: grid;
    grid-template-columns: auto auto;
    gap: 4px 12px;
    flex-shrink: 0;
    font-size: var(--fs-12);
  }
  .checks label {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .row.col {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .ask {
    width: 100%;
    resize: vertical;
    min-height: 64px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-13-5);
  }
  .tokenin {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    color: var(--text);
    font: inherit;
  }
  .path {
    overflow-wrap: anywhere;
  }
  .label {
    color: var(--text-3);
    font-size: var(--fs-11);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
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
  .open {
    text-align: left;
    background: none;
    border: 0;
    padding: 0;
    color: inherit;
    cursor: pointer;
  }
  .job.fresh .open b::after {
    content: ' •';
    color: var(--green);
  }
</style>
