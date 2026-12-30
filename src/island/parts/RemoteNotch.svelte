<script lang="ts">
  // Uzaktan Kontrol çentiği (Faz 14b; eskiz design/uzaktan-kontrol.html ekran 2, 3, 4).
  // Çalışırken: ince hap "Zody kontrolde · süre · adım · Durdur" + sabit turuncu çizgili şerit.
  // Duraklamada: soru + düğmeler (sarı). Bitişte: sonuç kartı. Yalnız transform/opacity; boşta animasyon yok,
  // çizgili şerit sabit bir desen. Sayaçları ada kabuğu saniyede bir günceller (yalnız görev sürerken).
  import Zody from '../../mascot/Zody.svelte';
  import { clock, type RemoteView } from '../../lib/remote';

  interface Props {
    view: RemoteView;
    reduce?: boolean;
    onstop: () => void;
    onresume: () => void;
    onallow: () => void;
    onconfirm: () => void;
    onclose: () => void;
    onhold: (hold: boolean) => void;
  }
  let { view, reduce = false, onstop, onresume, onallow, onconfirm, onclose, onhold }: Props = $props();

  const color = $derived(
    { violet: 'var(--accent)', amber: 'var(--amber)', green: 'var(--green)', gray: 'var(--text-3)', red: 'var(--red)' }[view.tone],
  );
  const answer = $derived(view.answerMs === null ? '' : `${clock(view.answerMs)} · sonra biter`);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="rn" class:run={view.kind === 'running'} class:reduce style:--k={color} onmouseenter={() => onhold(true)} onmouseleave={() => onhold(false)}>
  {#if view.kind === 'running'}
    <span class="z"><Zody mood={view.face} size={24} bare /></span>
    <b>{view.title}</b>
    <span class="tm" aria-label="Geçen süre">{clock(view.elapsedMs)}</span>
    <span class="st" aria-label="Adım">{view.detail}</span>
    <button class="btn stop" onclick={onstop} aria-label="Görevi durdur (Ctrl+Alt+Z)">
      <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="6.5" y="6.5" width="11" height="11" rx="2" /></svg>Durdur
    </button>
    <span class="stripe" aria-hidden="true"></span>
  {:else}
    <span class="gl" aria-hidden="true"></span>
    <span class="zc"><Zody mood={view.face} size={46} /></span>
    <span class="tx">
      {#if view.tag}<small>{view.tag}</small>{/if}
      <b class="ttl">{view.title}</b>
      <span class="dt">{view.detail}</span>
      <span class="btns">
        {#if view.kind === 'input'}
          <button class="btn" onclick={onstop}>Bitir</button>
          <button class="btn go" onclick={onresume}>Devam</button>
        {:else if view.kind === 'app'}
          <button class="btn" onclick={onstop}>Görevi bitir</button>
          <button class="btn go" onclick={onallow}>İzin ver, devam</button>
        {:else if view.kind === 'card'}
          <button class="btn" onclick={onstop}>Görevi bitir</button>
          <button class="btn go" onclick={onconfirm}>Onayla, devam</button>
        {:else}
          <button class="btn go" onclick={onclose}>Tamam</button>
        {/if}
        {#if answer}<span class="cdn">{answer}</span>{/if}
      </span>
    </span>
  {/if}
</div>

<style>
  .rn {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 10px;
    border-radius: calc(22px * var(--top-r, 0)) calc(22px * var(--top-r, 0)) 22px 22px;
    overflow: hidden;
    color: var(--text);
  }
  .rn.run {
    gap: 8px;
    padding-bottom: 3px;
  }
  /* Uzun dillerde önce adım, sonra başlık kısalır; Durdur düğmesi hep görünür. */
  .rn.run > b,
  .rn.run > .st {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rn.run > .st {
    flex-shrink: 8;
  }
  .z {
    flex: none;
    display: block;
    line-height: 0;
  }
  b {
    font-size: var(--fs-13);
    font-weight: 650;
    white-space: nowrap;
  }
  .tm,
  .st {
    font-size: var(--fs-s);
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .st {
    margin-right: auto;
    color: var(--text-3);
  }
  .btn {
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-s);
    padding: 3px 10px;
    border-radius: 10px;
    color: var(--text);
    background: var(--surface-2);
    box-shadow: inset 0 1px 0 var(--wa-8);
  }
  .btn:hover {
    background: var(--surface-3);
  }
  .btn svg {
    width: 12px;
    height: 12px;
    fill: currentColor;
    stroke: none;
  }
  .stop {
    flex: none;
    color: #ffd3cc;
  }
  .btn.go {
    background: linear-gradient(180deg, color-mix(in srgb, var(--k) 55%, #fff), var(--k));
    color: var(--on-amber);
    font-weight: 650;
    box-shadow: 0 0 12px color-mix(in srgb, var(--k) 40%, transparent);
  }
  /* Turuncu çizgili şerit: sabit desen (hareket yok). */
  .stripe {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 3px;
    background: repeating-linear-gradient(115deg, var(--working) 0 7px, color-mix(in srgb, var(--working) 35%, transparent) 7px 14px);
    opacity: 0.9;
  }

  /* Duraklama ve bitiş kartı */
  .gl {
    position: absolute;
    inset: 0;
    background: radial-gradient(55% 110% at 30% 120%, color-mix(in srgb, var(--k) 24%, transparent), transparent 70%);
    pointer-events: none;
  }
  .zc {
    position: relative;
    flex: none;
    line-height: 0;
  }
  .tx {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 6px 0 8px;
  }
  small {
    font-size: var(--fs-xs);
    color: var(--k);
    font-weight: 600;
  }
  .ttl {
    font-size: var(--fs-l);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dt {
    font-size: var(--fs-s);
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .btns {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 7px;
  }
  .cdn {
    margin-left: 4px;
    font-size: var(--fs-xs);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  @media (prefers-reduced-motion: no-preference) {
    .tx {
      animation: slide-in var(--t-base) var(--ease) 80ms both;
    }
    @keyframes slide-in {
      from {
        opacity: 0;
        transform: translateY(-6px);
      }
    }
  }
</style>
