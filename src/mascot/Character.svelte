<script lang="ts">
  // Tatlı Zody'lerden biri: kayıt characters.ts, hareketler moves.ts. Hareketler tek seferlik Web Animations;
  // yalnız `alive` iken oynar. Sahnedeki karakter (`stage`) bir hareket yapar, mola verir, yenisini yapar. Hapta
  // (alive=false) zamanlayıcı ya da dinleyici kurulmaz. Pencere gizliyken, Hareket "Kapalı"yken, "hareketi azalt"ta
  // ve ada dinlenmedeyken durur; "Az"da yalnız olaylara (hâl değişimi, tık) tepki verir.
  import { untrack } from 'svelte';
  import { CHARACTERS, shade, type CharacterId, type CharacterMood } from './characters';
  import { BLINK, lengthOf, moveFor, pauseFor, RISE, type Clip } from './moves';
  import { gaze } from './persona';

  interface Props {
    id: CharacterId;
    mood?: CharacterMood;
    size?: number;
    /** Yalnız ada açıkken canlı: hâl değişince ve tıklayınca hareket eder. */
    alive?: boolean;
    /** Sahnedeki karakter: kendi kendine de oynar, altında gölgesi olur. Aynı anda ekranda tek sahne olmalı. */
    stage?: boolean;
    /** Tıklamaya tepki verir. Tıklanabilir bir kartın içindeyse kapalı kalmalı. */
    interactive?: boolean;
    /** Belirince bir kez aşağıdan yükselir. */
    greet?: boolean;
    /** Gövde rengi (#rrggbb): ikinci AI aracı hesabı birincisinden ayrılsın. Verilmezse karakterin kendi rengi. */
    tint?: string;
  }
  let { id, mood = 'idle', size = 22, alive = false, stage = false, interactive = false, greet = false, tint }: Props = $props();

  /** Bu boydan küçük karakter imleci izlemez. */
  const TRACK_MIN = 30;
  const TRACK_EVERY_MS = 100;
  /** İşaret bu boydan küçükte çizilmez. */
  const MARK_MIN = 22;
  /** Sahneye çıkınca ilk harekete kadar (ms). */
  const FIRST_MS = 450;

  const uid = `c${Math.random().toString(36).slice(2, 8)}`;
  const c = $derived(CHARACTERS[id]);
  const cy = $derived(c.screen.y + c.screen.h / 2);
  const lit = $derived(alive || stage);
  const eyeScale = $derived(mood === 'attention' || mood === 'question' ? 'scale(1.14)' : mood === 'working' ? 'scale(1 .8)' : '');
  const MARKS: Partial<Record<CharacterMood, string>> = { working: '#fff', attention: '#ffc857', question: '#7cc4ff', done: '#62e39b', error: '#ff6b81' };
  const mark = $derived(size >= MARK_MIN ? MARKS[mood] : undefined);

  let el: HTMLDivElement;
  let gx = $state(0);
  let gy = $state(0);

  let playing: Animation[] = [];
  let timer: ReturnType<typeof setTimeout> | undefined;
  let turn = 0;
  let shown: { id: CharacterId; mood: CharacterMood } | undefined;

  function moving(): boolean {
    if (!lit || !el || document.hidden || el.closest('.reduce-motion, .resting')) return false;
    return !matchMedia('(prefers-reduced-motion: reduce)').matches;
  }

  function play(clips: Clip[]) {
    for (const a of playing) a.cancel();
    playing = clips.flatMap(({ part, ms, delay, frames }) => {
      const target = el.querySelector(`[data-p="${part}"]`);
      return target ? [target.animate(frames, { duration: ms, delay })] : [];
    });
  }

  function arm(ms: number) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      // Durduysa zamanlayıcı kurulmaz; fare kıpırdayınca ya da pencere görününce `wake` yeniden başlatır.
      if (moving() && !el.closest('.less-motion')) act();
    }, ms);
  }

  function act() {
    if (!moving()) return;
    const clips = moveFor(id, mood, turn++);
    play(clips);
    if (stage) arm(lengthOf(clips) + pauseFor(id, mood));
  }

  const wake = () => {
    if (stage && timer === undefined && !document.hidden) arm(FIRST_MS);
  };

  $effect(() => {
    const next = { id, mood };
    if (!lit) {
      shown = next;
      return;
    }
    void stage;
    untrack(() => {
      const prev = shown;
      shown = next;
      if (prev?.id !== id || prev.mood !== mood) turn = 0;
      if (!prev && greet && moving()) {
        play(RISE);
        if (stage) arm(lengthOf(RISE) + FIRST_MS);
      } else if (prev && prev.id === id && prev.mood !== mood) act();
      if (stage && timer === undefined) arm(FIRST_MS);
    });
    return () => {
      clearTimeout(timer);
      timer = undefined;
      for (const a of playing) a.cancel();
      playing = [];
    };
  });

  // Gözler imleci izler; sahnede duran döngü de fareyle uyanır.
  $effect(() => {
    if (!lit || (size < TRACK_MIN && !stage)) return;
    let last = 0;
    const move = (e: PointerEvent) => {
      const now = performance.now();
      if (now - last < TRACK_EVERY_MS) return;
      last = now;
      wake();
      if (untrack(() => mood) === 'sleep' || !moving()) return;
      const r = el.getBoundingClientRect();
      const g = gaze(e.clientX - (r.left + r.width / 2), e.clientY - (r.top + r.height / 2));
      gx = g.x;
      gy = g.y;
    };
    const leave = () => (gx = gy = 0);
    window.addEventListener('pointermove', move, { passive: true });
    document.documentElement.addEventListener('pointerleave', leave);
    document.addEventListener('visibilitychange', wake);
    return () => {
      window.removeEventListener('pointermove', move);
      document.documentElement.removeEventListener('pointerleave', leave);
      document.removeEventListener('visibilitychange', wake);
      gx = gy = 0;
    };
  });

  $effect(() => {
    if (!lit) return;
    const enter = () => {
      if (moving() && !playing.some(a => a.playState === 'running')) play(BLINK);
    };
    const tap = () => act();
    el.addEventListener('pointerenter', enter);
    if (interactive) el.addEventListener('click', tap);
    return () => {
      el.removeEventListener('pointerenter', enter);
      el.removeEventListener('click', tap);
    };
  });
