<script lang="ts">
  // Bildirim sahnesinin çizimi (Morf; durum ve süreler shell/stage.svelte.ts). Zemin tek öğedir ve yalnız ölçeklenir:
  // çentikten karta yayla büyür, sıradaki gelince hafifçe çöküp geri gelir, sonunda çentiğe toplanır. İçerik giriştekiler
  // sırayla aşağıdan, çıkışta önce solar. Hareket Az: kısa, yaysız, sırasız. Kapalı: doğrudan görünür. Yalnız
  // transform/opacity; kart dururken tek hareket kalan süreyi gösteren çizgidir (fare üstündeyken durur).
  import { untrack } from 'svelte';
  import { LEAVE, play, SPRING } from '../../dock/flip';
  import { risky } from '../../lib/approval';
  import { data } from '../../lib/store.svelte';
  import type { ZodyMood } from '../../lib/types';
  import type { Size } from '../levels';
  import { FADE_MS, FOLD_MS, FOLD_WAIT_MS, IN_MS } from '../shell/stage-times';
  import type { IslandShell } from '../shell/shell.svelte';
  import { winIcon } from '../../lib/win-notes.svelte';
  import { reachable } from '../../lib/agent-hold';
  import DeniedList from './DeniedList.svelte';
  import Finish from './Finish.svelte';
  import NoticeCard from './NoticeCard.svelte';
  import NoticeQueue from './NoticeQueue.svelte';
  import NoticeWrite from './NoticeWrite.svelte';
  import WaterCard from './WaterCard.svelte';

  let { s }: { s: IslandShell } = $props();
  const stage = $derived(s.stage);
  const card = $derived(stage.card);
  const size = $derived(stage.size);
  const dim = $derived(`${size.w}x${size.h}`);

  const TONE: Partial<Record<ZodyMood, string>> = { attention: 'var(--amber)', done: 'var(--green)', error: 'var(--red)' };
  /** Riskli onay isteği: kart da Zody de uyarı renginde. */
  const danger = $derived(stage.request !== null && stage.request !== undefined && risky(stage.request));
  const tone = $derived(danger ? 'var(--risk)' : card?.tab === 'today' || card?.tab === 'meters' || card?.tab === 'modes' ? 'var(--accent-2)' : (TONE[card?.mood ?? 'idle'] ?? 'var(--accent-soft)'));

  let bg = $state<HTMLElement>();
  let inner = $state<HTMLElement>();
  let bar = $state<HTMLElement>();
  let corner = $state<HTMLElement>();
  /** Zeminin son görünen boyu; kart değişince hareket oradan başlar. */
  let seen: Size | null = null;
  /** İçerik çıkışta söndürüldü: yerine yenisi gelirse yeniden belirip solmasın. */
  let faded = false;
  /** Zeminde son oynatılan kart. */
  let played = '';

  const px = (el: HTMLElement): Size => {
    const r = el.getBoundingClientRect();
    return { w: r.width, h: r.height };
  };
  const scaled = (a: Size, b: Size) => ({ transform: `scale(${a.w / b.w}, ${a.h / b.h})` });
  const near = (a: Size, b: Size) => Math.abs(a.w - b.w) < 2 && Math.abs(a.h - b.h) < 2;

  // Kart değişmeden hemen önce: yarıda kalan hareketin o anki boyu.
  $effect.pre(() => {
    void card?.key;
    void stage.leaving;
    void dim;
    untrack(() => (seen = bg ? px(bg) : null));
  });

  $effect(() => {
    void dim;
    if (!card?.key || !bg || stage.leaving) return;
    untrack(() => {
      if (!bg) return;
      const to = size;
      const from = seen ?? stage.rest;
      const same = played === card?.key && seen !== null;
      played = card?.key ?? '';
      for (const a of bg.getAnimations()) a.cancel();
      // Toplanırken aynı kart geri istendi: sönen yazı da geri gelir.
      if (faded && inner) for (const a of inner.getAnimations()) a.cancel();
      faded = false;
      if (near(from, to)) play(bg, [{ transform: 'none' }, { transform: s.motion === 'full' ? 'scale(0.955, 0.9)' : 'none' }, { transform: 'none' }], 420, s.motion);
      else play(bg, [scaled(from, to), { transform: 'none' }], IN_MS, s.motion, { easing: SPRING });
      // Dock'taki kart alttan sabittir: liste ya da yazı kutusu açılınca yüz bir anda sıçramasın, zeminle yükselsin.
      if (s.dock && same && Math.abs(to.h - from.h) >= 2 && s.motion === 'full') {
        for (const el of [inner, corner]) if (el) play(el, [{ transform: `translateY(${to.h - from.h}px)` }, { transform: 'none' }], IN_MS, s.motion, { easing: SPRING });
      }
    });
  });

  $effect(() => {
    if (!stage.leaving) return;
    untrack(() => {
      if (!bg) return;
      const from = seen ?? size;
      for (const a of bg.getAnimations()) a.cancel();
      if (inner) play(inner, [{ opacity: 1 }, { opacity: 0 }], FADE_MS, s.motion, { fill: 'both' });
      faded = true;
      play(bg, [scaled(from, size), scaled(stage.rest, size)], FOLD_MS, s.motion, { easing: LEAVE, delay: FOLD_WAIT_MS, fill: 'both' });
    });
  });

  /** İçeriğin parçaları sırayla dökülür. Bitiş ve su kartı kendi girişini oynatır, onlar tek parça gelir. */
  function pour(el: HTMLElement) {
    const first = seen === null;
    const kids = card?.finish ? [el] : [...(el.querySelector('.card-in')?.children ?? [])].filter(c => !c.classList.contains('hit'));
    kids.forEach((c, i) =>
      play(c, [{ opacity: 0, transform: s.motion === 'full' ? 'translateY(9px) scale(0.97)' : 'none' }, { opacity: 1, transform: 'none' }], 320, s.motion, { delay: (first ? 150 : 130) + i * 60 }),
    );
  }
  function lift(_el: Element) {
    const full = s.motion === 'full';
    return { duration: faded || s.motion === 'off' ? 0 : full ? 170 : 120, css: (t: number) => `opacity: ${t}; transform: translateY(${full ? (1 - t) * -12 : 0}px)` };
  }

  // Kalan süre çizgisi: sayaç notice.svelte.ts'de, burada yalnız gösterimi. Fare üstündeyken durur.
  $effect(() => {
    const el = bar;
    const on = s.notices.ticking;
    void s.notices.epoch;
    if (!el || !on || s.motion === 'off') return;
    return untrack(() => {
      const key = stage.card?.key;
      if (!key) return;
      const left = s.notices.leftOf(key);
      for (const a of el.getAnimations()) a.cancel();
      const run = el.animate([{ transform: `scaleX(${left / (s.notices.hold ?? left)})` }, { transform: 'scaleX(0)' }], { duration: left, fill: 'both' });
      return () => run.pause();
    });
  });
  const counted = $derived(s.notices.waiting > 0 ? `+${s.notices.waiting} sırada` : '');
  function nudge(el: HTMLElement) {
    play(el, [{ transform: 'translateY(-5px)', opacity: 0 }, { transform: 'none', opacity: 1 }], 200, s.motion);
  }
  /** Kartın altına açılan liste ya da yazı kutusu. */
  function drop(el: HTMLElement) {
    [...el.children].forEach((c, i) => play(c, [{ opacity: 0, transform: s.motion === 'full' ? 'translateY(9px)' : 'none' }, { opacity: 1, transform: 'none' }], 260, s.motion, { delay: 60 + i * 40 }));
  }
  const listed = $derived(stage.mode === 'list');
  const canShrink = $derived(Boolean(stage.request?.actionable) && !card?.finish);
  const icon = $derived(card?.win ? winIcon(card.win.aumid) : null);
