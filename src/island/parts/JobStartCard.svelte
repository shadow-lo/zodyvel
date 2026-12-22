<script lang="ts">
  // J2 başlatma kartı: Zody'nin "şunu anladım" önerisi. İş yalnız buradaki Başlat düğmesiyle açılır (yazı ya da ses
  // iş başlatamaz). Model, effort ve gerekiyorsa depo burada değişir; seçim şablon başına hatırlanır. Limit azsa
  // (J1b koruması) uyarır ve düğme "Yine de başlat" olur; J7: yanında "Limit açılınca başlat" (Rust bekletir) ve iki hesap
  // varsa hesap seçimi (otomatik: daha boş olan). Animasyon yok; yalnız bekleyen kartta depo listesi bir kez okunur.
  // S2: cümle sesle geldiyse kart duyulan sözü gösterir (tanıma yanılabilir); Başlat'a yine yalnız fare/klavye basar,
  // iş Defter'e "sesle istendi" diye ve yalnız Yaz seviyesinde yazılır (Rust `voice_rule`).
  import { onMount, untrack } from 'svelte';
  import { call } from '../../lib/ipc';
  import { decideJob, quickReportNow } from '../../lib/chat.svelte';
  import type { JobCard } from '../../lib/chat';
  import { ALL_REPOS, guessRepo, limitWarning, needsRepo, TEMPLATES, wantsAllRepos } from '../../lib/job-match';
  import { EFFORTS, MODELS, openDefter, type GithubStatus, type JobEffort, type JobModel } from '../../lib/jobs';
  import { dotLimits } from '../../lib/limits';
  import { data, openSettings } from '../../lib/store.svelte';

  let { messageId, card, slim = false }: { messageId: number; card: JobCard; slim?: boolean } = $props();

  const tpl = $derived(TEMPLATES[card.plan.template]);
  const PICK_KEY = (id: string) => `zodyvel.jobs.pick.${id}`;
  function saved(): { model: JobModel; effort: JobEffort } | null {
    try {
      const v = JSON.parse(localStorage.getItem(PICK_KEY(card.plan.template)) ?? 'null');
      return v && MODELS.some(m => m.id === v.model) && EFFORTS.some(e => e.id === v.effort) ? v : null;
    } catch {
      return null;
    }
  }
  const first = untrack(() => card.plan.pick ?? saved() ?? { model: TEMPLATES[card.plan.template].model, effort: TEMPLATES[card.plan.template].effort });
  let model = $state<JobModel>(first.model);
  let effort = $state<JobEffort>(first.effort);
  let repo = $state(untrack(() => card.plan.repo));
  let repos = $state<string[]>([]);
  let github = $state<GithubStatus | null>(null);
  let busy = $state(false);

  const wantsGithub = $derived(tpl.feed !== null);
  const repoNeeded = $derived(needsRepo(card.plan));
  const githubOff = $derived(wantsGithub && github !== null && !github.enabled);
  const warn = $derived(data.settings.features.planLimit ? limitWarning(dotLimits(data.limits, Date.now())) : null);
  // J7: ikinci hesap yalnız ayar klasörü biliniyorsa seçilebilir (Rust da aynı kuralla seçer).
  const accounts = $derived(data.settings.features.planLimit ? data.limits.filter(a => a.slot === 1 || a.dir.trim() !== '') : []);
  let account = $state<0 | 1 | 2>(0);
  const accName = (a: { slot: 1 | 2; label: string }) => a.label || `${a.slot}. hesap`;
  const ready = $derived(!busy && !githubOff && (!repoNeeded || repo !== ''));

  onMount(() => {
    if (card.state !== 'waiting' || !wantsGithub) return;
    void (async () => {
      github = (await call<GithubStatus>('zody_github_status')) ?? null;
      if (!github?.enabled || !repoNeeded) return;
      repos = (await call<string[]>('zody_github_repos')) ?? [];
      if (!repo) repo = guessRepo(card.plan.ask, repos) || (card.plan.template === 'forks' && wantsAllRepos(card.plan.ask) ? ALL_REPOS : '');
    })();
  });

  // J6: AI'sız kısa rapor (limit harcamaz); bir kez basılır, kart AI'lı rapor için açık kalır.
  let quick = $state(false);
  async function quickNow() {
    quick = true;
    await quickReportNow();
  }

  async function start(afterReset = false) {
    if (!ready) return;
    busy = true;
    try {
      localStorage.setItem(PICK_KEY(card.plan.template), JSON.stringify({ model, effort }));
    } catch {
      // Seçim hatırlanmasa da iş başlar.
    }
    await decideJob(messageId, card.plan, { model, effort, repo, account, afterReset });
    busy = false;
  }