</script>

{#snippet ears(light: string, dark: string)}
  <g data-p="earL" class="a" style:transform-origin="27px 32px"><circle cx="22" cy="24" r="13" fill={light} /><circle cx="22" cy="23" r="6" fill={dark} /></g>
  <g data-p="earR" class="a" style:transform-origin="73px 32px"><circle cx="78" cy="24" r="13" fill={light} /><circle cx="78" cy="23" r="6" fill={dark} /></g>
  <rect x="6" y="19" width="88" height="69" rx="33" fill="url(#{uid})" />
{/snippet}

{#snippet eye(x: number, right: boolean)}
  {#if mood === 'done' || (mood === 'music' && id !== 'music')}
    <path d="M{x - 8} 4Q{x} -10 {x + 8} 4" fill="none" stroke={c.eye} stroke-width="5.5" stroke-linecap="round" />
  {:else if mood === 'error'}
    <path d="M{x - 6} -6l12 12m0-12l-12 12" stroke={c.eye} stroke-width="5" stroke-linecap="round" />
  {:else if mood === 'sleep'}
    <path d="M{x - 7} 1Q{x} 7 {x + 7} 1" fill="none" stroke={c.eye} stroke-width="4" stroke-linecap="round" opacity=".65" />
  {:else if id === 'zody'}
    <rect x={x - 6.5} y="-11.5" width="13" height="23" rx="6.5" fill={c.eye} />
    <rect x={x - 3.1} y="-8.3" width="2.9" height="5.5" rx="1.3" fill="#fff" opacity=".75" />
  {:else if id === 'claude' || id === 'codex'}
    <path d="M{x - 8.5} 6h17a8.5 13 0 0 0-17 0z" fill={c.eye} stroke={c.eye} stroke-width="2.5" stroke-linejoin="round" />
  {:else if id === 'other'}
    <circle cx={x} r="8.5" fill={c.eye} /><circle cx={x} cy="-1" r="3.6" fill="#16300d" />
  {:else if id === 'github'}
    {#if right}
      <circle cx={x} r="11" fill="none" stroke={c.eye} stroke-width="4" /><circle cx={x} r="4.6" fill={c.eye} />
    {:else}
      <circle cx={x} cy="1" r="5.5" fill={c.eye} />
    {/if}
  {:else if id === 'mail'}
    <circle cx={x} r="7.5" fill={c.eye} /><circle cx={x + (right ? -2 : 2)} cy="1" r="3" fill="#4a0d0a" />
    <path d="M{x - 7} {right ? -15 : -10}L{x + 7} {right ? -10 : -15}" stroke={c.eye} stroke-width="3.5" stroke-linecap="round" />
  {:else if id === 'music'}
    <path d="M{x - 7} -3Q{x} 8 {x + 7} -3" fill="none" stroke={c.eye} stroke-width="5.5" stroke-linecap="round" />
  {:else}
    <rect x={x - 10} y="-9" width="20" height="17" rx="4" fill="none" stroke={c.eye} stroke-width="3.2" /><rect x={x - 3} y="-4" width="6" height="8" rx="2" fill={c.eye} />
    {#if right}<path d="M47 0h6" stroke={c.eye} stroke-width="3" />{/if}
  {/if}
{/snippet}

{#snippet star(part: string, x: number, y: number)}
  <path data-p={part} class="a fx" style:transform-origin="{x}px {y}px" d="M{x} {y - 7}q1 6 7 7q-6 1-7 7q-1-6-7-7q6-1 7-7z" fill="#ffe08a" />
{/snippet}

{#snippet note(part: string, x: number)}
  <g data-p={part} class="a fx" style:transform-origin="{x}px 20px">
    <ellipse cx={x} cy="22" rx="5" ry="3.8" fill={c.eye} /><path d="M{x + 4} 22V6q7 1 6 8" fill="none" stroke={c.eye} stroke-width="2.6" stroke-linecap="round" />
  </g>
{/snippet}

<!-- Zody.svelte gibi div: kartların "span" kuralları (esneyen yazı) karaktere bulaşmasın. -->
<div bind:this={el} class="ch" class:tap={interactive} style:--s="{size}px" role="img" aria-label={c.name}>
  <svg viewBox="0 0 100 100" aria-hidden="true">
    <defs><linearGradient id={uid} x2="0" y2="1"><stop offset="0" stop-color={shade(tint ?? c.color, 0.16)} /><stop offset="1" stop-color={shade(tint ?? c.color, -0.2)} /></linearGradient></defs>
    <!-- Çizim eskizdeki 100 × 93'lük alanda; ayak çizgisi bugünkü Zody ile aynı hizaya gelsin diye 3 birim yukarıda. -->
    <g transform="translate(0 -3)">
      {#if stage}<ellipse data-p="shadow" class="a" style:transform-origin="50px 93px" cx="50" cy="93" rx="41" ry="4.2" fill="#000" opacity=".28" />{/if}
      <g data-p="body" class="a" style:transform-origin="50px 88px">
        <g opacity={mood === 'sleep' ? 0.75 : 1}>
          {#if id === 'zody'}
            <rect x="7" y="17" width="86" height="70" rx="17" fill="url(#{uid})" />
          {:else if id === 'claude'}
            {@render ears(tint ?? '#f29a72', tint ? shade(tint, -0.3) : '#b85a34')}
          {:else if id === 'codex'}
            {@render ears(tint ?? '#6aa8ff', tint ? shade(tint, -0.3) : '#1d55b8')}
          {:else if id === 'other'}
            <g data-p="leaf" class="a" style:transform-origin="50px 21px"><path d="M50 22V13M50 14C41 14 35 10 34 3 43 3 50 6 50 14ZM50 14C59 14 65 10 66 3 57 3 50 6 50 14Z" fill={c.color} stroke={c.color} stroke-width="3" stroke-linejoin="round" /></g>
            <path d="M24 21H76Q86 21 88 31L93 76Q94 88 82 88H18Q6 88 7 76L12 31Q14 21 24 21Z" fill="url(#{uid})" />
          {:else if id === 'github'}
            <path d="M50 24V16M50 17Q50 11 40 10L31 8M50 17Q50 11 60 10L69 8" fill="none" stroke={c.color} stroke-width="4.5" stroke-linecap="round" />
            <circle data-p="nodeL" class="a" style:transform-origin="30px 8px" cx="30" cy="8" r="6" fill={c.color} />
            <circle data-p="nodeR" class="a" style:transform-origin="70px 8px" cx="70" cy="8" r="6" fill="#7ee2a0" />
            {#if lit}<circle data-p="commit" class="a fx" r="3.6" fill="#fff" />{/if}
            <path d="M27 20H73L93 38V70L74 88H26L7 70V38Z" fill="url(#{uid})" stroke="#aab2c3" stroke-width="3" stroke-linejoin="round" />
          {:else if id === 'mail'}
            <path d="M8 30 45 9Q50 6 55 9L92 30Z" fill="#c9302a" stroke="#c9302a" stroke-width="7" stroke-linejoin="round" />
            {#if lit}
              <g data-p="letter" class="a" style:transform-origin="50px 60px"><rect x="20" y="34" width="60" height="44" rx="4" fill="#fff6f2" /><path d="M28 43h26M28 50h40" stroke="#e0a49c" stroke-width="3.5" stroke-linecap="round" /><circle cx="70" cy="42" r="4" fill={c.color} /></g>
            {/if}
            <rect x="4" y="27" width="92" height="61" rx="10" fill="url(#{uid})" />
          {:else if id === 'music'}
            <path d="M9 52V46A41 40 0 0 1 91 46V52" fill="none" stroke="#e9e3ea" stroke-width="6" />
            <rect x="11" y="18" width="78" height="70" rx="27" fill="url(#{uid})" />
          {:else}
            <rect x="9" y="17" width="82" height="71" rx="13" fill="url(#{uid})" />
            <path d="M9 32V30Q9 17 22 17H78Q91 17 91 30V32Z" fill="#7ff0e0" />
            <path d="M31 10V23M69 10V23" stroke="#eafffb" stroke-width="6.5" stroke-linecap="round" />
          {/if}

          <rect x={c.screen.x} y={c.screen.y} width={c.screen.w} height={c.screen.h} rx={c.screen.r} fill="#0a0a10" />
          <g class="gaze" style:transform="translate({(gx * 4).toFixed(1)}px, {(gy * 3).toFixed(1)}px)">
            <g data-p="look" class="a" style:transform-origin="50px {cy}px">
              <g class:scan={stage && mood === 'working'}>
                <g transform="translate(50 {cy}) {eyeScale} translate(-50 0)">
                  <g data-p="eyeL" class="a" style:transform-origin="{c.eyeX}px 0px">{@render eye(c.eyeX, false)}</g>
                  <g data-p="eyeR" class="a" style:transform-origin="{100 - c.eyeX}px 0px">{@render eye(100 - c.eyeX, true)}</g>
                </g>
              </g>
            </g>
          </g>

          {#if id === 'mail'}
            <path d="M10 84 45 68Q50 65.5 55 68L90 84Z" fill="#ff9184" stroke="#ff9184" stroke-width="5" stroke-linejoin="round" />
          {:else if id === 'music'}
            <rect data-p="cupL" class="a" style:transform-origin="9px 56px" x="1" y="42" width="15" height="29" rx="7" fill="#f6f1f7" />
            <rect data-p="cupR" class="a" style:transform-origin="91px 56px" x="84" y="42" width="15" height="29" rx="7" fill="#f6f1f7" />
          {:else if id === 'agenda' && lit}
            <g data-p="page" class="a fx" style:transform-origin="50px 35px"><rect x="15" y="35" width="70" height="46" rx="6" fill="#f4fffd" /><text x="50" y="70" text-anchor="middle" font-size="31" font-weight="700" font-family="Segoe UI, system-ui, sans-serif" fill="#0c7f73">{new Date().getDate()}</text></g>
          {/if}
        </g>
      </g>

      {#if lit}
        {@render star('star1', 12, 20)}
        {@render star('star2', 50, 4)}
        {@render star('star3', 90, 32)}
        <g fill="#c9cede" font-weight="700" font-family="Segoe UI, system-ui, sans-serif">
          <text data-p="z1" class="a fx" x="78" y="16" font-size="15">z</text>
          <text data-p="z2" class="a fx" x="88" y="8" font-size="11">z</text>
        </g>
        {#if id === 'claude'}
          <circle data-p="think1" class="a fx" style:transform-origin="70px 16px" cx="70" cy="16" r="3" fill={c.eye} />
          <circle data-p="think2" class="a fx" style:transform-origin="80px 8px" cx="80" cy="8" r="4.5" fill={c.eye} />
          <circle data-p="think3" class="a fx" style:transform-origin="92px -2px" cx="92" cy="-2" r="6" fill={c.eye} />
        {:else if id === 'codex'}
          <g stroke="#9cc6ff" stroke-width="3.5" stroke-linecap="round">
            <path data-p="wind1" class="a fx" d="M-14 30h10" /><path data-p="wind2" class="a fx" d="M-14 42h16" /><path data-p="wind3" class="a fx" d="M-14 54h10" />
          </g>
        {:else if id === 'music'}
          {@render note('note1', 6)}
          {@render note('note2', 88)}
        {/if}
      {/if}

      {#if mark}
        <g data-p="badge" class="a" style:transform-origin="89px 15px">
          <g transform="translate(89 {size < 60 ? 17 : 15}) scale({size < 60 ? 1.5 : 1})">
            <circle r="10.5" fill="#000" /><circle r="8.5" fill={mark} />
            {#if mood === 'working'}
              <g fill="#1a1a20"><circle cx="-4.5" r="1.9" /><circle r="1.9" /><circle cx="4.5" r="1.9" /></g>
            {:else if mood === 'attention'}
              <g fill="#1a1a20"><rect x="-1.6" y="-5.5" width="3.2" height="6.5" rx="1.5" /><circle cy="4.2" r="1.9" /></g>
            {:else if mood === 'question'}
              <path d="M-3 -2.5a3 3 0 1 1 4.2 2.7Q0 1 0 2" fill="none" stroke="#111" stroke-width="2.2" stroke-linecap="round" /><circle cy="5.3" r="1.5" fill="#1a1a20" />
            {:else if mood === 'done'}
              <path d="M-4 0l3 3 5-6" fill="none" stroke="#0c2a18" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" />
            {:else}
              <path d="M-3 -3l6 6m0-6l-6 6" stroke="#2c0710" stroke-width="2.6" stroke-linecap="round" />
            {/if}
          </g>
        </g>
      {/if}
    </g>
  </svg>
</div>

<style>
  .ch {
    display: block;
    flex: none;
    width: var(--s);
    height: var(--s);
  }
  .tap {
    cursor: pointer;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .a {
    transform-box: view-box;
  }
  .fx {
    opacity: 0;
  }
  .gaze {
    transition: transform 240ms steps(3);
  }
  @media (prefers-reduced-motion: no-preference) {
    /* Çalışırken gözler adım adım tarar (bugünkü Zody'deki gibi); yalnız sahnede. */
    .scan {
      animation: scan 2.4s steps(1, end) infinite;
    }
  }
  @keyframes scan {
    0% {
      transform: translateX(0);
    }
    33% {
      transform: translateX(-3px);
    }
    66% {
      transform: translateX(3px);
    }
  }
</style>
