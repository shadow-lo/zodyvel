<script lang="ts">
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  import { lineCounts, toolName, windowLabel } from '../../lib/format';
  import { untrack, type Snippet } from 'svelte';
  import { approvalText, reveal, risky } from '../../lib/approval';
  import { ARM_MS } from '../../lib/notice-card';
  import { answerApproval, data, focusSession, passToTool } from '../../lib/store.svelte';
  import type { ApprovalRequest } from '../../lib/types';
  import RiskStrip from './RiskStrip.svelte';

  interface Props {
    request: ApprovalRequest;
    extra?: number;
    /** Kuyrukta sıradaki istek ("Zodyvel · Düzenleme"); verilirse "+N istek daha" yerine gösterilir. */
    next?: string;
    /** Başlıkta kuyruk düğmeleri (‹ 1/2 ›). */
    nav?: Snippet;
    /** Dosyaya tıklanınca tam fark (mini görünümde ayrıntıyı açar). Yoksa dosyalar yalnız bilgi. */
    onfile?: () => void;
    /** "Sonra ⌄" (U5): kartı cevaplamadan katla; verilmezse düğme yok. */
    onlater?: () => void;
    /** Sade küçük kartı: yüzlü kısa başlık. Komut kutuya sığmıyorsa çağrılır, istek büyük ekranda cevaplanır. */
    compact?: () => void;
    face?: Snippet;
  }
  let { request, extra = 0, next, nav, onfile, onlater, compact, face }: Props = $props();

  // Geri sayım yalnız adadan karar verilebilen kart ekrandayken saniyede bir güncellenir.
  const now = $derived(seconds.now);
  $effect(() => {
    if (!request.expiresAt) return;
    return tickSeconds();
  });
  const left = $derived(request.expiresAt ? Math.max(0, Math.ceil((request.expiresAt - now) / 1000)) : null);

  let busy = $state(false);
  let error = $state<string | null>(null);
  // "Her zaman izin ver" kalıcı bir kural yazar: önce ne izinli olacağı gösterilir, ikinci tıkla verilir.
  let confirming = $state(false);

  // Görmediğin şeyi onaylatmaz: komut kutuya sığmıyorsa izin düğmeleri ancak sonuna gelinince çıkar.
  const text = $derived(approvalText(request));
  const lines = $derived(text.split('\n').length);
  let box = $state<HTMLElement>();
  /** Risk uyarısının kutusu: onun da sonuna inilmeli. */
  let strip = $state<HTMLElement>();
  let seen = $state(false);
  /** Düğmenin yerine "İzin ver" yeni geldiyse çift tık onu da basmasın. */
  let armedAt = 0;
  let last: string | null = null;
  const danger = $derived(risky(request));
  /** Mini kartta riskli istek: yalnız uyarı ve ret; komut ve izin ayrıntıda. */
  const brief = $derived(danger && onfile !== undefined);
  const canAllow = $derived(seen && !request.clipped && !brief);
  const unread = (el?: HTMLElement) => el !== undefined && el !== null && el.scrollTop + el.clientHeight < el.scrollHeight - 2;
  function look() {
    if (seen) return;
    // Kutu bekleniyor ama daha çizilmedi ya da gizli: ölçülemeyen metin görülmüş sayılmaz.
    if (text && !files.length && !confirming && !box?.clientHeight) return;
    if (danger && !strip?.clientHeight) return;
    if (unread(strip) || unread(box)) return void compact?.();
    seen = true;
  }
  $effect.pre(() => {
    const id = request.id;
    if (last !== null && last !== id) armedAt = performance.now() + ARM_MS;
    if (last !== id) {
      seen = false;
      confirming = false;
    }
    last = id;
  });
  $effect(() => {
    void request.id;
    void text;
    const boxes = [strip, box].filter(el => el !== undefined && el !== null);
    untrack(() => {
      for (const el of boxes) el.scrollTop = 0;
      look();
    });
    if (!boxes.length) return;
    const sizes = new ResizeObserver(look);
    for (const el of boxes) sizes.observe(el);
    return () => sizes.disconnect();
  });
  /** Komutun devamı: mini görünümde ayrıntı açılır, ayrıntıda kutu aşağı kayar. */
  function more() {
    if (compact) return compact();
    if (onfile) return onfile();
    armedAt = performance.now() + ARM_MS;
    const el = unread(strip) ? strip : box;
    el?.scrollBy({ top: el.clientHeight * 0.85 });
  }

  async function decide(decision: 'allow' | 'deny' | 'always') {
    if (busy) return;
    if (decision !== 'deny' && (!canAllow || performance.now() < armedAt)) return;
    busy = true;
    error = await answerApproval(request.id, decision);
    busy = false;
    confirming = false;
  }

  // Klavye kısayolu yalnız ilk (hedef) karta gelir; karar fareyle verilmiş gibi aynı yoldan geçer.
  // Kısayollar yalnız tek seferlik onay/ret verir; kalıcı izin hiçbir zaman kısayolla verilmez.
  const keyed = $derived(data.keyTarget === request.id && request.actionable);
  const keys = $derived(data.settings.shortcuts);
  $effect(() => {
    const pending = data.keyDecision;
    if (!pending || pending.id !== request.id) return;
    untrack(() => {
      data.keyDecision = null;
      // Riskli istek kısayolla onaylanmaz (Rust da göndermez); ret geçer.
      if (pending.decision === 'allow' && danger) return;
      if (pending.decision === 'allow' && !canAllow) {
        if (!request.clipped) more();
      } else void decide(pending.decision);
    });
  });

  // "Terminale git": oturumun penceresi biliniyorsa.
  const app = $derived(data.agents.find(a => a.id === request.sessionId)?.app ?? null);
  async function focus() {
    error = await focusSession(request.sessionId);
  }
  /** Metnin tamamı adada yok: istek araca bırakılır, penceresi öne gelir. */
  async function inTool() {
    const { id, sessionId } = request;
    const known = app !== null;
    error = await passToTool(id);
    if (!error && known) error = await focusSession(sessionId);
  }

  const MAX_FILES = 2;
  const files = $derived(request.files.slice(0, MAX_FILES));
  const moreFiles = $derived(request.files.length - files.length);
