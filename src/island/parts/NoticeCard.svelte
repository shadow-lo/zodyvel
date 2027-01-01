<script lang="ts">
  // Ada bildirim kartı (eskiz design/secilen-dock-widget-ada.html bölüm 4): Zody, kim/bağlam, cümle ve düğmeler. Uzun
  // yazı kesilmez, iki satıra iner. Onay isteğinde komut ya da dosya da yazılır; tamamı sığmıyorsa "Onayla" yerine
  // "İncele" çıkar (görmediğin şeyi onaylatmaz). Metinler yalnız düz yazı olarak çizilir. İş bitiren kart
  // (design/bildirim-v2.html A): kısa sorunun seçenekleri kartta, bitene "Yaz", onayda kalan karar süresi.
  import { onMount, untrack } from 'svelte';
  import Crew from '../../mascot/Crew.svelte';
  import { noticeCharacter } from '../../mascot/characters';
  import { data } from '../../lib/store.svelte';
  import type { Notice } from '../../lib/notice';
  import { ARM_MS, cardView, leftText, type CardButton } from '../../lib/notice-card';
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  import type { ApprovalRequest } from '../../lib/types';

  interface Props {
    notice: Notice;
    request?: ApprovalRequest | null;
    /** Windows bildiriminde uygulamanın simgesi (data: adresi). */
    icon?: string | null;
    /** Mesajı yazanın fotoğrafı; uygulamanın simgesi köşesine iner. */
    photo?: string | null;
    onopen: () => void;
    /** Onayla/Reddet; hata metni döner (iletilemediyse kart kalır). */
    onanswer: (id: string, decision: 'allow' | 'deny') => Promise<string | null>;
    /** Sorunun seçeneği. */
    onpick: (r: ApprovalRequest, value: string) => Promise<string | null>;
    /** Oturuma karttan yazılabiliyor; `writing`: kutu açık, düğmeler gizli. */
    canWrite?: boolean;
    writing?: boolean;
    onwrite: () => void;
  }
  let { notice, request = null, icon = null, photo = null, onopen, onanswer, onpick, canWrite = false, writing = false, onwrite }: Props = $props();

  let code = $state<HTMLElement>();
  let fits = $state(true);
  /** Açılamayan fotoğraf: simge gösterilir. */
  let broken = $state<string | null>(null);
  const face = $derived(photo !== broken ? photo : null);
  let busy = $state(false);
  let failed = $state<string | null>(null);
  const view = $derived(cardView(notice, request, fits, canWrite));
  /** Haberin sahibi (Tatlı Zody'ler): oturumun AI'ı, planda Ajanda. */
  const who = $derived(noticeCharacter(notice.tab, request?.tool ?? data.agents.find(a => a.id === notice.ai?.session)?.tool));
  const until = $derived(request?.actionable ? request.expiresAt : null);
  // Kalan süre yalnız süreli istek ekrandayken saniyede bir yenilenir.
  $effect(() => {
    if (until !== null) return tickSeconds();
  });
  const ctx = $derived(failed ?? (leftText(until, seconds.now) || view.ctx));
  const files = $derived(request?.files.length === 1 ? request.files[0] : null);
  const born = performance.now();
  // Düğme yalnız kartın açıldığı isteği cevaplar.
  const asked = untrack(() => request?.id ?? null);

  onMount(() => {
    if (code) fits = code.scrollHeight <= code.clientHeight + 1 && code.scrollWidth <= code.clientWidth + 1;
  });

  async function act(b: Pick<CardButton, 'act' | 'value'>) {
    const a = b.act;
    if (performance.now() - born < ARM_MS || busy) return;
    if (a === 'open') return onopen();
    if (a === 'write') return onwrite();
    if (!request || request.id !== asked) return;
    busy = true;
    failed = a === 'answer' ? await onpick(request, b.value ?? '') : await onanswer(request.id, a);
    busy = false;
  }
</script>

{#snippet buttons()}
  {#each view.buttons as b (b.label + b.act)}
    <button class="ac" class:o={b.plain} disabled={busy} title={b.hint || undefined} onclick={() => act(b)}>{b.label}</button>
  {/each}
{/snippet}

<div class="card-in">
  <button class="hit" onclick={() => act({ act: 'open' })} aria-label={view.say}></button>
  <span class="zo">
    {#if face}
      <img class="face" src={face} alt="" draggable="false" onerror={() => (broken = face)} />
      {#if icon}<img class="from" src={icon} alt="" />{/if}
    {:else if icon}<img src={icon} alt="" />{:else}<Crew {who} mood={notice.mood} size={46} alive />{/if}
  </span>
  <span class="tx">
    <span class="fr"><b>{view.who}</b><span class="cx">{ctx}</span></span>
    <span class="say" class:one={view.code !== ''}>{view.say}</span>
    {#if view.code}
      <code bind:this={code}>{view.code}{#if files && (files.added || files.removed)}<em>{` +${files.added} −${files.removed}`}</em>{/if}</code>
    {/if}
  </span>
  {#if !view.below && !writing}{@render buttons()}{/if}
  {#if view.below}<span class="opts">{@render buttons()}</span>{/if}
</div>

<style>
  .card-in {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 10px 16px 12px 15px;
  }
  /* Seçenekler alta inince yazı üstteki 92 px'te kalır. */
  .card-in:has(.opts) {
    padding-bottom: 54px;
  }
  .opts {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 14px;
    display: flex;
    gap: 8px;
  }
  .opts .ac {
    white-space: nowrap;
  }
  .hit {
    position: absolute;
    inset: 0;
  }
  .zo,
  .tx {
    position: relative;
    pointer-events: none;
  }
  .zo {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    flex: none;
  }
  .zo img {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    object-fit: contain;
  }
  .zo .face {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    object-fit: cover;
  }
  .zo .from {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 18px;
    height: 18px;
    border-radius: 6px;
    background: var(--island);
    box-shadow: 0 0 0 2px var(--island);
  }
  :global([data-theme='pixel']) .zo :is(.face, .from) {
    border-radius: 0;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .fr {
    display: flex;
    gap: 6px;
    min-width: 0;
    font-size: 12.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .fr b {
    flex: none;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 650;
    color: var(--k);
  }
  .cx {
    font-variant-numeric: tabular-nums;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .say {
    margin-top: 3px;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
    font-size: 15.5px;
    font-weight: 620;
    line-height: 1.25;
    color: var(--text);
  }
  .say.one {
    display: block;
    margin-top: 1px;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 14px;
  }
  code {
    margin-top: 2px;
    max-height: 30px;
    overflow: hidden;
    overflow-wrap: anywhere;
    font: 11.5px/15px 'Cascadia Code', Consolas, monospace;
    color: var(--text-2);
  }
  code em {
    font-style: normal;
    color: var(--k);
  }
  .ac {
    position: relative;
    flex: none;
    height: 34px;
    padding: 0 14px;
    border-radius: 12px;
    font-size: var(--fs-13, 13px);
    font-weight: 650;
    color: #14121c;
    background: var(--k);
  }
  .ac.o {
    padding: 0 12px;
    color: var(--text);
    background: var(--surface-3);
  }
  .ac:hover {
    filter: brightness(1.08);
  }
  .ac:disabled {
    opacity: 0.6;
  }
</style>