</script>

<div class="jc" class:slim data-state={card.state}>
  <span class="what"><b>{card.plan.saved ?? tpl.name}</b>{#if repo && repoNeeded} · {repo === ALL_REPOS ? 'tüm depolarım' : repo}{/if} · tahminen {tpl.eta} · araç yok, yalnız yazar</span>
  {#if card.state === 'waiting'}
    {#if card.via === 'voice'}<span class="note heard">Sesle duyduğum: “{card.plan.ask}” · yanlışsa Vazgeç, yazarak söyle.</span>{/if}
    {#if !slim}
      <div class="opts">
        {#if repoNeeded && !githubOff}
          <select bind:value={repo} aria-label="Depo">
            <option value="">Depo seç…</option>
            {#if card.plan.template === 'forks'}<option value={ALL_REPOS}>Tüm depolarım</option>{/if}
            {#if repo && repo !== ALL_REPOS && !repos.includes(repo)}<option value={repo}>{repo}</option>{/if}
            {#each repos as r (r)}<option value={r}>{r}</option>{/each}
          </select>
        {/if}
        <select bind:value={model} aria-label="Model">
          {#each MODELS as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        </select>
        <select bind:value={effort} aria-label="Effort">
          {#each EFFORTS as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
        </select>
        {#if accounts.length > 1}
          <select bind:value={account} aria-label="Hesap">
            <option value={0}>Hesap: daha boş olan</option>
            {#each accounts as a (a.slot)}<option value={a.slot}>{accName(a)}</option>{/each}
          </select>
        {/if}
      </div>
    {/if}
    {#if githubOff}
      <span class="note">Bunun için GitHub erişimim kapalı. <button class="link" onclick={openSettings}>Ayarlar'da aç</button></span>
    {:else if slim && repoNeeded && !repo}
      <span class="note">Depoyu seçmek için adayı büyüt.</span>
    {/if}
    {#if warn}<span class="note warn">{warn}</span>{/if}
    <div class="acts">
      <button class="no" onclick={() => decideJob(messageId, card.plan, null)}>Vazgeç</button>
      {#if card.plan.template === 'report'}<button class="no" disabled={quick} title="Claude limitini harcamaz: yalnız depo sayıları" onclick={quickNow}>Hemen kısa rapor</button>{/if}
      {#if warn}<button class="no" disabled={!ready} title="Limitin açılınca (ya da öbür hesap boşsa hemen) başlarım" onclick={() => start(true)}>Limit açılınca başlat</button>{/if}
      <button class="yes" disabled={!ready} onclick={() => start()}>{warn ? 'Yine de başlat' : 'Başlat'}</button>
    </div>
  {:else if card.state === 'started'}
    <span class="st">Başladı · <button class="link" onclick={() => card.jobId && openDefter(card.jobId)}>Defter'de aç</button></span>
  {:else if card.state === 'cancelled'}
    <span class="st">Vazgeçildi</span>
  {:else}
    <span class="st">Olmadı{card.note ? ` · ${card.note}` : ''}</span>
  {/if}
</div>

<style>
  .jc {
    margin-top: 7px;
    padding: 8px 9px;
    border-radius: 11px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .jc.slim {
    margin-top: 5px;
    padding: 0;
    background: none;
    border: 0;
  }
  .what,
  .note,
  .st {
    font-size: var(--fs-11-5);
    color: var(--text-2);
  }
  .what b {
    color: var(--text);
    font-weight: 600;
  }
  .note.heard {
    color: var(--text-3);
    overflow-wrap: anywhere;
  }
  .note.warn {
    color: var(--warn, var(--text));
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  select {
    font: inherit;
    font-size: var(--fs-11-5);
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 2px 4px;
    max-width: 100%;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    justify-content: flex-end;
  }
  .jc.slim .acts {
    justify-content: flex-start;
  }
  .acts button {
    height: 26px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: var(--fs-12);
  }
  .no {
    color: var(--text-2);
    background: var(--surface-2);
  }
  .no:hover {
    background: var(--surface-3);
  }
  .yes {
    color: var(--primary-ink);
    background: var(--primary-bg);
    font-weight: 600;
  }
  .yes:hover:not(:disabled) {
    background: var(--primary-bg-hover);
  }
  .yes:disabled {
    opacity: 0.5;
  }
  .link {
    padding: 0;
    background: none;
    color: var(--text);
    text-decoration: underline;
    font: inherit;
  }
</style>
