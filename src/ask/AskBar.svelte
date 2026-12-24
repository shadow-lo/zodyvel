<script lang="ts">
  // "Zody'ye sor" mini çubuğu (kendi saydam penceresi, ask.rs): kısayolla ekranın üstünden düşerek gelir, ada açılmaz.
  // Hesap burada yerel yapılır (calc.ts, eval yok); diğer her şey adadaki Zody sohbet yoluna gider (ask-link) ve
  // cevaplar buraya yansır. Esc: kapanır ve odak önceki pencereye döner; dışarı tıklayınca da kapanır.
  // Hareket yalnız transform/opacity; sürekli dönen tek şey "düşünüyor" noktaları ve şeridi, o da yalnız beklerken.
  import { onMount, tick } from 'svelte';
  import { ASK_CARD_TEXT, ASK_EXAMPLES, type AskItem, type AskSnap } from '../lib/ask';
  import { calculate, copyText, formatResult } from '../lib/calc';
  import { call, callOrThrow, on } from '../lib/ipc';
  import { applyTheme } from '../lib/theme';

  type Motion = 'full' | 'less' | 'off';
  interface Prefs {
    island: { motion?: Motion };
    appearance: { theme: string; surface: string; layout: string; pixelTone?: string };
    shortcuts: { ask?: string };
  }

  /** Kapanış animasyonu süresi (CSS .closing ile aynı). */
  const CLOSE_MS = { full: 170, less: 110, off: 0 } as const;

  let phase = $state<'open' | 'closing' | 'closed'>('closed');
  /** Her açılışta artar: animasyonlar baştan oynar. */
  let round = $state(0);
  let query = $state('');
  let items = $state<AskItem[]>([]);
  let busy = $state(false);
  let waiting = $state(false);
  let note = $state<string | null>(null);
  let copied = $state(false);
  let motion = $state<Motion>('full');
  let keyName = $state('');
  let box = $state<HTMLInputElement>();
  let wrap = $state<HTMLDivElement>();
  /** Bu açılışta ilk soru mu (ada yeni görünüm başlatır). */
  let fresh = true;
  /** Son gönderilen (yalnız bellekte; ↑ ile geri gelir). */
  let last = '';
  /** Açılır açılmaz gelen odak kaybı kapatmasın. */
  let armed = false;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;

  const calc = $derived(calculate(query));
  const thinking = $derived(busy || waiting);

  // Cevap gelince yazmaya kaldığın yerden devam (kutu beklerken kapalıydı).
  $effect(() => {
    if (!thinking && phase === 'open') void tick().then(() => box?.focus());
  });

  function prefs(s: Prefs | undefined) {
    if (!s) return;
    applyTheme(s.appearance.theme, s.appearance.surface, s.appearance.layout, s.appearance.pixelTone);
    motion = s.island.motion ?? 'full';
    keyName = s.shortcuts.ask ?? '';
  }

  async function open() {
    clearTimeout(closeTimer);
    query = '';
    items = [];
    note = null;
    copied = false;
    busy = waiting = false;
    fresh = true;
    armed = false;
    round++;
    phase = 'open';
    await tick();
    box?.focus();
    setTimeout(() => (armed = true), 250);
  }

  function close(restore: boolean) {
    if (phase !== 'open') return;
    phase = 'closing';
    closeTimer = setTimeout(() => {
      phase = 'closed';
      void call('ask_hide', { restore });
    }, CLOSE_MS[motion]);
  }

  async function copy(v: number) {
    try {
      await navigator.clipboard.writeText(copyText(v));
      copied = true;
      query = '';
      setTimeout(() => close(true), motion === 'off' ? 0 : 520);
    } catch {
      note = 'Panoya kopyalanamadı.';
    }
  }

  async function send() {
    const text = query.trim();
    if (!text || thinking) return;
    note = null;
    waiting = true;
    try {
      await callOrThrow('ask_send', { text, fresh });
      fresh = false;
      last = text;
      query = '';
    } catch (error) {
      waiting = false;
      note = typeof error === 'string' ? error : 'Zody\'ye iletilemedi.';
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing || phase !== 'open') return;
    if (e.key === 'Escape') {
      e.preventDefault();
      close(true);
    } else if (e.key === 'Enter' && document.activeElement === box) {
      e.preventDefault();
      if (calc !== null) void copy(calc);
      else void send();
    } else if (e.key === 'ArrowUp' && !query && last && document.activeElement === box) {
      e.preventDefault();
      query = last;
    }
  }

  function decide(card: number, allow: boolean) {
    void callOrThrow('ask_decide', { card, allow }).catch(() => (note = 'Karar iletilemedi.'));
  }

  function toIsland() {
    phase = 'closed';
    void call('ask_island');
  }

  function pick(text: string) {
    query = text;
    box?.focus();
  }

  onMount(() => {
    void call<Prefs>('get_settings').then(prefs);
    const stops = [
      on<Prefs>('settings://changed', prefs),
      on('ask://open', () => void open()),
      on('ask://close', () => close(true)),
      on<AskSnap>('ask://reply', snap => {
        if (phase === 'closed') return;
        items = snap.items;
        busy = snap.busy;
        waiting = false;
      }),
    ];
    // Pencere boyu içeriğe uyar (saydam fazlalık alttaki tıklamaları tutmasın).
    const ro = new ResizeObserver(([entry]) => {
      const h = entry?.borderBoxSize?.[0]?.blockSize ?? entry?.contentRect.height ?? 0;
      if (h > 0) void call('ask_size', { height: Math.ceil(h) });
    });
    if (wrap) ro.observe(wrap);
    // İlk kurulum: pencere açılış olayından önce yüklenir; açılış animasyonunu kendisi başlatır.
    void open();
    return () => {
      stops.forEach(stop => stop());
      ro.disconnect();
    };
  });
