<script lang="ts">
  // Gelenler (K4; design/tema-kokpit.html "Gelenler yalnız Kokpit'te"). Sen başka işteyken biten ya da duran
  // oturumlar ve verdiğin onaylar, en yeni üstte, kısa özetle (ne dedi, kaç dosya, ne kadar sürdü). Filtre:
  // Hepsi / Bitenler / Onaylar / Hatalar. "Aç" o oturumun AI ayrıntısına gider, "Tamam" okundu sayar.
  // Sayfa açıkken gelen her şey görülmüş sayılır: haptaki rozet ve üst çubuktaki sayı düşer. Kaynak yalnız
  // bellekte (lib/cockpit.svelte.ts). Hareket yok: satırlar düz liste, renk yalnız noktada.
  import { inboxOf, inboxTitle, inboxWhen, type InboxFilter } from '../../lib/cockpit';
  import { cockpit, markRead, markSeen } from '../../lib/cockpit.svelte';
  import { data, type IslandContext } from '../../lib/store.svelte';

  interface Props {
    ctx: IslandContext;
    /** Oturumun AI ayrıntısını aç. */
    onsession: (id: string) => void;
  }
  let { ctx, onsession }: Props = $props();

  const FILTERS: readonly { id: InboxFilter; label: string }[] = [
    { id: 'all', label: 'Hepsi' },
    { id: 'done', label: 'Bitenler' },
    { id: 'approval', label: 'Onaylar' },
    { id: 'error', label: 'Hatalar' },
  ];
  const TONE = { done: 'var(--st-done)', error: 'var(--st-error)', approval: 'var(--st-approval)' } as const;

  let filter = $state<InboxFilter>('all');
  const now = $derived(Math.max(data.minute, Date.now()));
  const read = $derived(new Set(cockpit.read));
  const list = $derived(inboxOf(cockpit.log, filter));
  const unread = $derived(cockpit.log.filter(e => e.kind !== 'approval' && !read.has(e.key)));
  const live = $derived(new Set(ctx.agents.map(a => a.id)));

  // Açıkken gelen her şey görüldü (rozet düşer); kayıt büyüdükçe yeniden.
  $effect(() => {
    void cockpit.log.length;
    markSeen();
  });

  function open(session: string, key: string) {
    markRead([key]);
    onsession(session);
  }
</script>

<div class="inbox">
  <div class="head">
    <div class="filt" role="tablist" aria-label="Gelenler filtresi">
      {#each FILTERS as f (f.id)}
        <button class="chip" class:on={filter === f.id} role="tab" aria-selected={filter === f.id} onclick={() => (filter = f.id)}>{f.label}</button>
      {/each}
    </div>
    <span class="count">{unread.length ? `${unread.length} okunmamış` : 'Hepsi okundu'}</span>
    {#if unread.length > 1}
      <button class="btn ghost" onclick={() => markRead(unread.map(e => e.key))}>Hepsi tamam</button>
    {/if}
  </div>

  {#if list.length}
    <ul class="list">
      {#each list as e (e.key)}
        {@const done = e.kind === 'approval' || read.has(e.key)}
        <li class="row" class:read={done}>
          <span class="dot" style:--c={TONE[e.kind]}></span>
          <div class="body">
            <span class="h">{inboxTitle(e)}<i>{inboxWhen(e, now)}</i></span>
            <span class="b">
              {#if e.kind === 'error'}Hata: {/if}{e.text || 'Özet yok'}{#if e.files}<em>· {e.files}</em>{/if}
            </span>
          </div>
          <span class="a">
            {#if e.session && live.has(e.session)}
              <button class="btn" class:pri={!done} onclick={() => open(e.session, e.key)}>Aç</button>
            {/if}
            {#if !done}
              <button class="btn" onclick={() => markRead([e.key])}>Tamam</button>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="empty">
      <b>{filter === 'all' ? 'Henüz gelen yok' : 'Bu filtrede bir şey yok'}</b>
      <span>Sen başka işteyken biten oturumlar, hatalar ve verdiğin onaylar burada iz bırakır.</span>
    </div>
  {/if}
</div>

<style>
  .inbox {
    height: calc(100% - var(--bar-h, 36px));
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 4px 14px 12px;
    min-height: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .filt {
    display: flex;
    gap: 4px;
  }
  .chip {
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    font-size: var(--fs-12);
    color: var(--text-2);
    background: transparent;
  }
  .chip:hover {
    background: var(--surface-2);
  }
  .chip.on {
    color: var(--text);
    font-weight: 600;
    background: var(--surface-3);
  }
  .count {
    margin-left: auto;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
  }
  .list {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
  }
  .row {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 12px;
    align-items: center;
    padding: 9px 12px;
    border-radius: 12px;
    background: var(--surface-2);
  }
  .row.read {
    opacity: 0.55;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
  }
  .body {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .h {
    font-size: var(--fs-13);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .h i {
    font-style: normal;
    font-weight: 400;
    margin-left: 6px;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
  }
  .b {
    font-size: var(--fs-12);
    line-height: 1.4;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .b em {
    font-style: normal;
    margin-left: 6px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .a {
    display: flex;
    gap: 6px;
  }
  .btn {
    flex: none;
    white-space: nowrap;
    height: 26px;
    padding: 0 11px;
    border-radius: 8px;
    font-size: var(--fs-12);
    font-weight: 600;
    color: var(--text);
    background: var(--surface-3);
  }
  .btn:hover {
    background: var(--line-strong);
  }
  .btn.ghost {
    height: 24px;
    background: transparent;
    color: var(--text-2);
  }
  .btn.pri {
    background: var(--accent);
    color: var(--on-accent);
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    text-align: center;
    font-size: var(--fs-12);
    color: var(--text-3);
  }
  .empty b {
    font-size: var(--fs-13);
    color: var(--text);
  }
</style>
