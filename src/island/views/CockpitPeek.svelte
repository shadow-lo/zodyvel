<script lang="ts">
  // Kokpit göz atma ekranı (md/karsilama-liste-devir.md §2, design/karsilama-calisma-alani.html sahne 3). Fare
  // çentiğe gelince 620 × 190 açılır, üstte sayfalar (küçük IconBar, Island.svelte), altında üç sütun: solda en
  // çok üç oturum şeridi (renk yalnız noktada, sığmayanlar "+N"), ortada odaktaki iş (cardsOf sırası: onay, hata,
  // çalışan, biten; onaysa İzin ver / Reddet / Aç), sağda üç küçük kutu (Gelenler okunmamış sayısı, çalan şarkı,
  // sıradaki Ajanda etkinliği). Şeride tıklayınca ortadaki kart o oturuma geçer (seçim yalnız bellekte); düğme
  // olmayan her yere tıklamak tam Kokpit'i açar (Island.svelte onminiclick). Onay gelince bu ekran hiç çizilmez:
  // ada yalnız onayı gösterir (MiniAI onay sahnesi, Island.svelte).
  // Hareket: yalnız odak değişince alt çizgi bir kez dolar (transform); boşta hiçbir şey kıpırdamaz.
  import Zody from '../../mascot/Zody.svelte';
  import { hm, isoDay, nextPlan, parseDay } from '../../lib/agenda';
  import { cardsOf, doneKey, greeting, peekOf, statusParts, type SessionCard } from '../../lib/cockpit';
  import { away, cockpit, dismiss } from '../../lib/cockpit.svelte';
  import { agentMood } from '../../lib/mood';
  import { answerApproval, data, type IslandContext } from '../../lib/store.svelte';

  interface Props {
    ctx: IslandContext;
    /** Kurulum listesinde kalan satır; 0: yok. */
    setup?: number;
    /** Medya › Çalan. */
    onmusic: () => void;
    /** Gelenler sayfası. */
    oninbox: () => void;
    /** Kurulum listesini yeniden açar. */
    onsetup: () => void;
    /** Tam Kokpit. */
    onopen: () => void;
  }
  let { ctx, setup = 0, onmusic, oninbox, onsetup, onopen }: Props = $props();

  const now = $derived(Math.max(data.minute, Date.now()));
  const dismissed = $derived(new Set(cockpit.dismissed));
  const cards = $derived(cardsOf(ctx.agents, ctx.approvals, dismissed, now));
  let selected = $state<string | null>(null);
  const peek = $derived(peekOf(cards, selected));
  const focus = $derived(peek.focus);
  const focusAgent = $derived(focus ? (ctx.agents.find(a => a.id === focus.id) ?? null) : null);
  const focusStatus = $derived(focus ? statusParts(focus.status) : ['', '']);
  const date = $derived(new Date(now));
  const time = $derived(date.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const unread = $derived(away());
  const next = $derived.by(() => {
    const occ = ctx.today ? nextPlan(ctx.today.events, date, { allDay: false }) : null;
    if (!occ || occ.start === null) return null;
    const day = occ.date === isoDay(date) ? 'bugün' : parseDay(occ.date).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' });
    return { time: hm(occ.start), title: occ.event.title, day };
  });

  let busy = $state(false);
  let error = $state<string | null>(null);
  async function decide(card: SessionCard, decision: 'allow' | 'deny') {
    if (!card.approvalId || busy) return;
    busy = true;
    error = await answerApproval(card.approvalId, decision);
    busy = false;
  }
  function ok(card: SessionCard) {
    const a = ctx.agents.find(x => x.id === card.id);
    if (a) dismiss(doneKey(a));
  }
  function choose(event: MouseEvent, id: string) {
    event.stopPropagation();
    error = null;
    selected = id;
  }
  const project = (card: SessionCard) => ctx.agents.find(a => a.id === card.id)?.project ?? card.name;
</script>

<div class="peek">
  <div class="lanes">
    {#if peek.lanes.length}
      {#each peek.lanes as card (card.id)}
        {@const [label, when] = statusParts(card.status)}
        <button class="lane" class:on={card.id === focus?.id} style:--c={card.tone} onclick={e => choose(e, card.id)} title={card.name}>
          <i class="dot" aria-hidden="true"></i><b>{project(card)}</b><small>{when || label}</small>
        </button>
      {/each}
      {#if peek.more}<span class="more">+{peek.more} oturum</span>{/if}
    {:else}
      <div class="lane idle"><i class="dot" aria-hidden="true"></i><b>Oturum yok</b></div>
    {/if}
  </div>

  {#if focus}
    <div class="lead" style:--c={focus.tone}>
      <div class="top">
        <span class="eyes"><Zody mood={focusAgent ? agentMood(focusAgent.status) : 'idle'} size={22} bare eyeColor={focus.tone} /></span>
        <b title={focus.name}>{focus.name}</b><i>{focusStatus[0]}</i>{#if focusStatus[1]}<small>{focusStatus[1]}</small>{/if}
      </div>
      <div class="tx" title={focus.text}>{#if error}<span class="err">{error}</span>{:else}{focus.text}{/if}</div>
      {#if focus.code}<code class="cmd" title={focus.code}>$ {focus.code}</code>{/if}
      <div class="ac">
        {#if focus.action === 'allow'}
          <button class="btn warn" disabled={busy} onclick={() => decide(focus, 'allow')}>İzin ver</button>
          <button class="btn" disabled={busy} onclick={() => decide(focus, 'deny')}>Reddet</button>
        {:else if focus.action === 'ok'}
          <button class="btn" onclick={() => ok(focus)}>Tamam</button>
        {/if}
        <button class="btn ghost" onclick={onopen}>Aç ›</button>
      </div>
      {#key focus.id + focus.tone}<span class="line once" aria-hidden="true"></span>{/key}
    </div>
  {:else}
    <div class="lead calm">
      <div class="top">
        <span class="eyes"><Zody mood="sleep" size={22} bare eyeColor="var(--text-2)" /></span>
        <b>{greeting(date.getHours(), data.settings.appearance.name)}</b><small>{time}</small>
      </div>
      <div class="tx wrap">Şu an çalışan ajan yok. Bir terminalde <code>claude</code> ya da <code>codex</code> başlat.</div>
    </div>
  {/if}

  <div class="side">
    {#if setup > 0}
      <button class="box setup" onclick={onsetup}><b><i class="dot" aria-hidden="true"></i>Kuruluma devam et</b><span>{setup} adım kaldı</span></button>
    {:else}
      <button class="box" onclick={oninbox}>
        <b>{#if unread}<i class="dot" style:--c="var(--st-done)" aria-hidden="true"></i>{unread} yeni{:else}Gelenler{/if}</b>
        <span>{unread ? 'sen yokken · Gelenler' : 'yeni bir şey yok'}</span>
      </button>
    {/if}
    {#if ctx.music}
      <button class="box" onclick={onmusic} title="Medya">
        <b>{ctx.music.title}</b><span>{ctx.music.artist}{ctx.music.playing ? ' · çalıyor' : ''}</span>
      </button>
    {:else}
      <div class="box quiet"><b>Müzik</b><span>çalan yok</span></div>
    {/if}
    {#if next}
      <div class="box"><b>{next.time} · {next.title}</b><span>Ajanda · {next.day}</span></div>
    {:else}
      <div class="box quiet"><b>Ajanda</b><span>sırada plan yok</span></div>
    {/if}
  </div>
</div>

<style>
  .peek {
    height: calc(100% - var(--bar-h, 36px));
    display: grid;
    grid-template-columns: 160px minmax(0, 1fr) 146px;
    gap: 8px;
    padding: 6px 12px 12px;
    box-sizing: border-box;
  }
  .lanes,
  .side {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .lane {
    flex: none;
    height: 32px;
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    padding: 0 9px;
    border-radius: 9px;
    border: 1px solid transparent;
    background: var(--surface-2);
    font-size: var(--fs-12);
    color: var(--text);
    text-align: left;
  }
  .lane.on {
    border-color: var(--line-strong);
    background: var(--surface-3);
  }
  .lane.idle {
    --c: var(--text-3);
    color: var(--text-3);
  }
  .lane b {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lane small,
  .more {
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    white-space: nowrap;
  }
  .more {
    padding: 2px 9px 0;
  }
  .dot {
    flex: none;
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c, var(--accent));
  }
  .lead {
    position: relative;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 9px 12px;
    border-radius: 12px;
    background: var(--surface-2);
    overflow: hidden;
    cursor: pointer;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .eyes {
    display: grid;
    flex: none;
  }
  .top b {
    font-size: var(--fs-12-5, 12.5px);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .top i {
    font-style: normal;
    font-size: var(--fs-11, 11px);
    color: var(--c);
    white-space: nowrap;
  }
  .top small {
    margin-left: auto;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    white-space: nowrap;
  }
  .tx {
    font-size: var(--fs-13);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tx.wrap {
    white-space: normal;
    font-weight: 400;
    font-size: var(--fs-12);
    color: var(--text-2);
    line-height: 1.45;
  }
  .tx code {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 11.5px;
    color: var(--text);
  }
  .cmd {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 11.5px;
    color: var(--text-2);
    padding: 4px 8px;
    border-radius: 7px;
    background: var(--ka-35);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .err {
    color: var(--red, var(--text));
  }
  .ac {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .btn {
    height: 26px;
    padding: 0 11px;
    border-radius: 8px;
    font-size: var(--fs-12);
    font-weight: 600;
    color: var(--text);
    background: var(--surface-3);
    white-space: nowrap;
  }
  .btn:hover:not(:disabled) {
    background: var(--line-strong);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  .btn.warn {
    background: var(--amber);
    color: var(--on-amber);
  }
  .btn.ghost {
    background: transparent;
    color: var(--text-3);
  }
  .btn.ghost:hover {
    color: var(--text);
  }
  /* Odak değişince alt çizgi soldan bir kez dolar, sonra durur. */
  .line {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--c);
    transform-origin: left;
    animation: z-fill var(--t-slow, 420ms) var(--ease) both;
  }
  .box {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    padding: 0 10px;
    border-radius: 10px;
    background: var(--surface-2);
    text-align: left;
    color: var(--text);
  }
  button.box:hover {
    background: var(--surface-3);
  }
  .box b {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-12);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .box span {
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .box.quiet b {
    color: var(--text-3);
    font-weight: 500;
  }
  .box.setup b {
    color: var(--accent-soft, var(--accent));
  }
</style>
