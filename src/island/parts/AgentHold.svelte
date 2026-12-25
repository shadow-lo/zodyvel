<script lang="ts">
  // AI ayrıntısındaki iki bölüm (design/dogru-durum.html): arkada süren işler ve otomatik modun engelledikleri. Boşken
  // hiç çizilmez. "Yeniden denesin" yalnız komutun tamamı burada yazıyorsa çıkar; izin vermez, isteği iletir.
  import { deniedBody, jobKind, jobName, reachable } from '../../lib/agent-hold';
  import { since } from '../../lib/format';
  import { plain } from '../../lib/notice-card';
  import { data, dismissDenied, retryDenied } from '../../lib/store.svelte';
  import type { AgentSession } from '../../lib/types';

  let { lead, notes }: { lead: AgentSession; notes: boolean } = $props();
  const jobs = $derived(lead.status === 'running' && !lead.holding ? [] : (lead.background ?? []));
  const denied = $derived(lead.denied ?? []);
  const can = $derived(notes && reachable(lead));
  const now = $derived(Math.max(data.minute, Date.now()));
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function act(run: Promise<string | null>) {
    if (busy) return;
    busy = true;
    error = await run;
    busy = false;
  }
</script>

{#if jobs.length || denied.length}
  <div class="hold" data-scroll>
    {#each denied as d (d.id)}
      {@const body = deniedBody(d)}
      <div class="den">
        <div class="tx">
          <span><b>Otomatik mod engelledi</b> · {plain(d.reason)}{d.sub ? ' · alt ajan' : ''}</span>
          <code>{body.text || plain(d.action)}{#if d.clipped}<em>{'\n'}Devamı çok uzun, tamamı araçta.</em>{/if}</code>
        </div>
        {#if d.sent}
          <small>Yeniden denemesi istendi</small>
        {:else}
          <button disabled={busy} onclick={() => act(dismissDenied(lead, d.id))} title="Listeden çıkar; araca bir şey gitmez">Kalsın</button>
          {#if can && d.retry && body.whole}<button class="go" disabled={busy} onclick={() => act(retryDenied(lead, d.id))} title="İzin vermez: aynı işlem yeniden denenir, otomatik mod yine engelleyebilir">Yeniden denesin</button>{/if}
        {/if}
      </div>
    {/each}
    {#if jobs.length}
      <ul aria-label="Arka plandaki işler">
        {#each jobs as b, i (b.id || i)}
          <li class:open={b.open}><i></i><span><b>{plain(jobName(b))}</b> · {jobKind(b)}{b.open ? ' · açık kaldı' : ` · ${since(b.since, now)}`}</span></li>
        {/each}
      </ul>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  /* Karar isteyen üstte. Uzun listede adımlara yer kalsın: bölüm kendi içinde kayar. */
  .hold {
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    max-height: 122px;
    margin: 0 10px 4px;
    overflow-y: auto;
    scrollbar-width: thin;
    font-size: var(--fs-12-5);
  }
  ul {
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 30px;
    padding: 0 11px;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  li span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: 620;
    color: var(--text);
  }
  i {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: 50%;
    background: var(--st-working);
  }
  .open i {
    background: var(--text-3);
  }
  .den {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 8px 7px 11px;
    border-radius: 10px;
    background: var(--surface-2);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--amber) 34%, transparent);
    color: var(--text-2);
  }
  .tx {
    flex: 1;
    min-width: 0;
  }
  code {
    display: block;
    margin-top: 2px;
    font: 11.5px/16px 'Cascadia Code', Consolas, monospace;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--text);
  }
  em,
  small,
  p {
    font-style: normal;
    font-size: var(--fs-11-5);
    color: var(--text-2);
  }
  small {
    flex: none;
  }
  p {
    margin: 0;
  }
  button {
    flex: none;
    height: 28px;
    padding: 0 11px;
    border-radius: 8px;
    font-size: var(--fs-12);
    font-weight: 600;
    color: var(--text);
    background: var(--surface-3);
  }
  .go {
    color: #14121c;
    background: var(--amber);
  }
  button:hover {
    filter: brightness(1.1);
  }
  button:disabled {
    opacity: 0.6;
  }
</style>