</script>

<section class="card" class:compact aria-label="Onay isteği">
  <header>
    {#if compact}
      {@render face?.()}
      <span class="who"><b>{request.project} izin istiyor</b><small>{request.action}{extra > 0 ? ` · +${extra} istek daha` : ''}</small></span>
    {:else}
      <span class="who"><b>{toolName(request.tool)}</b> · {request.project}</span>
    {/if}
    {#if request.demo}<span class="demo">Örnek</span>{/if}
    {#if app && !nav && !compact}<button class="go" onclick={focus} title="{app} penceresini öne getir">{windowLabel(app)} ↗</button>{/if}
    {@render nav?.()}
    {#if left !== null}<span class="left" class:low={left <= 15}>{left} sn</span>{/if}
    {#if onlater && request.actionable}<button class="later" onclick={onlater} title="Kartı küçült, sonra cevapla{left !== null ? ' (süre dolarsa karar aracın penceresine geçer)' : ''}">Sonra ⌄</button>{/if}
  </header>
  {#if !brief && !compact}<p class="action">{request.action}{#if !confirming && !files.length && lines > 1}<span class="extra">{` · ${lines} satır`}</span>{/if}{#if next}<span class="extra">{` · Sıradaki: ${next}`}</span>{:else if extra > 0}<span class="extra"> · +{extra} istek daha</span>{/if}</p>{/if}
  {#if danger}<RiskStrip risks={request.risks} mini={brief} bind:el={strip} onscroll={look} />{/if}
  {#if confirming && request.always}
    <p class="confirm">Bundan sonra sormadan izin verilecek: <b>{reveal(request.always)}</b></p>
  {:else if brief}
    <!-- Komut ayrıntıda, tamamıyla. -->
  {:else if files.length}
    <div class="files">
      {#each files as file (file.path)}
        {#if onfile}
          <button class="file" onclick={onfile} title="{file.path} · tam farkı göster">
            <span class="name mono">{file.name}</span><span class="add">+{file.added}</span><span class="del">−{file.removed}</span>
          </button>
        {:else}
          <span class="file" title={file.path} aria-label="{file.name} {lineCounts(file.added, file.removed)}">
            <span class="name mono">{file.name}</span><span class="add">+{file.added}</span><span class="del">−{file.removed}</span>
          </span>
        {/if}
      {/each}
      {#if moreFiles > 0}<span class="more">+{moreFiles} dosya</span>{/if}
    </div>
  {:else if text}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <code class="detail mono" class:mini={onfile} class:low={danger} bind:this={box} onscroll={look} tabindex={request.full ? 0 : undefined}>{text}</code>
  {/if}
  {#if request.clipped && request.actionable && !brief}<p class="cut">Çok uzun, tamamı burada gösterilemiyor. İzni {toolName(request.tool)} penceresinde ver.</p>{/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if request.actionable && confirming}
    <div class="actions">
      <button class="deny" disabled={busy} onclick={() => (confirming = false)}>Vazgeç</button>
      <button class="allow" disabled={busy} onclick={() => decide('always')}>Evet, her zaman</button>
    </div>
  {:else if request.actionable}
    <div class="actions">
      {#if !compact && keyed && (keys.approve || keys.deny)}
        <span class="keys" title="Klavye kısayolları">
          {#if danger}Kısayolla onaylanmaz{:else if keys.approve && canAllow}<kbd>{keys.approve}</kbd>{' onayla'}{/if}{#if (danger || (keys.approve && canAllow)) && keys.deny}{' · '}{/if}{#if keys.deny}<kbd>{keys.deny}</kbd>{' reddet'}{/if}
        </span>
      {/if}
      <button class="deny" disabled={busy} onclick={() => decide('deny')}>Reddet</button>
      {#if request.always && canAllow && !danger && !compact}
        <button class="deny always" disabled={busy} onclick={() => (confirming = true)} title={request.always}>Her zaman izin ver</button>
      {/if}
      {#if canAllow}
        <button class="allow" class:danger disabled={busy} onclick={() => decide('allow')}>İzin ver</button>
      {:else if brief}
        <button class="allow danger" disabled={busy} onclick={more}>İncele</button>
      {:else if request.clipped}
        <button class="allow" disabled={busy} onclick={inTool}>{toolName(request.tool)} içinde aç</button>
      {:else}
        <button class="allow" disabled={busy} onclick={more}>{onfile ? 'Tamamını gör' : 'Devamını gör'}</button>
      {/if}
    </div>
  {:else}
    <!-- Karar araçta verilecek; kart yalnız bilgi. Araç ilerleyince kendiliğinden kalkar, istenirse kapatılır. -->
    <div class="actions">
      <p class="native">Kararı {toolName(request.tool)} penceresinde ver.</p>
      <button class="deny" disabled={busy} onclick={async () => (error = await passToTool(request.id))}>Kapat</button>
    </div>
  {/if}
</section>

<style>
  .card {
    display: grid;
    /* Uzun komut ya da dosya adı kartı genişletmez; kısalır. */
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .who {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who b {
    color: var(--text);
    font-weight: 600;
  }
  .demo {
    font-size: var(--fs-10-5);
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--surface-3);
    color: var(--text-3);
  }
  .go {
    flex: none;
    font-size: var(--fs-11);
    color: var(--text-3);
    padding: 1px 6px;
    border-radius: 6px;
  }
  .go:hover {
    color: var(--text);
    background: var(--surface-3);
  }
  .left {
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
  }
  .left.low {
    color: var(--text);
  }
  .action {
    margin: 0;
    font-weight: 600;
  }
  .extra {
    font-weight: 400;
    color: var(--text-3);
  }
  /* Komut terminal kutusunda (Faz 1 §2.4): koyu zemin, "$" istemi. */
  .detail::before {
    content: '$ ';
    color: var(--teal);
  }
  .detail {
    display: block;
    padding: 6px 10px;
    border-radius: 9px;
    background: var(--ka-50);
    box-shadow: inset 0 0 0 1px var(--line);
    color: #e9ecf5;
    font-size: var(--fs-12);
    line-height: 1.35;
    /* Komutun tamamı okunur: satırlar korunur, uzun satır alta iner, sığmayan kutunun içinde kayar. */
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 180px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }
  /* Üstte risk uyarısı varken düğmeler de ekranda kalsın. */
  .detail.low {
    max-height: 110px;
  }
  .detail.mini {
    max-height: calc(3 * 1.35em + 12px);
    box-sizing: border-box;
  }
  .cut {
    margin: 0;
    font-size: var(--fs-11-5);
    color: var(--text-2);
  }
  .files {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .file {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    padding: 5px 9px;
    border-radius: 8px;
    /* Hem minideki hem ayrıntıdaki kart zemininde seçilsin. */
    background: color-mix(in srgb, var(--text) 7%, transparent);
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
  }
  button.file:hover {
    background: color-mix(in srgb, var(--text) 13%, transparent);
  }
  .name {
    color: #e7e2ff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .add {
    color: var(--green);
  }
  .del {
    color: var(--red);
  }
  .more {
    flex: none;
    font-size: var(--fs-11-5);
    color: var(--text-3);
  }
  .confirm {
    margin: 0;
    padding: 6px 9px;
    border-radius: 8px;
    background: var(--surface);
    font-size: var(--fs-12);
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .confirm b {
    color: var(--text);
    font-weight: 600;
  }
  /* Dar adada üç düğme sığmazsa taşmaz: yalnız "Her zaman izin ver" kısalır, yazı "…" ile biter (9 Kasım 23:09). */
  .actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .keys {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-10-5);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  kbd {
    font: inherit;
    color: var(--text-2);
  }
  .actions button {
    flex: 0 1 auto;
    min-width: 0;
    padding: 5px 12px;
    border-radius: 9px;
    font-weight: 600;
    font-size: var(--fs-12);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions button:not(.always) {
    flex-shrink: 0;
  }
  .actions button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  /* Cam düğmeler; "İzin ver" tek beyaz ana düğme (sade B: renk yalnız renk alanında). */
  .deny {
    background: var(--glass);
    color: var(--text-2);
    box-shadow:
      inset 0 0 0 1px var(--line),
      inset 0 1px 0 var(--wa-7);
  }
  .deny:hover {
    color: var(--text);
    background: var(--surface-3);
  }
  .allow {
    background: var(--primary-bg);
    color: var(--primary-ink);
    box-shadow: inset 0 0 0 1px var(--primary-line);
  }
  .allow:hover {
    background: var(--primary-bg-hover);
  }
  .allow.danger {
    background: color-mix(in srgb, var(--risk) 24%, transparent);
    color: var(--text);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--risk) 55%, transparent);
  }
  .allow.danger:hover {
    background: color-mix(in srgb, var(--risk) 34%, transparent);
  }
  /* Sade: küçük kart; renkler aynı, izin düğmesi durum renginde. */
  .compact {
    gap: 8px;
    background: none;
  }
  .compact .who b,
  .compact .who small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .compact .who b {
    font-size: var(--fs-13);
  }
  .compact .detail {
    max-height: calc(2 * 1.35em + 12px);
    box-sizing: border-box;
  }
  .compact .actions button {
    height: 30px;
    border-radius: 10px;
  }
  .compact .allow,
  .compact .allow:hover {
    background: var(--st-approval);
    color: #2a1a00;
    box-shadow: none;
  }
  .native,
  .error {
    flex: 1;
    margin: 0;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .error {
    color: var(--text-2);
  }
  .later {
    flex: none;
    padding: 2px 9px;
    border-radius: 999px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .later:hover {
    color: var(--text);
    background: var(--surface-2);
  }
</style>
