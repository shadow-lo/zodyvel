<script lang="ts">
  // J6 sohbet ekleri: AI'sız kısa rapor satırları, "Sıradaki adım" → yapılacaklara ekle önerisi ve iş kaydetme
  // kartı. Kayıt ve ekleme yalnız buradaki düğmelerle (yazı ya da ses kendi kendine bir şey yapmaz). Animasyon yok.
  import { untrack } from 'svelte';
  import { addTodo, decideSave, decideWatch } from '../../lib/chat.svelte';
  import type { ChatMessage } from '../../lib/chat';
  import { TEMPLATES } from '../../lib/job-match';
  import { EFFORTS, MODELS } from '../../lib/jobs';
  import { whenLabel } from '../../lib/small-jobs';
  import { startTyping } from '../../lib/store.svelte';

  let { m }: { m: ChatMessage } = $props();

  let name = $state(untrack(() => m.save?.name ?? ''));
  const label = (list: { id: string; name: string }[], id: string) => list.find(x => x.id === id)?.name ?? id;
</script>

{#if m.lines?.length}
  <ul class="lines">
    {#each m.lines as l, i (i)}<li>{l}</li>{/each}
  </ul>
{/if}

{#if m.todo}
  <div class="x">
    {#if m.todo.state === 'waiting'}
      <button class="yes" onclick={() => addTodo(m.id)}>Yapılacaklara ekle</button>
    {:else}
      <span class="st">{m.todo.state === 'added' ? 'Yapılacaklara eklendi ✓' : 'Ekleyemedim'}</span>
    {/if}
  </div>
{/if}

{#if m.watch}
  <div class="x">
    {#if m.watch.state === 'waiting'}
      <div class="acts">
        <button class="no" onclick={() => decideWatch(m.id, false)}>Sonra</button>
        <button class="yes" onclick={() => decideWatch(m.id, true)}>İncele</button>
      </div>
    {:else}
      <span class="st">{m.watch.state === 'started' ? 'İnceleme başladı ✓' : m.watch.state === 'later' ? 'Sonraya kaldı' : `Olmadı${m.watch.note ? ` · ${m.watch.note}` : ''}`}</span>
    {/if}
  </div>
{/if}

{#if m.save}
  {@const s = m.save}
  <div class="x card">
    <span class="what">
      <b>{TEMPLATES[s.plan.template].name}</b>{#if s.plan.repo} · {s.plan.repo === '*' ? 'tüm depolarım' : s.plan.repo}{/if} · {label(MODELS, s.model)} · {label(EFFORTS, s.effort)}
      {#if s.when} · {whenLabel(s.when)}{/if}
    </span>
    {#if s.state === 'waiting'}
      <input bind:value={name} maxlength="40" aria-label="Kayıt adı" onfocus={startTyping} />
      {#if s.when}<span class="note">Zamanında kendim başlatmam bir sonraki güncellemede geliyor; şimdilik adıyla çağırman yeter.</span>{/if}
      <div class="acts">
        <button class="no" onclick={() => decideSave(m.id, null)}>Vazgeç</button>
        <button class="yes" disabled={name.trim().length < 2} onclick={() => decideSave(m.id, name)}>Kaydet</button>
      </div>
    {:else}
      <span class="st">{s.state === 'saved' ? `Kaydedildi · ${s.name}` : s.state === 'cancelled' ? 'Vazgeçildi' : `Olmadı${s.note ? ` · ${s.note}` : ''}`}</span>
    {/if}
  </div>
{/if}

<style>
  .lines {
    margin: 6px 0 0;
    padding-left: 16px;
    font-size: var(--fs-11-5);
    color: var(--text-2);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .x {
    margin-top: 7px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    align-items: flex-start;
  }
  .card {
    padding: 8px 9px;
    border-radius: 11px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    align-items: stretch;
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
  input {
    font: inherit;
    font-size: var(--fs-12);
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 3px 6px;
  }
  .acts {
    display: flex;
    gap: 6px;
    justify-content: flex-end;
  }
  button {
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
</style>
