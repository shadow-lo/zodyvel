<script lang="ts">
  // Zody Dots (Z2): imza öğe. Yön "B + A dokunuşları" (design/zody-tema.html, analiz/dots/rapor.md): 5 noktalı
  // Nabız Hattı her durumda kısa bir hareket cümlesi oynatıp statik bir duruşta kalır; limitte yanan nokta = kalan
  // yüzde, iki sıra = iki hesap. A'dan: yanındaki Zody beklerken fare gelince bir kez göz kırpar, bitince gülümser.
  // Girdi yalnız durum adı ve sayılar (lib/dots.ts). Hareketin tamamı CSS transform/opacity: duruş `i`'nin
  // transform'u (geçişle), döngü ya da tek seferlik cümle `b`'nin animasyonu, renk `b::after`'ın opaklığı.
  // Döngü yalnız düşünürken ve çalışırken; boşta hiçbir şey kıpırdamaz (0 kare). G12 Az'da döngü bir kez oynar,
  // Kapalı'da (ada .reduce-motion) hiç oynamaz; dinlenmede (.resting) ve `paused` iken durur.
  import Zody from '../../mascot/Zody.svelte';
  import { DOT_COUNT, DOT_LABEL, dotRows, faceMood, LOOPING, type DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';

  interface Props {
    state: DotState;
    /** Tema yerleşimi (lib/theme.ts `dots`): sıra sayısı, göz kırpma, gülümseme. */
    slot: DotsSlot;
    /** Hesap başına kalan limit yüzdesi (yalnız `limit` durumunda çizilir). */
    limits?: readonly (number | null)[];
    /** Yanında Zody'nin yüzü (px); 0: yalnız noktalar. */
    face?: number;
    /** Görünmüyor: döngüler durur. */
    paused?: boolean;
    /** Z3: yüz üstte, noktalar altında (açık adanın Zody alanı). */
    stack?: boolean;
    /** Z3: belirirken beklerken bir kez göz kırpar (ada açılınca "selam"; döngü değil). */
    greet?: boolean;
    /** Z3: yüz çerçeveli (ekranlı Zody); hapta yalnız gözler. */
    framed?: boolean;
    /** Çentik hapı (7.12.2026): AI çalışırken/düşünürken döngü dinlenmede de sürer ve biraz daha
     *  belirgindir; imleç hapta durmadığı için dinlenme hep açık olurdu. Boşta yine hiçbir şey oynamaz. */
    live?: boolean;
    /** Noktalar çizilsin mi (çentik: yalnız AI gerçekten bir şey yaparken; yoksa yalnız gözler). */
    dots?: boolean;
    /** Ses (S1b) `dinliyor`: mikrofon düzeyi 0–100; noktalar yalnız transform ile boy atar (saniyede ≤10 güncelleme). */
    level?: number;
  }

  let { state, slot, limits = [], face = 0, paused = false, stack = false, greet = false, framed = false, live = false, level = 0, dots = true }: Props = $props();
  const lv = $derived(state === 'dinliyor' ? Math.max(0, Math.min(100, level)) / 100 : 0);

  const rows = $derived(dotRows(state, limits, slot.rows));
  const once = $derived(!LOOPING.has(state));
  const count = $derived(Math.min(DOT_COUNT, Math.max(1, slot.count)));
  /** A dokunuşu: gülümseme kapalıysa "bitti"de yüz nötr kalır (noktalar yine yay çizer). */
  const mood = $derived(state === 'bitti' && !slot.smile ? 'idle' : faceMood(state));
  /** Gözler noktalarla aynı renkte: düşünürken mor, çalışırken turuncu (yoksa gözler çay yeşili, noktalar başka
   *  renk kalıyordu). Diğer durumlarda Zody'nin kendi durum rengi zaten noktalarla uyumlu. */
  const EYE: Partial<Record<DotState, string>> = { dusunuyor: 'var(--accent)', calisiyor: 'var(--st-working)', arkada: 'var(--st-working)' };
  const eye = $derived(EYE[state]);
  const label = $derived(
    state === 'limit' && rows.length > 0 && limits.length > 0 ? `${DOT_LABEL.limit}: ${rows.map(r => `${r.lit}/${count}`).join(', ')}` : DOT_LABEL[state],
  );
</script>

<span class="zd" data-state={state} style:--lv={lv} class:paused class:stack class:greet class:live class:blink={slot.blink} role="img" aria-label={label}>
  {#if face > 0}
    <span class="face"><Zody {mood} size={face} bare={!framed} eyeColor={eye} body={framed ? 'var(--wa-16)' : undefined} /></span>
  {/if}
  {#if dots}
  <span class="dots" class:two={rows.length > 1}>
    {#each rows as row, r (r)}
      <span class="row" class:once data-level={row.level}>
        {#each { length: count } as _, i (i)}
          <i class:off={i >= row.lit} style:--i={i} style:--k={Math.abs(i - (count - 1) / 2)}><b class:once></b></i>
        {/each}
      </span>
    {/each}
  </span>
  {/if}
</span>

<style>
  .zd {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }
  .face {
    display: inline-flex;
  }
  .stack {
    flex-direction: column;
    gap: 9px;
  }
  .dots {
    display: inline-flex;
    flex-direction: column;
    gap: var(--dot-row-gap);
    --zd-s: var(--dot-size);
    --zd-g: var(--dot-gap);
  }
  .row {
    display: flex;
    gap: var(--zd-g);
    --lc: var(--dot-on);
    /* Kaymalar nokta boyuna göre (eskiz 6 px noktada çizildi): 3 px'lik karoda kayan nokta komşusuna değmez,
       yukarı zıplayan nokta satırdan taşmaz; 6,5 px'lik Zody alanında oran aynı kalır. */
    --u: calc(var(--zd-s) / 6);
  }
  .row[data-level='low'] {
    --lc: var(--dot-low);
  }
  .row[data-level='empty'] {
    --lc: var(--dot-empty);
  }
  /* İki hesap: iki ince sıra, adaya sığsın diye nokta biraz küçük. Bulunduğu yerin nokta boyuna oranlı (eskiden
     sabit 5 px: küçük Zody alanında iki sıra tek sıradan iri, büyükte aynı boy kalıyordu). */
  .two {
    gap: calc(var(--dot-size) * 0.5);
    --zd-s: calc(var(--dot-size) * 0.84);
    --zd-g: calc(var(--dot-gap) * 0.84);
  }

  /* Duruş: i'nin transform/opaklığı, durum değişince yay eğrisiyle (soldan sağa küçük kademe). */
  i {
    position: relative;
    display: block;
    flex: none;
    width: var(--zd-s);
    height: var(--zd-s);
    transform: translate(calc(var(--u) * var(--x, 0)), calc(var(--u) * var(--y, 0))) scale(var(--s, 1));
    opacity: var(--o, 1);
    transition:
      transform 460ms var(--spring) calc(var(--i) * var(--stagger)),
      opacity 320ms var(--ease) calc(var(--i) * 60ms);
  }
  b {
    position: absolute;
    inset: 0;
  }
  /* İki katman, yalnız opaklıkları değişir: beyaz taban (::before) renk gelince söner, renk (::after) yanar.
     Eskiden beyaz taban renkli noktanın altında kalıyor, kenarında açık bir hale bırakıyordu. Renk sönerken
     (--co 1 → 0) eski rengi sönme bitene dek tutar; eskiden renk hemen mora dönüp öyle sönüyordu (turuncu
     noktalar iş bitince bir an mor parlıyordu). Renk gelirken yeni renk hemen yerinde. */
  b::before,
  b::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
  }
  b::before {
    background: var(--dot-on);
    opacity: calc(1 - var(--co, 0));
    transition: opacity 280ms var(--ease);
  }
  b::after {
    background: var(--c, var(--accent));
    opacity: var(--co, 0);
    transition:
      opacity 280ms var(--ease),
      background-color 0s linear calc((1 - var(--co, 0)) * 280ms);
  }
  i.off {
    --o: 0.16 !important;
  }

  /* Kaymalar --u biriminde (6 px noktada px). uyku: hepsi sönük ve hafif aşağıda (soldan sağa sırayla söner). */
  [data-state='uyku'] i {
    --o: 0.26;
    --y: 1;
  }
  /* bekliyor: düz, beyaz; hareket yok. */

  /* dusunuyor: ortadaki üç nokta yukarıda; tek bir parlaklık noktalar boyunca akar (hızlı yanar, yavaş söner). */
  [data-state='dusunuyor'] i:nth-child(n + 2):nth-child(-n + 4) {
    --y: -3;
  }
  [data-state='dusunuyor'] b {
    --c: var(--accent);
    --co: 1;
    opacity: 0.45;
    animation: zd-think 1.6s calc(var(--i) * 1.6s * 5 / 48) infinite;
  }
  /* calisiyor: düz; noktalar sırayla kısa bir nabız atar. */
  [data-state='calisiyor'] b {
    --c: var(--st-working);
    --co: 1;
    animation: zd-work 1.2s calc(var(--i) * 1.2s * 4 / 36) infinite;
  }
  /* arkada: beş nokta da yanık, hareket yok (ajan yanıtladı, arka plan işi sürüyor). */
  [data-state='arkada'] b {
    --c: var(--st-working);
    --co: 1;
  }
  /* Hapta çalışıyor: nabza küçük bir sıçrama eklenir (5 px noktada salt büyüme zor seçiliyordu). */
  .live[data-state='calisiyor'] b {
    animation-name: zd-work-live;
  }
  /* Hapta döngü dinlenmede de sürer (Island .resting her şeyi duraklatır); yalnız transform/opacity, 5 öğe. */
  :global(.resting) .live:not(.paused)[data-state='calisiyor'] b,
  :global(.resting) .live:not(.paused)[data-state='dusunuyor'] b {
    animation-play-state: running !important;
  }
  /* Açık adada (hap değil) dinlenmede döngü durur: eskiden yarım karede donuyordu (bir nokta iri, ötekiler küçük
     kalırdı). Şimdi noktalar duruşa döner; fare kıpırdayınca döngü baştan başlar. Tek seferlik cümleler (.once)
     dinlenmede de biter. */
  :global(.resting) .zd:not(.live) b:not(.once) {
    animation: none !important;
  }
  /* onay: son nokta durum renginde ve yukarıda, bir kez zıplar; ötekiler ona doğru kayar ("bakın"). */
  [data-state='onay'] i {
    --x: 2;
  }
  [data-state='onay'] i:last-child {
    --x: 0;
    --y: -5;
  }
  [data-state='onay'] i:last-child b {
    --c: var(--st-approval);
    --co: 1;
    animation: zd-hop 520ms var(--spring) 1;
  }
  /* bildirim: tek dalga soldan sağa, sonra ilk nokta renkli kalır. */
  [data-state='bildirim'] b {
    animation: zd-wave 560ms var(--ease) calc(var(--i) * 60ms) 1 backwards;
  }
  [data-state='bildirim'] i:first-child b {
    --c: var(--teal);
    --co: 1;
  }
  /* bitti: gülümseme yayı, hepsi yeşil; ortadan dışa bir kez parlar. */
  [data-state='bitti'] i:first-child,
  [data-state='bitti'] i:last-child {
    --y: -3.5;
  }
  [data-state='bitti'] i:nth-child(2),
  [data-state='bitti'] i:nth-last-child(2) {
    --y: -0.5;
  }
  [data-state='bitti'] i:nth-child(3):nth-last-child(3) {
    --y: 1;
  }
  [data-state='bitti'] b {
    --c: var(--st-done);
    --co: 1;
    animation: zd-pop 520ms var(--spring) calc(var(--k) * 70ms) 1 backwards;
  }
  /* hata: ortadaki nokta kırmızı ve aşağıda; sıra bir kez "hayır" diye sallanır. */
  [data-state='hata'] i:nth-child(3) {
    --y: 3;
  }
  [data-state='hata'] i:nth-child(3) b {
    --c: var(--st-error);
    --co: 1;
  }
  [data-state='hata'] .row {
    animation: zd-shake 380ms var(--ease) 1;
  }
  /* limit: yanan nokta = kalan yüzde, renk seviyeden; sönenler tek tek söner (opaklık kademesi). */
  [data-state='limit'] b {
    --c: var(--lc);
    --co: 1;
  }

  /* dinliyor (ses, S1b): noktalar mikrofon renginde, düzeye göre boy atar (ortadakiler daha çok); bir kez yukarı
     doğru belirir. Döngü yok: hareket yalnız gelen düzeyle, transform. */
  [data-state='dinliyor'] b {
    --c: var(--red);
    --co: 1;
    transform: scaleY(calc(1 + var(--lv, 0) * (1.8 - var(--k) * 0.55)));
    transition: transform 110ms linear;
    animation: zd-wave 420ms var(--ease) calc(var(--i) * 40ms) 1 backwards;
  }

  /* A dokunuşu: beklerken fare gelince Zody bir kez göz kırpar (döngü değil, her gelişte tek sefer). Çentikte
     hapın üstünü tıklama düğmesi örttüğü için hapın kendi üzerine gelme durumu da sayılır. */
  @media (prefers-reduced-motion: no-preference) {
    .blink[data-state='bekliyor']:hover .face :global(.eyes),
    :global(.pill:hover) .blink[data-state='bekliyor'] .face :global(.eyes) {
      animation: zd-blink 220ms ease-out 1;
    }
    /* Z3: ada açılınca, kademe bitince tek kırpma. */
    .greet.blink[data-state='bekliyor'] .face :global(.eyes) {
      animation: zd-blink 220ms ease-out 380ms 1;
    }
  }

  /* G12 Az: döngüler bir kez oynar. Kapalı'yı adanın .reduce-motion kuralı yapar (animasyon yok). */
  :global(.less-motion) b {
    animation-iteration-count: 1 !important;
  }
  .paused b,
  .paused .row {
    animation-play-state: paused !important;
  }

  /* Döngüler saniyede 30 adım (steps): ekranın her karesinde çizmek 144 Hz'te bir çekirdeğin ~%24'ünü yiyordu.
     Adımlar 1/30 sn, gecikmeler bunun katı: bütün noktalar aynı karede kıpırdar, aradaki kareler çizilmez. */
  @keyframes zd-think {
    0% {
      opacity: 0.45;
      animation-timing-function: steps(8);
    }
    16.667% {
      opacity: 1;
      animation-timing-function: steps(40);
    }
    100% {
      opacity: 0.45;
    }
  }
  @keyframes zd-work {
    0% {
      transform: scale(1);
      animation-timing-function: steps(8);
    }
    22.222% {
      transform: scale(1.38);
      animation-timing-function: steps(14);
    }
    61.111%,
    100% {
      transform: scale(1);
    }
  }
  @keyframes zd-work-live {
    0% {
      transform: none;
      animation-timing-function: steps(8);
    }
    22.222% {
      transform: translateY(calc(var(--u) * -2)) scale(1.35);
      animation-timing-function: steps(14);
    }
    61.111%,
    100% {
      transform: none;
    }
  }
  @keyframes zd-hop {
    0% {
      transform: translateY(0) scale(1);
    }
    40% {
      transform: translateY(calc(var(--u) * -4)) scale(1.25);
    }
    100% {
      transform: none;
    }
  }
  @keyframes zd-wave {
    0% {
      transform: none;
    }
    40% {
      transform: translateY(calc(var(--u) * -4));
    }
    100% {
      transform: none;
    }
  }
  @keyframes zd-pop {
    0% {
      transform: scale(1);
    }
    45% {
      transform: scale(1.45);
    }
    100% {
      transform: scale(1);
    }
  }
  @keyframes zd-shake {
    0%,
    100% {
      transform: translateX(0);
    }
    20% {
      transform: translateX(calc(var(--u) * -2));
    }
    40% {
      transform: translateX(calc(var(--u) * 2));
    }
    60% {
      transform: translateX(calc(var(--u) * -2));
    }
    80% {
      transform: translateX(var(--u));
    }
  }
  @keyframes zd-blink {
    0%,
    100% {
      transform: scaleY(1);
    }
    45% {
      transform: scaleY(0.15);
    }
  }
</style>
