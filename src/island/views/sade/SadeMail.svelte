<script lang="ts">
  // Sade › Mail: bütün hesaplardan en yeni üç ileti, sağda okunmamış sayısı ve yeni mail; satıra basınca metni.
  // Önizleme okundu yapmaz. Yazma ve yanıt Gmail'de açılır (Mail sekmesiyle aynı eylemler).
  import './sade.css';
  import { initials } from '../../../lib/format';
  import { ago, agoText, brokenAccounts, countText, type SourceItem } from '../../../lib/sources';
  import { hub, sourceAction, sourcePreview, sourceState } from '../../../lib/sources.svelte';
  import { data } from '../../../lib/store.svelte';
  import Crew from '../../../mascot/Crew.svelte';

  const src = $derived(sourceState('mail'));
  const slot = $derived((src.accounts?.find(a => a.status === 'ok') ?? src.accounts?.[0])?.slot);
  const now = $derived(Math.max(data.minute, Date.now()));
  /** Öteki hesaplar çalışırken bozulan hesap. */
  const broken = $derived(brokenAccounts(src).map(a => `${a.address}: ${a.error ?? 'Bağlantıda sorun var'}`).join('\n'));

  /** Okunan ileti anlık görüntüdür: listeden düşse de metni açık kalır. */
  let open = $state.raw<SourceItem | null>(null);
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);
  // Hata yazısı üçüncü satırın yerini alır, ekran taşmaz.
  const list = $derived([...src.items].sort((a, b) => b.timeMs - a.timeMs).slice(0, error ? 2 : 3));
  function read(item: SourceItem) {
    open = item;
    text = error = null;
    void sourcePreview('mail', item.id).then(r => {
      if (open?.id !== item.id) return;
      if ('text' in r) text = r.text || '(metin yok)';
      else error = r.error;
    });
  }
  // Bildirimden ya da başka ekrandan gelen ileti.
  $effect(() => {
    const id = hub.mailFocus;
    if (!id) return;
    hub.mailFocus = null;
    const item = src.items.find(i => i.id === id);
    if (item) read(item);
  });
  async function act(id: string, action: 'open' | 'mark_read') {
    error = await sourceAction('mail', id, action);
    if (!error && action === 'mark_read') open = null;
  }
</script>

{#snippet side()}
  {#if broken}<span class="warn" role="img" aria-label={broken} title={broken}>!</span>{/if}
  {#if slot !== undefined}
    <button class="btn round" aria-label="Yeni mail" title="Yeni mail" onclick={() => act(`${slot}:compose`, 'open')}><svg class="pen" viewBox="0 0 24 24" aria-hidden="true"><path d="m5 19 .9-3.9L15.8 5.2a1.9 1.9 0 0 1 2.7 0l.3.3a1.9 1.9 0 0 1 0 2.7L8.9 18.1Z" /></svg></button>
  {/if}
{/snippet}

<div class="sd">
  {#if open}
    {@const m = open}
    <div class="head">
      <button class="btn round" aria-label="Geri" onclick={() => ((open = null), (error = null))}>‹</button>
      <span class="box32" aria-hidden="true">{initials(m.title)}</span>
      <span class="who"><b class="cut" title={m.summary}>{m.summary}</b><span class="cut">{`${m.title}, ${agoText(m.timeMs, now)}`}</span></span>
    </div>
    <p class="text" class:err={error} data-scroll>{error ?? text ?? 'Yükleniyor…'}</p>
    <div class="acts">
      {#if m.unread}<button class="btn" onclick={() => act(m.id, 'mark_read')}>Okundu yap</button>{/if}
      <button class="btn" onclick={() => act(m.id, 'open')}>Gmail'de aç</button>
    </div>
  {:else if list.length}
    <div class="cols">
      <div class="list">
        {#each list as m (m.id)}
          <button class="li" class:seen={!m.unread} title={m.summary} onclick={() => read(m)}>
            <span class="box32" aria-hidden="true">{initials(m.title)}</span>
            <span class="tx"><span class="top"><b class="cut">{m.title}</b><span class="t">{ago(m.timeMs, now)}</span></span><span class="cut sub">{m.summary}</span></span>
          </button>
        {/each}
        {#if error}<p class="none err cut" title={error}>{error}</p>{/if}
      </div>
      <div class="side">
        <span class="count"><b>{countText(src.badge)}</b>yeni</span>
        {@render side()}
      </div>
    </div>
  {:else if src.status === 'ok'}
    <div class="empty">
      <Crew who="mail" mood="done" size={64} />
      <span class="tx"><b>Yeni mail yok</b><span class:err={error}>{error ?? 'Hepsini okudun.'}</span></span>
      <span class="near">{@render side()}</span>
    </div>
  {:else}
    <p class="none">{src.status === 'connecting' ? 'Bağlanıyor…' : (src.error ?? 'Yeni mail yok.')}</p>
  {/if}
</div>

<style>
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 46px;
    gap: 10px;
  }
  .list {
    min-width: 0;
  }
  .list .err {
    line-height: 43px;
  }
  .li.seen b {
    font-weight: 500;
    color: var(--text-2);
  }
  .li.seen .box32 {
    color: var(--text-2);
  }
  .side {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding: 4px 0;
  }
  .count {
    display: grid;
    justify-items: center;
    font-size: 11.5px;
    color: var(--text-3);
    white-space: nowrap;
  }
  .count b {
    font-size: 22px;
    font-weight: 650;
    line-height: 26px;
    font-variant-numeric: tabular-nums;
  }
  .round {
    width: 34px;
    height: 34px;
    border-radius: 50%;
  }
  .warn {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 11px;
    font-weight: 700;
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 18%, transparent);
  }
  .side .warn {
    position: absolute;
    top: 60px;
  }
  .near {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: grid;
    font-size: 12.5px;
    line-height: 16px;
    color: var(--text-3);
  }
  .who b {
    font-size: 13.5px;
    line-height: 17px;
  }
  /* Geri düğmesi, baş harf ve aralar: metin adın hizasından başlar. */
  .text {
    flex: 1;
    min-height: 0;
    margin: 6px 0 6px 90px;
    overflow-y: auto;
    scrollbar-width: thin;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.4;
    color: var(--text-2);
  }
  .acts {
    flex: none;
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
</style>
