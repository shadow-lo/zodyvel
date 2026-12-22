<script lang="ts">
  // Kokpit ana ekranı (K2; design/kokpit-karsilama.html §3–4, kokpit-ust-ve-ilk-acilis.html §1).
  // Sayfalar üstte (IconBar). Altında selam satırı: günün saatine göre selam, ad, bugünün sayıları (biten,
  // onay bekleyen, çalışan) ve saat. Onun altında her oturum bir kart: ne yapıyor, ajanın son sözü, tek
  // düğme. En altta seçili ajana ya da Zody'ye yazma kutusu (Tab ile geçilir). Oturum yoksa boş hâl.
  // Durum rengi yalnız gözlerde, noktada ve kartın alt çizgisinde. Hareket: sayılar yalnız değişince bir kez
  // kayar (transform/opacity); boşta hiçbir şey kıpırdamaz, saat dakikada bir store'dan güncellenir.
  import Zody from '../../mascot/Zody.svelte';
  import { recall, loadRecall, recallOn } from '../../lib/recall.svelte';
  import { cardsOf, recallWhen, companyNote, dailyDigest, dayCounts, doneKey, greeting, inboxTitle, inboxWhen, type SessionCard } from '../../lib/cockpit';
  import { isoDay } from '../../lib/agenda';
  import { dailyGreetingDue } from '../../lib/peek';
  import { onMount, untrack } from 'svelte';
  import { cockpit, dismiss, takeDraft } from '../../lib/cockpit.svelte';
  import { say } from '../../lib/chat.svelte';
  import { agentMood } from '../../lib/mood';
  import { answerApproval, data, focusSession, saveSettings, sendNote, sendTask, shelfSend, startTyping, type IslandContext } from '../../lib/store.svelte';
  import type { Tab } from '../../lib/tabs';
  import { isWarm } from '../../lib/warm';

  interface Props {
    ctx: IslandContext;
    ontab: (tab: Tab) => void;
    /** Oturumun AI ayrıntısını aç (seçili oturum o olur). */
    onsession: (id: string) => void;
  }
  let { ctx, ontab, onsession }: Props = $props();

  const now = $derived(Math.max(data.minute, Date.now()));
  const date = $derived(new Date(now));
  const time = $derived(date.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  // "Perşembe, 4 Aralık" (tr-TR uzun biçimi günü sona koyar).
  const day = $derived(`${date.toLocaleDateString('tr-TR', { weekday: 'long' })}, ${date.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long' })}`);
  const hello = $derived(greeting(date.getHours(), data.settings.appearance.name));
  const counts = $derived(dayCounts(cockpit.log, ctx.agents, ctx.approvals.length, now));
  const dismissed = $derived(new Set(cockpit.dismissed));
  const cards = $derived(cardsOf(ctx.agents, ctx.approvals, dismissed, now));
  const company = $derived(companyNote(ctx.agents.length));

  // Yazma hedefi: seçili kart (yoksa en acil oturum) ya da Zody.
  let picked = $state<string | null>(null);
  const target = $derived(ctx.agents.find(a => a.id === picked) ?? ctx.agents.find(a => a.id === cards[0]?.id) ?? null);
  const zodyOn = $derived(data.settings.features.zodyChat);
  let toZody = $state(false);
  const mode = $derived<'agent' | 'zody' | null>(toZody && zodyOn ? 'zody' : target ? 'agent' : zodyOn ? 'zody' : null);

  // Bağlam'da seçilen istem (K4) yazma kutusuna düşer.
  let draft = $state(takeDraft());
  let error = $state<string | null>(null);
  let hint = $state<string | null>(null);
  let busy = $state<string | null>(null);

  function flash(text: string) {
    hint = text;
    setTimeout(() => (hint = null), 2500);
  }

  async function send() {
    const text = draft.trim();
    if (!text) return;
    error = null;
    if (mode === 'zody') {
      draft = '';
      void say(text);
      ontab('zody');
      return;
    }
    if (!target) return;
    const idle = target.status !== 'running' && target.status !== 'waiting_approval';
    // Ayrıntıdaki not kutusuyla aynı kural: çalışan oturuma not, boştakine görev; olmuyorsa panoya.
    if (target.canNote && !idle) error = await sendNote(target, text, false);
    else if (target.canTask && idle) error = await sendTask(target, text);
    else {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        error = 'Panoya kopyalanamadı.';
        return;
      }
      flash('Panoya kopyalandı; terminalde yapıştırıp gönder.');
      if (target.app) error = await focusSession(target.id);
    }
    if (!error) draft = '';
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Tab' && zodyOn && target) {
      e.preventDefault();
      toZody = !toZody;
    } else if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      void send();
    }
  }

  async function act(card: SessionCard) {
    error = null;
    if (card.action === 'allow' && card.approvalId) {
      busy = card.id;
      error = await answerApproval(card.approvalId, 'allow');
      busy = null;
    } else if (card.action === 'ok') {
      const a = ctx.agents.find(x => x.id === card.id);
      if (a) dismiss(doneKey(a));
    } else open(card.id);
  }

  async function deny(card: SessionCard) {
    if (!card.approvalId) return;
    busy = card.id;
    error = await answerApproval(card.approvalId, 'deny');
    busy = null;
  }

  /** AI ayrıntısında o oturum. */
  function open(id: string) {
    onsession(id);
  }

  async function terminal(id: string) {
    error = await focusSession(id);
  }

  async function attach() {
    if (target && ctx.shelf.length) await shelfSend(target, ctx.shelf);
  }

  const mounted = Date.now();
  const LABEL = { allow: 'İzin ver', open: 'Aç', ok: 'Tamam' } as const;

  // Her gün selam (K5): günün ilk Kokpit açılışında kartların yerine günün özeti, "Kokpit'e geç" ile kartlar.
  // Ekrana geldiği an Rust'a yazılır (island.greetDay): aynı gün bir daha gelmez. Onay beklerken selam
  // görünmez, o yüzden de sayılmaz (onay bitince gelir). Isıtma çizimi (.warm, görünmez) sayılmaz.
  let root = $state<HTMLElement>();
  const warm = isWarm();
  let daily = $state(untrack(() => dailyGreetingDue(data.settings.island.greetDay, isoDay(new Date()))));
  const digest = $derived(dailyDigest(cockpit.log, now));
  const showDaily = $derived(daily && !ctx.approvals.length);
  const TONE = { done: 'var(--st-done)', error: 'var(--st-error)', approval: 'var(--st-approval)' } as const;
  onMount(() => {
    if (warm) return void (daily = false);
    void loadRecall();
  });
  // Boş hâlde "Dünden kalan": en son biten iş (kalıcı kayıt; recall.svelte.ts). Pencere hâlâ biliniyorsa terminale gidilir.
  const last = $derived(recallOn() ? (recall.list[0] ?? null) : null);
  const lastApp = $derived(last ? (ctx.agents.find(a => a.id === last.session)?.app ?? null) : null);
  let greetSaved = false;
  $effect(() => {
    if (!showDaily || greetSaved) return;
    greetSaved = true;
    untrack(() => {
      const next = structuredClone($state.snapshot(data.settings));
      next.island.greetDay = isoDay(new Date());
      void saveSettings(next);
    });
  });
  function dailyKey(e: KeyboardEvent) {
    // Yazı alanında ya da odaklı bir düğmedeyken Enter onların: selam yalnız boşta basılan Enter'la kapanır.
    const busy = e.target instanceof Element && e.target.closest('input, textarea, select, button, [contenteditable]');
    if (showDaily && e.key === 'Enter' && !busy) {
      e.preventDefault();
      daily = false;
    }
  }
