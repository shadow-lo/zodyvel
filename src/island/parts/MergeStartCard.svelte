<script lang="ts">
  // J5 onay kartı: Defter'de seçilen forkları projenin yanında ayrı bir dalda hazırlama. İş yalnız buradaki Başlat
  // düğmesiyle açılır; "tehlikeli" işaretli fork varsa ayrıca kutu işaretlenmeden düğme açılmaz. Projeye, ana dala ve
  // GitHub'a dokunulmaz (onlar Defter'de ayrı onaylı adımlar). Animasyon yok.
  import { untrack } from 'svelte';
  import { decideMerge } from '../../lib/chat.svelte';
  import type { MergeCard } from '../../lib/chat';
  import { limitWarning } from '../../lib/job-match';
  import { EFFORTS, MODELS, RISK_NAME, openDefter, type JobEffort, type JobModel } from '../../lib/jobs';
  import { dotLimits } from '../../lib/limits';
  import { data } from '../../lib/store.svelte';

  let { messageId, card, slim = false }: { messageId: number; card: MergeCard; slim?: boolean } = $props();

  const PICK_KEY = 'zodyvel.jobs.pick.merge';
  function saved(): { model: JobModel; effort: JobEffort } {
    try {
      const v = JSON.parse(localStorage.getItem(PICK_KEY) ?? 'null');
      if (v && MODELS.some(m => m.id === v.model) && EFFORTS.some(e => e.id === v.effort)) return v;
    } catch {
      // varsayılan
    }
    return { model: 'opus', effort: 'medium' };
  }
  const first = untrack(saved);
  let model = $state<JobModel>(first.model);
  let effort = $state<JobEffort>(first.effort);
  let dangerOk = $state(false);
  let busy = $state(false);

  const danger = $derived(card.ask.forks.some(f => f.risk === 'tehlikeli'));
  const warn = $derived(data.settings.features.planLimit ? limitWarning(dotLimits(data.limits, Date.now())) : null);
  const ready = $derived(!busy && (!danger || dangerOk));

  async function start() {
    if (!ready) return;
    busy = true;
    try {
      localStorage.setItem(PICK_KEY, JSON.stringify({ model, effort }));
    } catch {
      // Seçim hatırlanmasa da iş başlar.
    }
    await decideMerge(messageId, { model, effort, dangerOk });
    busy = false;
  }
</script>

<div class="mc" class:slim data-state={card.state}>
  <span class="what"><b>Forkları ekle</b> · {card.ask.folderName} · ayrı dal, fork kodu çalıştırılmaz</span>
  {#if card.state === 'waiting'}
    {#if !slim}
      <ul class="forks">
        {#each card.ask.forks as f (f.name)}
          <li data-risk={f.risk}><span class="dot" aria-hidden="true"></span>{f.name}{#if f.risk !== 'temiz'} · {RISK_NAME[f.risk]}{/if}</li>
        {/each}
      </ul>
      <div class="opts">
        <select bind:value={model} aria-label="Model">
          {#each MODELS as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        </select>
        <select bind:value={effort} aria-label="Effort">
          {#each EFFORTS as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
        </select>
      </div>
    {:else}
      <span class="note">{card.ask.forks.length} fork{danger ? ' · biri tehlikeli' : ''}</span>
    {/if}
    {#if danger}
      {#if slim}
        <span class="note warn">Tehlikeli fork için adayı büyütüp ayrıca onayla.</span>
      {:else}
        <label class="danger"><input type="checkbox" bind:checked={dangerOk} /> Tehlikeli işaretli forku bilerek ekliyorum</label>
      {/if}
    {/if}
    {#if warn}<span class="note warn">{warn}</span>{/if}
    <div class="acts">
      <button class="no" onclick={() => decideMerge(messageId, null)}>Vazgeç</button>
      <button class="yes" disabled={!ready} onclick={start}>{warn ? 'Yine de başlat' : 'Başlat'}</button>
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
  .mc {
    margin-top: 7px;
    padding: 8px 9px;
    border-radius: 11px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .mc.slim {
    margin-top: 5px;
    padding: 0;
    background: none;
    border: 0;
  }
  .what,
  .note,
  .st,
  .forks,
  .danger {
    font-size: var(--fs-11-5);
    color: var(--text-2);
  }
  .what b {
    color: var(--text);
    font-weight: 600;
  }
  .note.warn,
  .danger {
    color: var(--warn, var(--text));
  }
  .forks {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .forks li {
    --c: var(--green);
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-wrap: anywhere;
  }
  .forks li[data-risk='supheli'] {
    --c: var(--amber);
  }
  .forks li[data-risk='tehlikeli'] {
    --c: var(--red);
    color: var(--red);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
    flex: none;
  }
  .danger {
    display: flex;
    gap: 6px;
    align-items: center;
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
    gap: 6px;
    justify-content: flex-end;
  }
  .mc.slim .acts {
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