</script>

<svelte:window {onkeydown} onblur={() => armed && close(false)} />

<div class="wrap" bind:this={wrap} data-motion={motion}>
  {#key round}
    <div class="bar" class:closing={phase === 'closing'} class:closed={phase === 'closed'} class:think={thinking} role="dialog" aria-label="Zody'ye sor">
      <div class="row">
        <span class="eyes" aria-hidden="true"><i></i><i></i></span>
        <input
          bind:this={box}
          bind:value={query}
          maxlength="500"
          spellcheck="false"
          autocomplete="off"
          placeholder="Zody'ye sor ya da iste…"
          aria-label="Zody'ye sor"
          disabled={thinking}
        />
        {#if copied}
          <span class="tag ok">Kopyalandı</span>
        {:else if calc !== null}
          <span class="res">= {formatResult(calc)}</span>
        {:else if thinking}
          <span class="dots" aria-label="Zody düşünüyor"><i></i><i></i><i></i></span>
        {:else if query.trim()}
          <kbd>Enter</kbd>
        {:else if keyName}
          <kbd class="dim">{keyName}</kbd>
        {/if}
      </div>
      <div class="shine" class:on={thinking} aria-hidden="true"></div>

      {#if items.length}
        <div class="ans" aria-live="polite">
          {#each items as m, i (m.id)}
            <div class="msg" class:me={m.me} data-tone={m.tone} style:--i={i}>
              <p>{m.text}</p>
              {#if m.card}
                <div class="card">
                  <span class="warn">!</span>
                  <span class="ct"><b>{m.card.summary}</b><small>{m.card.note ?? ASK_CARD_TEXT[m.card.state]}</small></span>
                  {#if m.card.state === 'waiting'}
                    <button class="no" onclick={() => m.card && decide(m.card.id, false)}>Vazgeç</button>
                    <button class="yes" onclick={() => m.card && decide(m.card.id, true)}>Onayla</button>
                  {/if}
                </div>
              {/if}
              {#if m.more}<button class="more" onclick={toIsland}>Adada aç ›</button>{/if}
            </div>
          {/each}
        </div>
      {:else if !query && !thinking}
        <div class="chips">
          {#each ASK_EXAMPLES as ex, i (ex)}
            <button style:--i={i} onclick={() => pick(ex)}>{ex}</button>
          {/each}
        </div>
      {/if}

      {#if note}<div class="note">{note}</div>{/if}
    </div>
  {/key}
</div>

<style>
  :global(html),
  :global(body.ask-body) {
    background: transparent;
    overflow: hidden;
    user-select: none;
  }
  /* Pencere 640 px; çubuk 600 px, kalan pay gölge için. Üst pay: düşerek gelirken kırpılmasın. */
  .wrap {
    padding: 14px 20px 34px;
  }
  .bar {
    position: relative;
    overflow: hidden;
    border-radius: 22px;
    color: var(--text);
    background:
      linear-gradient(180deg, var(--wa-9), var(--wa-2) 46px),
      rgb(12 13 18 / 0.88);
    border: 1px solid var(--wa-12);
    box-shadow:
      0 1px 0 var(--wa-10) inset,
      0 20px 46px var(--ka-50),
      0 3px 10px var(--ka-35);
    transform-origin: 50% 0;
    animation: drop 460ms var(--spring-open) both;
  }
  .bar.closing {
    animation: lift 170ms cubic-bezier(0.4, 0, 1, 1) both;
  }
  .bar.closed {
    animation: none;
    opacity: 0;
  }
  /* Çentikten düşer: yukarıdan, biraz basık ve küçük gelir, yayla yerine oturur. */
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-28px) scale(0.9, 0.8);
    }
    45% {
      opacity: 1;
    }
  }
  @keyframes lift {
    to {
      opacity: 0;
      transform: translateY(-16px) scale(0.96, 0.9);
    }
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 52px;
    padding: 0 16px 0 18px;
  }
  .eyes {
    display: flex;
    gap: 4px;
    flex: none;
  }
  .eyes i {
    width: 6px;
    height: 12px;
    border-radius: 3px;
    background: var(--accent-2);
    transition: background-color 200ms ease;
    /* Açılışta bir kez göz kırpar. */
    animation: blink 240ms ease 360ms 1 both;
  }
  .think .eyes i {
    background: var(--st-working);
    animation: look 1.6s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      transform: scaleY(0.15);
    }
  }
  @keyframes look {
    0%,
    100% {
      transform: translateX(-1.5px);
    }
    50% {
      transform: translateX(1.5px);
    }
  }
  input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: 17px;
    animation: fade 260ms var(--ease) 90ms both;
  }
  input::placeholder {
    color: var(--text-3);
  }
  input:disabled {
    color: var(--text-2);
  }
  .res {
    flex: none;
    font-size: 18px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    animation: pop 220ms var(--spring-open) both;
  }
  .tag.ok {
    flex: none;
    font-size: var(--fs-12);
    color: var(--done, var(--st-done));
    animation: pop 220ms var(--spring-open) both;
  }
  kbd {
    flex: none;
    font: inherit;
    font-size: var(--fs-11);
    padding: 1px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    color: var(--text-2);
    animation: fade 160ms ease both;
  }
  kbd.dim {
    color: var(--text-3);
    border-color: var(--line);
  }
  .dots {
    flex: none;
    display: flex;
    gap: 4px;
  }
  .dots i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--st-working);
    animation: hop 900ms ease-in-out infinite;
  }
  .dots i:nth-child(2) {
    animation-delay: 120ms;
  }
  .dots i:nth-child(3) {
    animation-delay: 240ms;
  }
  @keyframes hop {
    0%,
    60%,
    100% {
      transform: translateY(0);
      opacity: 0.55;
    }
    30% {
      transform: translateY(-4px);
      opacity: 1;
    }
  }
  /* Beklerken alt kenarda ince ışık geçer (yalnız transform). */
  .shine {
    position: absolute;
    left: 0;
    right: 0;
    top: 51px;
    height: 1px;
    overflow: hidden;
    opacity: 0;
    transition: opacity 200ms ease;
  }
  .shine.on {
    opacity: 1;
  }
  .shine.on::after {
    content: '';
    position: absolute;
    inset: 0;
    width: 40%;
    background: linear-gradient(90deg, transparent, var(--st-working), transparent);
    animation: sweep 1.2s linear infinite;
  }
  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
  .ans {
    max-height: 300px;
    overflow: auto;
    padding: 2px 18px 14px;
    border-top: 1px solid var(--line);
  }
  .msg {
    margin-top: 10px;
    animation: rise 320ms var(--spring-open) both;
    animation-delay: calc(var(--i, 0) * 40ms);
  }
  .msg p {
    margin: 0;
    font-size: var(--fs-13);
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .msg.me p {
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .msg[data-tone='ok'] p {
    color: var(--text);
  }
  .msg[data-tone='warn'] p {
    color: var(--st-approval);
  }
  .msg[data-tone='error'] p {
    color: var(--st-error);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(-8px) scale(0.98);
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.85);
    }
  }
  .card {
    margin-top: 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--wa-4);
  }
  .card .warn {
    width: 20px;
    height: 20px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: var(--fs-11);
    font-weight: 700;
    color: var(--st-approval);
    background: var(--wa-6);
  }
  .ct {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: var(--fs-12);
  }
  .ct small {
    color: var(--text-3);
  }
  .card button {
    flex: none;
    height: 26px;
    padding: 0 12px;
    border-radius: 999px;
    font-size: var(--fs-12);
    border: 1px solid var(--line);
    color: var(--text-2);
  }
  .card .yes {
    background: var(--text);
    border-color: var(--text);
    color: var(--bg, #101119);
    font-weight: 600;
  }
  .more {
    margin-top: 6px;
    font-size: var(--fs-12);
    color: var(--accent-soft);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 0 16px 14px 18px;
  }
  .chips button {
    height: 26px;
    padding: 0 11px;
    border-radius: 999px;
    font-size: var(--fs-12);
    color: var(--text-2);
    background: var(--wa-5);
    border: 1px solid var(--line);
    animation: rise 340ms var(--spring-open) both;
    animation-delay: calc(140ms + var(--i, 0) * 35ms);
  }
  .chips button:hover {
    color: var(--text);
    background: var(--wa-9);
  }
  .note {
    padding: 0 18px 12px;
    font-size: var(--fs-12);
    color: var(--text-2);
    animation: fade 160ms ease both;
  }
  /* Hareket: Az kısa ve taşmasız, Kapalı hiç (Ayarlar › Ada › Hareket). */
  [data-motion='less'] .bar {
    animation-duration: 200ms;
    animation-timing-function: var(--ease);
  }
  [data-motion='less'] .bar.closing {
    animation-duration: 110ms;
  }
  [data-motion='off'] *,
  [data-motion='off'] *::after {
    animation: none !important;
    transition: none !important;
  }
</style>
