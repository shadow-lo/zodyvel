<script lang="ts">
  // J5: forkları ayrı dalda hazırlama sonucu (Defter). Dört karar: Dalı göster / Ana dala al / PR hazırla / Vazgeç.
  // Ana dala alma ve PR (push) geri alınamaz sayılır: her biri burada ayrı bir "Evet" ister; tehlikeli fork varsa
  // ayrıca kutu işaretlenir. Rust aynı koşulları yeniden denetler. Animasyon yok.
  import { callOrThrow } from '../../lib/ipc';
  import type { JobMeta, MergeOut, MergePlan } from '../../lib/jobs';

  let { meta, plan, out }: { meta: JobMeta; plan: MergePlan; out: MergeOut | null } = $props();

  let confirm = $state<'apply' | 'pr' | 'drop' | null>(null);
  let dangerOk = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const danger = $derived(plan.forks.some(f => f.risk === 'tehlikeli'));
  const ready = $derived(meta.state === 'done' && out?.stage === 'ready' && out.merged.length > 0);
  // Yarıda kalan/olmayan işte dal kalmış olabilir: yalnız temizlik.
  const leftover = $derived(['failed', 'interrupted', 'stopped'].includes(meta.state) && out?.stage !== 'dropped');

  const STAGE: Record<MergeOut['stage'], string> = $derived({
    ready: 'Dal hazır; karar senin.',
    applied: `${plan.baseBranch} dalına alındı.`,
    pushed: 'Dal GitHub\'a gönderildi; PR\'ı açılan sayfadan sen oluşturursun.',
    dropped: 'Vazgeçildi; ayrı dal silindi, projene dokunulmadı.',
  });

  function ask(what: 'apply' | 'pr' | 'drop'): void {
    error = null;
    dangerOk = false;
    confirm = what;
  }

  async function run(): Promise<void> {
    if (!confirm) return;
    const cmd = { apply: 'jobs_merge_apply', pr: 'jobs_merge_pr', drop: 'jobs_merge_drop' }[confirm];
    busy = true;
    error = null;
    try {
      await callOrThrow(cmd, confirm === 'drop' ? { id: meta.id } : { id: meta.id, dangerOk });
      confirm = null;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function show(): Promise<void> {
    error = null;
    try {
      await callOrThrow('jobs_merge_show', { id: meta.id });
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="row col">
  <small class="label">Ayrı dal</small>
  <code class="branch">{plan.branch}</code>
  <small class="sum">{plan.base} · taban {plan.baseBranch}{out?.stat ? ` · ${out.stat}` : ''}</small>
  {#if out}
    <p class="lead">{out.merged.length ? STAGE[out.stage] : 'Hiçbir fork eklenemedi; ayrı dal silindi, projene dokunulmadı.'}</p>
    {#if out.merged.length}
      <ul class="list" aria-label="Alınan forklar">
        {#each out.merged as name (name)}
          {@const risk = plan.forks.find(f => f.name === name)?.risk}
          <li data-risk={risk}>{name}{out.byAi.includes(name) ? ' · çakışma AI ile çözüldü' : ''}{risk === 'tehlikeli' ? ' · tehlikeli işaretli' : ''}</li>
        {/each}
      </ul>
    {/if}
    {#if out.skipped.length}
      <ul class="list skip" aria-label="Atlananlar">
        {#each out.skipped as s (s.name)}<li>{s.name} · atlandı ({s.why})</li>{/each}
      </ul>
    {/if}
    {#if out.commits.length}
      <details>
        <summary>Commitler ({out.commits.length})</summary>
        <ul class="list mono">{#each out.commits as c, i (i)}<li>{c}</li>{/each}</ul>
      </details>
    {/if}
  {/if}
</div>

{#if ready}
  {#if confirm}
    <div class="row col confirm" role="alertdialog" aria-label="Onay">
      <b>
        {#if confirm === 'apply'}Dal {plan.baseBranch} dalına alınsın mı? Yalnız ileri sarma yapılır; projede kaydedilmemiş değişiklik varsa durur.
        {:else if confirm === 'pr'}Dal senin git girişinle GitHub'a ({plan.base}) gönderilsin mi? Sonra PR sayfası açılır, PR'ı sen oluşturursun.
        {:else}Ayrı dal ve klasörü silinsin mi? Projene hiç dokunulmadı.{/if}
      </b>
      {#if danger && confirm !== 'drop'}
        <label class="danger"><input type="checkbox" bind:checked={dangerOk} /> Tehlikeli işaretli fork içerdiğini biliyorum</label>
      {/if}
      <div class="acts">
        <button class="btn" disabled={busy} onclick={() => (confirm = null)}>Hayır</button>
        <button class="btn primary" disabled={busy || (danger && confirm !== 'drop' && !dangerOk)} onclick={run}>
          {busy ? 'Yapıyorum…' : confirm === 'apply' ? 'Evet, ana dala al' : confirm === 'pr' ? 'Evet, gönder' : 'Evet, vazgeç'}
        </button>
      </div>
    </div>
  {:else}
    <div class="row acts">
      <button class="btn" onclick={show}>Dalı göster</button>
      <button class="btn" onclick={() => ask('apply')}>Ana dala al</button>
      <button class="btn" onclick={() => ask('pr')}>PR hazırla</button>
      <button class="btn" onclick={() => ask('drop')}>Vazgeç</button>
    </div>
  {/if}
{:else if leftover}
  <div class="row">
    <span class="tx"><small>İş bitmeden kaldıysa yarım dal kalmış olabilir.</small></span>
    {#if confirm === 'drop'}
      <button class="btn" disabled={busy} onclick={() => (confirm = null)}>Hayır</button>
      <button class="btn primary" disabled={busy} onclick={run}>Evet, temizle</button>
    {:else}
      <button class="btn" onclick={() => ask('drop')}>Temizle</button>
    {/if}
  </div>
{/if}
{#if error}<div class="row"><span class="err">{error}</span></div>{/if}

<style>
  .row.col {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .label {
    color: var(--text-3);
    font-size: var(--fs-11);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .branch {
    font-size: var(--fs-12);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .sum {
    color: var(--text-3);
  }
  .lead {
    margin: 0;
    font-size: var(--fs-12);
    color: var(--text);
  }
  .list {
    margin: 0;
    padding-left: 16px;
    font-size: var(--fs-12);
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .list li[data-risk='tehlikeli'] {
    color: var(--red);
  }
  .list.skip {
    color: var(--amber);
  }
  .list.mono {
    font-family: var(--font-mono, monospace);
    font-size: var(--fs-11);
  }
  details summary {
    cursor: pointer;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .confirm {
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--amber) 45%, transparent);
    background: color-mix(in srgb, var(--amber) 8%, transparent);
    font-size: var(--fs-12);
  }
  .danger {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--red);
  }
</style>