</script>

{#if card}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="stage" class:leaving={stage.leaving} style:width="{size.w}px" style:height="{size.h}px" style:--k={tone} style:--amber={danger ? 'var(--risk)' : null} style:--br="{card.finish ? 22 : 26}px" onpointerenter={stage.enter} onpointerleave={stage.leave}>
    <div class="bg" bind:this={bg}></div>
    {#key card.key}
      <div class="in" bind:this={inner} use:pour out:lift>
        <div class="face" style:height="{stage.face.h}px">
        {#if card.finish?.kind === 'water'}
          <WaterCard notice={card} reduce={s.reduce} onaction={s.router.finishAction} />
        {:else if card.finish}
          <Finish notice={card} reduce={s.reduce} onopen={() => s.router.openNotch()} onaction={s.router.finishAction} />
        {:else}
          <NoticeCard notice={card} request={stage.request} {icon} photo={card.win?.photo ?? null} onopen={() => s.router.openNotch()} onanswer={s.router.answerCard} onpick={s.router.answerQuestion} canWrite={s.router.canWrite(card.ai?.session)} writing={stage.mode === 'write'} onwrite={() => (stage.mode = 'write')} />
        {/if}
        </div>
        {#if listed}
          <div use:drop><NoticeQueue rows={s.notices.rows} onfront={s.notices.front} /></div>
        {:else if stage.mode === 'write' && card.ai}
          {@const to = card.ai}
          <NoticeWrite project={to.project} onsend={text => s.router.writeCard(to.session, text)} onclose={() => (stage.mode = 'card')} />
        {:else if stage.denied?.denied?.length}
          {@const from = stage.denied}
          <div use:drop><DeniedList rows={from.denied ?? []} can={s.features.agentNotes && reachable(from)} onretry={id => s.router.retryDenied(from.id, id)} onopen={() => s.router.openNotch()} /></div>
        {/if}
      </div>
    {/key}
    {#if s.notices.hold !== null && s.motion !== 'off'}
      {#key card.key}<i class="life" bind:this={bar} aria-hidden="true"></i>{/key}
    {/if}
    <!-- Köşede mikrofon/kamera noktası varsa düğmeler onun soluna kayar. -->
    <span class="corner" bind:this={corner} style:right={s.privacyAt ? '20px' : null}>
      {#if counted}{#key counted}<button use:nudge disabled={stage.mode === 'write'} aria-expanded={listed} onclick={() => (listed ? (s.notices.skip(), (stage.mode = 'card')) : (stage.mode = 'list'))}>{listed ? 'Sıradakileri geç' : counted}</button>{/key}{/if}
      {#if canShrink}<button onclick={s.notices.shrink} title="Cevaplamadan çentiğe indir">Küçült</button>{/if}
    </span>
  </div>
{/if}

<style>
  .stage {
    position: absolute;
    top: 0;
    left: 50%;
    translate: -50% 0;
  }
  .bg {
    position: absolute;
    inset: 0;
    background: var(--island);
    border-radius: 0 0 var(--br) var(--br);
    transform-origin: 50% 0;
  }
  /* Dock'taki kart sol alta yaslı, dört köşesi yuvarlak; Dock'taki Zody'nin yanından büyür. */
  :global(.at-dock) .stage {
    top: auto;
    bottom: 0;
    left: 0;
    translate: none;
  }
  :global(.at-dock) .bg {
    border-radius: var(--br);
    transform-origin: 0 100%;
  }
  .in {
    position: absolute;
    inset: 0;
  }
  .face {
    position: relative;
  }
  .life {
    position: absolute;
    left: 26px;
    right: 26px;
    bottom: 5px;
    height: 2px;
    border-radius: 1px;
    background: var(--k);
    opacity: 0.85;
    transform-origin: 0 0;
    pointer-events: none;
  }
  .corner {
    position: absolute;
    top: 4px;
    right: 8px;
    display: flex;
  }
  .corner button {
    height: 20px;
    padding: 0 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .corner button:enabled:hover {
    color: var(--text);
  }
  .leaving {
    pointer-events: none;
  }
  .leaving .life,
  .leaving .corner {
    visibility: hidden;
  }
</style>
