<script lang="ts">
  // Oturumun adı, projesi ya da onay metni bu pencereye hiç gelmez: yalnız sıra, durum ve süre. "Oturuma git" anlamsız
  // bir anahtar yollar, hangi oturum olduğunu Rust bilir (agents/nameless.rs).
  import { callOrThrow } from '../../../lib/ipc';
  import type { ZodyMood } from '../../../lib/types';
  import Zody from '../../../mascot/Zody.svelte';
  import { openTab, wd } from '../../../widgets/data-core.svelte';
  import { aiPanel, type AiLine, type AiRow } from '../../panel-view';
  import { aiLines, limitRows } from '../../tile-view';
  import type { ZodyState } from '../../zody';

  let { cards, rows, close }: { cards: boolean; rows: readonly AiRow[]; close: () => void } = $props();
  const MOOD: Record<ZodyState, ZodyMood> = { idle: 'idle', working: 'working', approval: 'attention', done: 'done', error: 'error' };
  const TONES: Record<AiLine['tone'], string> = { wait: 'var(--amber)', bad: 'var(--red)', work: 'var(--st-working)', done: 'var(--green)' };
  const HOT: Record<string, string | undefined> = { bad: 'var(--red)', warn: 'var(--amber)' };
  const p = $derived(aiPanel(rows, wd.now));
  const say = $derived(aiLines(p.zody));
  const limits = $derived(limitRows(wd.limits, wd.now) ?? []);
  async function visit(key: number) {
    // Penceresi bilinmeyen oturumda adanın AI sekmesi açılır.
    await callOrThrow('dock_ai_go', { key }).catch(() => openTab('ai'));
    close();
  }
</script>

{#snippet list()}
  {#each p.lines as r (r.key)}
    <div class="li"><i class="dt" style:--c={TONES[r.tone]}></i><span class="grow"><b>Oturum {r.no}</b><small>{r.text} · {r.ago}</small></span><button type="button" class="pill" class:main={r.asks} onclick={() => visit(r.key)}>Oturuma git</button></div>
  {/each}
  {#if p.more > 0}<div class="sub">+{p.more} oturum daha</div>{/if}
{/snippet}

{#if cards}
  <div class="card rowx"><Zody mood={MOOD[p.zody.state]} size={38} /><span class="grow"><b class="t15">{say.a}</b><small>{say.b}</small></span></div>
  {#if p.lines.length}<div class="card tight4">{@render list()}</div>{/if}
  {#if limits.length}
    <div class="card"><small>Kalan hak</small>{#each limits as l (l.label)}<div class="met wide" title={l.title}><span>{l.label}</span><div class="track"><i style:--f={l.left / 100} style:background={HOT[l.tone]}></i></div><b class="tnum">%{l.left}</b></div>{/each}</div>
  {/if}
{:else}
  <div class="hero"><div class="rowx wide16"><Zody mood={MOOD[p.zody.state]} size={64} /><span class="grow"><b class="t18">{say.a}</b><small class="t13">{say.b}</small></span></div></div>
  {#if p.lines.length}<div class="list">{@render list()}</div>{/if}
  {#if limits.length}
    <div class="sub">Kalan hak</div>
    {#each limits as l (l.label)}<div class="barrow" title={l.title}><i style:--f={l.left / 100} style:background={HOT[l.tone]}></i><b>{l.label}</b><b class="tnum">%{l.left}</b></div>{/each}
  {/if}
{/if}