</script>

{#snippet num(n: number)}
  <!-- Açılışta durur; yalnız sayı değişince bir kez kayar. -->
  {#key n}<b class="n once" class:roll={Date.now() - mounted > 400}>{n}</b>{/key}
{/snippet}

<svelte:window onkeydown={dailyKey} />

<div class="home" bind:this={root}>
  <div class="greet">
    <span class="zody"><Zody mood={ctx.mood} tired={ctx.tired} size={34} /></span>
    <div class="hi-w">
      <div class="hi">{hello}{#if company}<em>· {company}</em>{/if}</div>
      <div class="sum">
        {#if ctx.agents.length || counts.done}
          <i style:--c="var(--st-done)">{@render num(counts.done)} iş bitti</i>
          {#if counts.waiting}<i style:--c="var(--st-approval)">{@render num(counts.waiting)} onay bekliyor</i>{/if}
          <i style:--c="var(--st-working)">{@render num(counts.running)} çalışıyor</i>
        {:else}
          <span>Bugün henüz oturum yok.</span>
        {/if}
      </div>
    </div>
    <div class="clock">{time}<small>{day}</small></div>
  </div>

  {#if showDaily}
    <!-- Günlük selam (K5): onay bekliyorsa gösterilmez, kartlar önce gelir. -->
    <div class="daily">
      <div class="tiles">
        <div class="tile" style:--c="var(--st-done)"><b>{counts.done}</b><small>iş bitti</small></div>
        <div class="tile" style:--c="var(--st-working)"><b>{counts.running}</b><small>çalışıyor</small></div>
        <div class="tile" style:--c="var(--st-error)"><b>{digest.errors}</b><small>hata</small></div>
      </div>
      <div class="digest">
        <small class="dh">Bugün Gelenler'de</small>
        {#if digest.recent.length}
          {#each digest.recent as e (e.key)}
            <div class="drow"><i style:--c={TONE[e.kind]}></i><b>{inboxTitle(e)}</b><small>{inboxWhen(e, now)}</small></div>
          {/each}
          {#if digest.more}<button class="more" onclick={() => ontab('inbox')}>Gelenler'de {digest.more} tane daha</button>{/if}
        {:else}
          <p class="none">{ctx.agents.length ? 'Henüz biten iş yok; ajanların çalışıyor.' : 'Henüz bir şey yok. Bir terminalde claude ya da codex başlat, burada belirsin.'}</p>
        {/if}
      </div>
      <button class="btn pri go" onclick={() => (daily = false)}>Kokpit'e geç <kbd>Enter</kbd></button>
    </div>
  {:else if cards.length}
    <div class="lane" class:few={cards.length < 3}>
      {#each cards as card (card.id)}
        {@const agent = ctx.agents.find(a => a.id === card.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="card" class:on={mode === 'agent' && target?.id === card.id} style:--c={card.tone} onclick={() => ((picked = card.id), (toZody = false))}>
          <div class="hd">
            <span class="eyes"><Zody mood={agent ? agentMood(agent.status) : 'idle'} size={20} bare eyeColor={card.tone} /></span>
            <div class="who"><b title={card.name}>{card.name}</b><small>{card.status}</small></div>
          </div>
          <div class="tx">
            {card.text}
            {#if card.code}<code>{card.code}</code>{/if}
          </div>
          <div class="ft">
            <button class="btn" class:warn={card.action === 'allow'} disabled={busy === card.id} onclick={e => (e.stopPropagation(), act(card))}>{LABEL[card.action]}</button>
            {#if card.action === 'allow'}
              <button class="btn" disabled={busy === card.id} onclick={e => (e.stopPropagation(), deny(card))}>Reddet</button>
            {:else if agent?.app}
              <button class="btn ghost" onclick={e => (e.stopPropagation(), terminal(card.id))}>Terminal</button>
            {/if}
            {#if card.files}<span class="files">{card.files}</span>{/if}
          </div>
          {#key card.tone}<span class="line once" aria-hidden="true"></span>{/key}
        </div>
      {/each}
    </div>
  {:else}
    <div class="empty">
      <span class="z"><Zody mood="sleep" size={46} /></span>
      <div>
        <b>Bir terminalde ajan başlat, burada belirsin.</b>
        <ol>
          <li><code>claude</code> ya da <code>codex</code> yaz, işini ver</li>
          <li>Onaylar ve bitenler bu adaya gelir; sen başka işine bak</li>
        </ol>
      </div>
      {#if last}
        <div class="resume" class:err={last.status === 'error'}>
          <small class="kick">Dünden kalan · {recallWhen(last.at, now)}</small>
          <b title={last.folder || last.name}>{last.name}</b>
          <p title={last.text}>Son söz: "{last.text}"</p>
          {#if lastApp}<button class="btn ghost" onclick={e => (e.stopPropagation(), terminal(last.session))}>Terminalde aç ›</button>{/if}
        </div>
      {/if}
    </div>
  {/if}

  {#if mode && !showDaily}
    <div class="ask" class:zody={mode === 'zody'}>
      <span class="eyes"><Zody mood="idle" size={20} bare eyeColor={mode === 'zody' ? 'var(--accent)' : 'var(--text-2)'} /></span>
      <input
        type="text"
        bind:value={draft}
        {onkeydown}
        onfocus={startTyping}
        aria-label={mode === 'zody' ? "Zody'ye sor" : 'Ajana yaz'}
        placeholder={mode === 'zody' ? "Zody'ye sor…" : `${target?.project ?? 'Ajan'} ajanına yaz…`}
      />
      {#if mode === 'agent' && ctx.shelf.length}
        <button class="clip" onclick={attach} title="Raftaki dosyaları bu oturuma ekle">rafta {ctx.shelf.length} dosya</button>
      {/if}
      {#if error}<span class="err" title={error}>{error}</span>{:else if hint}<span class="hint">{hint}</span>{:else if zodyOn && target}<span class="key"><kbd>Tab</kbd> {mode === 'zody' ? 'ajan' : 'Zody'}</span>{/if}
      <button class="btn pri" disabled={!draft.trim()} onclick={send}>Gönder</button>
    </div>
  {/if}
</div>

<style>
  .home {
    height: calc(100% - var(--bar-h, 36px));
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 4px 14px 12px;
    min-height: 0;
  }

  /* ---- Günlük selam (K5): kartların yerine günün özeti. Renk yalnız sayının noktasında ve satır noktasında. */
  .daily {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    grid-template-rows: 1fr auto;
    gap: 10px 14px;
    padding: 2px 4px 0;
  }
  .tiles {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .tile {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--glass);
  }
  .tile b {
    font-size: 20px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
  .tile small {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .tile small::before {
    content: '';
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 6px;
    border-radius: 50%;
    background: var(--c);
    vertical-align: 1px;
  }
  .digest {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .dh {
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .drow {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: var(--fs-12-5);
  }
  .drow i {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
  }
  .drow b {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drow small {
    margin-left: auto;
    flex: none;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .more {
    align-self: flex-start;
    font-size: var(--fs-11);
    color: var(--text-2);
  }
  .none {
    margin: 0;
    font-size: var(--fs-12-5);
    color: var(--text-2);
    line-height: 1.45;
  }
  .go {
    grid-column: 2;
    justify-self: end;
  }
  /* Mor düğmenin üstünde okunur kalsın: düğmenin yazı rengi, hafif zemin. */
  .go kbd {
    margin-left: 6px;
    padding: 1px 5px;
    border: 0;
    border-radius: 4px;
    font-size: 10px;
    color: inherit;
    background: color-mix(in srgb, currentColor 16%, transparent);
  }

  /* ---- Selam satırı */
  .greet {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 4px;
  }
  .zody {
    flex: none;
    display: grid;
  }
  .hi-w {
    flex: 1;
    min-width: 0;
  }
  .hi {
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hi em {
    margin-left: 6px;
    font-style: normal;
    font-weight: 400;
    color: var(--text-3);
    font-size: var(--fs-13);
  }
  .sum {
    margin-top: 3px;
    display: flex;
    gap: 14px;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .sum i {
    font-style: normal;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sum i::before {
    content: '';
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--c);
  }
  .n {
    display: inline-block;
    color: var(--text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .n.roll {
    animation: z-roll var(--t-base, 220ms) var(--ease) both;
  }
  .clock {
    flex: none;
    text-align: right;
    font-size: 26px;
    font-weight: 300;
    line-height: 1;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .clock small {
    display: block;
    margin-top: 4px;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    font-weight: 400;
  }

  /* ---- Oturum kartları: üç kart yan yana, fazlası yana kayar. */
  .lane {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: calc((100% - 20px) / 3);
    gap: 10px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .lane.few {
    grid-auto-columns: calc((100% - 10px) / 2);
  }
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
    padding: 10px 12px 12px;
    border-radius: 12px;
    background: var(--surface-2);
    border: 1px solid transparent;
    overflow: hidden;
    cursor: pointer;
  }
  .card.on {
    border-color: var(--line-strong);
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .eyes {
    flex: none;
    display: grid;
  }
  .who {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .who b {
    font-size: var(--fs-13);
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who small {
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
  }
  .tx {
    flex: 1;
    min-height: 0;
    font-size: var(--fs-12);
    line-height: 1.4;
    color: var(--text-2);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .tx code {
    margin-left: 4px;
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 11.5px;
    color: var(--text);
  }
  .files {
    margin-left: auto;
    align-self: center;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .ft {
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
  .btn:hover:not(:disabled) {
    background: var(--line-strong);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  .btn.ghost {
    background: transparent;
    color: var(--text-2);
  }
  .btn.warn {
    background: var(--amber);
    color: var(--on-amber);
  }
  .btn.pri {
    background: var(--accent);
    color: var(--on-accent);
  }
  /* Durum değişince alt çizgi soldan bir kez dolar, sonra durur. */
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

  /* ---- Boş hâl */
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 0 22px;
    border-radius: 12px;
    background: var(--surface-2);
  }
  .empty .z {
    flex: none;
    display: grid;
  }
  .empty b {
    font-size: 15px;
    color: var(--text);
  }
  .empty ol {
    margin: 6px 0 0;
    padding-left: 18px;
    color: var(--text-2);
    font-size: var(--fs-12);
    line-height: 1.6;
  }
  .resume {
    margin-left: auto;
    width: 250px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 12px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--accent) 8%, var(--surface-3));
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .resume .kick {
    font-size: var(--fs-11, 11px);
    color: var(--accent-soft, var(--accent));
  }
  .resume.err .kick {
    color: var(--st-error);
  }
  .resume b {
    font-size: var(--fs-13) !important;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .resume p {
    margin: 0;
    font-size: var(--fs-12);
    color: var(--text-2);
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .resume .btn {
    align-self: flex-start;
    margin-top: 3px;
  }
  .empty code {
    font-family: var(--mono, ui-monospace, monospace);
    color: var(--text);
  }

  /* ---- Yazma kutusu */
  .ask {
    flex: none;
    height: 40px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 10px;
    border-radius: 11px;
    background: var(--surface-2);
    border: 1px solid var(--line);
  }
  .ask:focus-within {
    border-color: var(--line-strong);
  }
  .ask input {
    flex: 1;
    min-width: 0;
    height: 100%;
    background: none;
    border: 0;
    outline: none;
    color: var(--text);
    font-size: var(--fs-13);
  }
  .ask input::placeholder {
    color: var(--text-3);
  }
  .clip {
    flex: none;
    height: 22px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: var(--fs-11, 11px);
    color: var(--text-2);
    background: var(--surface-3);
  }
  .key,
  .hint,
  .err {
    flex: none;
    max-width: 240px;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .err {
    color: var(--red);
  }
  kbd {
    font: inherit;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--surface-3);
    color: var(--text-2);
  }
</style>
