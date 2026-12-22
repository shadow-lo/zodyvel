<script lang="ts" module>
  // Renk alanı (sade tasarım B, Faz 1; design/sade-B-v2.html §4): dalgalı ışığın (Aura) yerine. Durum başına
  // önceden çizilmiş degrade katmanı; hepsi baştan yerinde durur, yalnız etkin olanın opacity'si 1'dir.
  // Durum değişince katmanlar opacity ile geçiş yapar ve alan bir kez (700 ms) transform ile yerine oturur.
  // Sonsuz animasyon yok; geçiş bitince alan durağandır.
  export type FieldState = 'working' | 'approval' | 'done' | 'error' | 'remote' | 'music' | 'shelf';
  const STATES: FieldState[] = ['working', 'approval', 'done', 'error', 'remote', 'music', 'shelf'];
</script>

<script lang="ts">
  interface Props {
    state: FieldState;
    /** Ayrıntı ekranı: alan sol üst köşede ve daha zayıf. Değilse sahnenin sol yarısını doldurur. */
    detail?: boolean;
    /** 0..1: katmanın gücü (rafta sürükleme vurgusu hafif). */
    strength?: number;
    reduce?: boolean;
  }
  let { state, detail = false, strength = 1, reduce = false }: Props = $props();

  let el: HTMLDivElement;
  let last: FieldState | null = null;
  // Tek seferlik "yerine oturma": ilk görünüşte ve her durum değişiminde bir kez. Web Animations API,
  // yalnız transform/opacity; bitince öğede hiçbir animasyon kalmaz.
  $effect(() => {
    const s = state;
    if (s === last) return;
    last = s;
    if (reduce || !el) return;
    el.animate([{ transform: 'scale(1.06)', opacity: 0.55 }, { transform: 'none', opacity: 1 }], {
      duration: 700,
      easing: 'cubic-bezier(0.3, 0.7, 0.2, 1)',
    });
  });
</script>

<div class="field" class:detail class:reduce bind:this={el} style:--s={strength} aria-hidden="true">
  {#each STATES as k (k)}
    <span class:on={k === state} style:--c="var(--st-{k})"></span>
  {/each}
</div>

<style>
  .field {
    position: absolute;
    inset: 0;
    pointer-events: none;
    transform-origin: 0 0;
    opacity: var(--s);
  }
  span {
    position: absolute;
    inset: 0;
    opacity: 0;
    transition: opacity var(--t-slow) var(--ease);
    background: linear-gradient(
      100deg,
      color-mix(in srgb, var(--c) 62%, transparent) 0%,
      color-mix(in srgb, var(--c) 22%, transparent) 38%,
      transparent 72%
    );
  }
  .detail span {
    background: radial-gradient(90% 120% at 0% 0%, color-mix(in srgb, var(--c) 30%, transparent), transparent 60%);
  }
  span.on {
    opacity: 1;
  }
  .reduce span {
    transition: none;
  }
</style>
