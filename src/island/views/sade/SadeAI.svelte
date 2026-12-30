<script lang="ts">
  // Sade › AI: en acil üç oturum (basınca penceresi öne gelir) ve 5 saatlik limit. İzin beklerken yalnız istek; küçük
  // karta sığmayan istek burada cevaplanmaz, ada büyür (shell.big). Oturum yokken aynı sekmede Ana sayfa durur (SadeHome).
  import './sade.css';
  import { byUrgency, rowStatus } from '../../../lib/agent-view';
  import { percent, since } from '../../../lib/format';
  import { fullestFive } from '../../../lib/limits';
  import { doingText } from '../../../lib/live';
  import { agentMood } from '../../../lib/mood';
  import { remote, remoteStop } from '../../../lib/remote.svelte';
  import { data, focusSession, foldApproval, type IslandContext } from '../../../lib/store.svelte';
  import type { AgentSession } from '../../../lib/types';
  import ApprovalCard from '../../parts/ApprovalCard.svelte';
  import Ring from '../../parts/Ring.svelte';
  import ToolZody from '../../parts/ToolZody.svelte';
  import Zody from '../../../mascot/Zody.svelte';
  import type { IslandShell } from '../../shell/shell.svelte';

  let { s, ctx }: { s: IslandShell; ctx: IslandContext } = $props();

  let error = $state<string | null>(null);
  const ask = $derived(ctx.approvals[0]);
  const onRemote = $derived(Boolean(remote.state?.active && remote.state.state !== 'ended'));
  // Uzaktan kontrol ve hata yazısı birer satırın yerini alır, ekran taşmaz.
  const rows = $derived(byUrgency(ctx.agents).slice(0, 3 - (onRemote ? 1 : 0) - (error ? 1 : 0)));
  const now = $derived(Math.max(data.minute, Date.now()));
  const doing = (a: AgentSession) => (a.status === 'running' ? doingText(a) : (rowStatus(a, now).split(' · ')[0] ?? ''));
  const used = $derived(data.settings.features.planLimit || data.sampleAgents ? fullestFive(data.limits, now) : null);
  const TONE = { ok: 'var(--accent)', warn: 'var(--warn)', bad: 'var(--bad)' } as const;
</script>

<div class="sd">
  {#if ask}
    <ApprovalCard request={ask} extra={ctx.approvals.length - 1} compact={() => (s.unfit = ask.id)} onlater={data.settings.features.foldCard ? () => foldApproval(ask.id) : undefined}>
      {#snippet face()}<ToolZody tool={ask.tool} mood="attention" size={30} />{/snippet}
    </ApprovalCard>
  {:else}
    <div class="cols" class:wide={!used}>
      <div class="list">
        {#if onRemote}
          <div class="li"><Zody mood="working" size={32} /><b class="cut">Zody bilgisayarı kullanıyor</b><button class="btn" onclick={() => void remoteStop()}>Durdur</button></div>
        {/if}
        {#each rows as a (a.id)}
          <button class="li" title="Penceresini öne getir" onclick={async () => (error = await focusSession(a.id))}>
            <ToolZody tool={a.tool} mood={agentMood(a.status, a.asleep)} size={32} />
            <span class="tx"><span class="top"><b class="cut">{a.project}</b><span class="t">{since(a.turnStartedAt ?? a.statusSince, now)}</span></span><span class="cut sub">{doing(a)}</span></span>
          </button>
        {/each}
        {#if error}<p class="none err cut" title={error}>{error}</p>{/if}
      </div>
      {#if used}
        <div class="limit" title="{used.title}&#10;{used.reset}">
          <span class="ring"><Ring ratio={(100 - used.left) / 100} size={44} stroke={4} color={TONE[used.tone]} /><span>{percent(100 - used.left)}</span></span>
          <span class="t">5 saat</span>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 50px;
    align-items: center;
    gap: 10px;
  }
  .wide {
    grid-template-columns: minmax(0, 1fr);
  }
  .list {
    min-width: 0;
  }
  .list .err {
    line-height: 43px;
  }
  .limit {
    display: grid;
    justify-items: center;
    gap: 5px;
    text-align: center;
  }
  .limit .ring > span {
    font-size: 13px;
    font-weight: 650;
  }
  .limit .t {
    font-size: 12px;
    white-space: nowrap;
  }
</style>
