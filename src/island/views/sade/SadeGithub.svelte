<script lang="ts">
  // Sade › GitHub: en önemli üç durum, altında ne olduğu; basınca tarayıcıda açılır.
  import './sade.css';
  import { ordered, rowText } from '../../../lib/github';
  import { ago } from '../../../lib/sources';
  import { sourceAction, sourceState } from '../../../lib/sources.svelte';
  import { data } from '../../../lib/store.svelte';
  import Crew from '../../../mascot/Crew.svelte';

  const src = $derived(sourceState('github'));
  const now = $derived(Math.max(data.minute, Date.now()));
  const COLOR: Record<string, string> = { ci_failed: 'var(--bad)', review: 'var(--st-approval)', notif: 'var(--accent)' };
  let error = $state<string | null>(null);
  // Hata yazısı üçüncü satırın yerini alır, ekran taşmaz.
  const rows = $derived(ordered(src.items).slice(0, error ? 2 : 3));
</script>

<div class="sd">
  {#each rows as i (i.id)}
    {@const sub = rowText(i)}
    <button class="li" title={sub} onclick={async () => (error = await sourceAction('github', i.id, 'open'))}>
      <span class="box32 kind" style:--c={COLOR[i.tag ?? ''] ?? 'var(--st-done)'} aria-hidden="true"><svg viewBox="0 0 24 24">
        {#if i.tag === 'ci_failed'}<path d="m7.5 7.5 9 9M16.5 7.5l-9 9" />
        {:else if i.tag === 'review'}<path d="M2.8 12S6.2 5.8 12 5.8 21.2 12 21.2 12 17.8 18.2 12 18.2 2.8 12 2.8 12Z" /><circle cx="12" cy="12" r="2.6" />
        {:else if i.tag === 'notif'}<path d="M6.5 10a5.5 5.5 0 0 1 11 0c0 5 2 6.5 2 6.5h-15s2-1.5 2-6.5M10.3 19.6a2 2 0 0 0 3.4 0" />
        {:else}<path d="m5.5 12.5 4.2 4.2 8.8-9.4" />{/if}
      </svg></span>
      <span class="tx"><span class="top"><b class="cut">{i.title}</b><span class="t">{ago(i.timeMs, now)}</span></span><span class="cut sub">{sub}</span></span>
    </button>
  {:else}
    {#if src.status === 'ok'}
      <div class="empty"><Crew who="github" mood="done" size={64} /><span class="tx"><b>Bekleyen bir şey yok</b><span>Kırık derleme ve inceleme isteği yok.</span></span></div>
    {:else}
      <p class="none">{src.status === 'connecting' ? 'Bağlanıyor…' : (src.error ?? 'Bekleyen bir şey yok.')}</p>
    {/if}
  {/each}
  {#if error}<p class="none err cut" title={error}>{error}</p>{/if}
</div>

<style>
  .kind {
    color: var(--c);
    background: color-mix(in srgb, var(--c) 18%, transparent);
  }
  .kind svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
