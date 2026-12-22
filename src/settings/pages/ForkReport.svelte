<script lang="ts">
  // J4: fork analizi sonucu (Defter). Riskliler üstte ve kırmızı/kehribar; kurallı işaretler AI notundan ayrı
  // gösterilir (AI yanılsa da işaret kalır). Bağlantılar Rust'ta Defter'deki doğrulanmış adlardan kurulur.
  // Animasyon yok; liste bir kez çizilir.
  // J5: seçim kutuları + "Projeye ekle". Buradan hiçbir şey başlamaz: Rust seçimi ve proje klasörünü doğrular,
  // adaya onay kartı yollar; iş yalnız o kartın Başlat düğmesiyle açılır.
  import { call, callOrThrow } from '../../lib/ipc';
  import { IMPORTANCE_NAME, RISK_NAME, type ForkEntry, type ForkReport } from '../../lib/jobs';

  let { id, report }: { id: number; report: ForkReport } = $props();
  let error = $state<string | null>(null);
  let showUnchanged = $state(false);
  let picked = $state<string[]>([]);
  let asking = $state(false);
  let asked = $state(false);

  const risky = $derived(report.forks.filter(f => f.risk !== 'temiz'));
  const clean = $derived(report.forks.filter(f => f.risk === 'temiz'));
  const pickedBase = $derived(report.forks.find(f => f.name === picked[0])?.base ?? null);
  const MAX_PICK = 8;

  const folderKey = (base: string) => `zodyvel.jobs.repoFolder.${base}`;
  let folder = $state<string | null>(null);
  $effect(() => {
    if (!pickedBase) return;
    try {
      folder = localStorage.getItem(folderKey(pickedBase));
    } catch {
      folder = null;
    }
  });

  function toggle(f: ForkEntry): void {
    asked = false;
    if (picked.includes(f.name)) picked = picked.filter(n => n !== f.name);
    else if (picked.length < MAX_PICK && (!pickedBase || pickedBase === f.base)) picked = [...picked, f.name];
  }

  async function chooseFolder(): Promise<boolean> {
    const p = await call<string | null>('jobs_pick_folder');
    if (!p || !pickedBase) return false;
    folder = p;
    try {
      localStorage.setItem(folderKey(pickedBase), p);
    } catch {
      // Hatırlanmasa da bu sefer kullanılır.
    }
    return true;
  }

  async function addToProject(): Promise<void> {
    error = null;
    if (!picked.length) return;
    if (!folder && !(await chooseFolder())) return;
    asking = true;
    try {
      await callOrThrow('jobs_merge_ask', { source: id, forks: picked, folder });
      asked = true;
    } catch (e) {
      error = String(e);
    } finally {
      asking = false;
    }
  }

  async function open(f: ForkEntry, diff: boolean): Promise<void> {
    error = null;
    try {
      await callOrThrow('jobs_fork_link', { id, fork: f.name, diff });
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="row col">
  <div class="honest" role="note">
    <b>Antivirüs değildir.</b> Kurallı tarama + AI incelemesi. Fork kodu indirilmedi, derlenmedi, çalıştırılmadı; yalnız GitHub'daki fark okundu.
    {#if !report.ai && report.forks.length}<br />AI notu okunamadı; aşağıdakiler yalnız kurallı tarama.{/if}
  </div>
  <small class="sum">
    {report.repos.join(', ') || 'Depo yok'} · {report.listed} fork · {report.forks.length} değişiklik içeriyor{report.unscanned.length ? ` · ${report.unscanned.length} taranamadı` : ''}
  </small>
  {#if report.summary}<p class="lead">{report.summary}</p>{/if}
</div>

{#snippet fork(f: ForkEntry)}
  <div class="fork" data-risk={f.risk}>
    <div class="head">
      <input
        type="checkbox"
        class="pick"
        aria-label={`${f.name} forkunu seç`}
        checked={picked.includes(f.name)}
        disabled={!picked.includes(f.name) && (picked.length >= MAX_PICK || (pickedBase !== null && pickedBase !== f.base))}
        onchange={() => toggle(f)}
      />
      <span class="dot" aria-hidden="true"></span>
      <b class="name">{f.name}</b>
      <span class="tag risk">{RISK_NAME[f.risk]}</span>
      <span class="tag">{IMPORTANCE_NAME[f.importance]}</span>
      {#if f.difficulty}<span class="tag soft">alması {f.difficulty}</span>{/if}
    </div>
    {#if f.summary}<p class="txt">{f.summary}</p>{/if}
    {#if f.reason}<p class="txt dim">{f.reason}</p>{/if}
    {#if f.flags.length}
      <ul class="flags" aria-label="Kurallı işaretler">
        {#each f.flags as fl, i (i)}
          <li class:danger={fl.sev === 'danger'}>{fl.note}{#if fl.file} <code>{fl.file}</code>{/if}</li>
        {/each}
      </ul>
    {/if}
    <div class="foot">
      <small>önde {f.ahead} · geride {f.behind} · {f.files} dosya (+{f.add} −{f.del}){f.byAi ? '' : ' · AI notu yok'}</small>
      <button class="btn" onclick={() => open(f, true)}>Farkı gör</button>
      <button class="btn" onclick={() => open(f, false)}>GitHub'da aç</button>
    </div>
  </div>
{/snippet}

{#if risky.length}
  <div class="row col">
    <small class="label warn">Dikkat ({risky.length})</small>
    {#each risky as f (f.name)}{@render fork(f)}{/each}
  </div>
{/if}
{#if clean.length}
  <div class="row col">
    <small class="label">Temiz görünenler ({clean.length})</small>
    {#each clean as f (f.name)}{@render fork(f)}{/each}
  </div>
{/if}
{#if report.unchanged.length}
  <div class="row">
    <span class="tx">
      <b>Değişiklik yok ({report.unchanged.length})</b>
      <small>Ana dalın önünde commit'i olmayan forklar; AI'a gönderilmedi.{#if showUnchanged}<br />{report.unchanged.join(', ')}{/if}</small>
    </span>
    <button class="btn" onclick={() => (showUnchanged = !showUnchanged)}>{showUnchanged ? 'Gizle' : 'Göster'}</button>
  </div>
{/if}
{#if report.unscanned.length}
  <div class="row"><span class="tx"><b>Taranamadı ({report.unscanned.length})</b><small>Karşılaştırma sınırı ya da GitHub hatası: {report.unscanned.join(', ')}</small></span></div>
{/if}
{#if report.forks.length}
  <div class="row add">
    <span class="tx">
      <b>Seçtiklerini projeye ekle{picked.length ? ` (${picked.length})` : ''}</b>
      <small>
        {#if asked}Onay kartı adada, Zody sohbetinde seni bekliyor.
        {:else if picked.length}Ayrı bir dalda hazırlarım; ana dalına ve GitHub'a ayrıca sorarım. Proje klasörü: {folder ?? 'henüz seçilmedi'}{#if folder} · <button class="link" onclick={chooseFolder}>Değiştir</button>{/if}
        {:else}Yukarıdan fork seç (en çok {MAX_PICK}, aynı projeden).{/if}
      </small>
    </span>
    <button class="btn primary" disabled={!picked.length || asking || asked} onclick={addToProject}>{asking ? 'Bakıyorum…' : 'Projeye ekle'}</button>
  </div>
{/if}
{#if report.next}
  <div class="row"><span class="tx"><b>Sıradaki adım</b><small>{report.next}</small></span></div>
{/if}
{#if error}<div class="row"><span class="err">{error}</span></div>{/if}

<style>
  .row.col {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .honest {
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--amber) 45%, transparent);
    background: color-mix(in srgb, var(--amber) 10%, transparent);
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .sum {
    color: var(--text-3);
  }
  .lead,
  .txt {
    margin: 0;
    font-size: var(--fs-12);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .txt.dim {
    color: var(--text-2);
  }
  .label {
    color: var(--text-3);
    font-size: var(--fs-11);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .label.warn {
    color: var(--red);
  }
  .fork {
    --c: var(--green);
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
  }
  .fork[data-risk='supheli'] {
    --c: var(--amber);
    border-color: color-mix(in srgb, var(--amber) 45%, transparent);
  }
  .fork[data-risk='tehlikeli'] {
    --c: var(--red);
    border-color: color-mix(in srgb, var(--red) 60%, transparent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .pick {
    margin: 0;
    accent-color: var(--accent);
  }
  .link {
    padding: 0;
    background: none;
    color: var(--text);
    text-decoration: underline;
    font: inherit;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
    flex: none;
  }
  .name {
    overflow-wrap: anywhere;
  }
  .tag {
    font-size: var(--fs-11);
    padding: 1px 7px;
    border-radius: 999px;
    border: 1px solid var(--line-strong);
    color: var(--text-2);
  }
  .tag.risk {
    color: var(--c);
    border-color: color-mix(in srgb, var(--c) 50%, transparent);
  }
  .tag.soft {
    border-style: dashed;
  }
  .flags {
    margin: 0;
    padding-left: 16px;
    font-size: var(--fs-12);
    color: var(--amber);
  }
  .flags li.danger {
    color: var(--red);
  }
  .flags code {
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .foot small {
    flex: 1;
    color: var(--text-3);
  }
</style>
