<script lang="ts">
  // Çember menünün penceresi (src-tauri/src/cember): halkayı (src/ring) Rust tarafına bağlar. Pencere gizliyken de yüklü
  // durur. Yol, adres ve istem metni buraya gelmez, seçilen öğenin yalnız kimliği gider.
  import { flushSync, onMount } from 'svelte';
  import { call, callOrThrow, on } from '../lib/ipc';
  import { motionLevel, osReducedMotion, type MotionLevel } from '../lib/motion';
  import type { Settings } from '../lib/types';
  import Ring from '../ring/Ring.svelte';
  import { RingState } from '../ring/state.svelte';
  import { applyChange, fillLive, type Change, type Item, type Live } from './live';
  import { ringLook, type RingLook } from './look';

  interface Content {
    items: Item[];
    /** Liste dosyası okunamadı, ilk liste gösteriliyor. */
    broken: boolean;
  }
  /** Bir açılış: menünün merkezi ve imleç, pencerenin sol üst köşesine göre (CSS pikseli). */
  interface Opening {
    turn: number;
    cx: number;
    cy: number;
    /** Küçük ekranda küçültme (en çok 1). */
    scale: number;
    x: number;
    y: number;
  }

  let look = $state.raw<RingLook>({ theme: 'kara', vars: {} });
  let motion = $state<MotionLevel>('full');
  let broken = $state(false);
  let spot = $state.raw<Opening>({ turn: 0, cx: 0, cy: 0, scale: 1, x: 0, y: 0 });

  const ring = new RingState({
    pick: (id) => callOrThrow('cember_pick', { id }).then(() => null, (error: unknown) => String(error)),
    close: (restore) => void call('cember_close', { restore }),
  });

  /** Listenin kendisi ve bu açılışın oturum, proje ve istemleri; ekrandaki, ikisinin birleşimidir. */
  let list: Item[] = [];
  let live: Live | null = null;
  const draw = () => ring.update(fillLive(list, live));

  /** Kapanış solması; adlar ondan sonra bırakılır. */
  const FADE_MS = 200;
  let drop: ReturnType<typeof setTimeout> | undefined;

  function setLive(next: Live | null) {
    clearTimeout(drop);
    if (live === next) return;
    live = next;
    draw();
  }

  const rel = (x: number, y: number) => [(x - spot.cx) / spot.scale, (y - spot.cy) / spot.scale] as const;

  function prefs(s: Settings | undefined) {
    if (!s) return;
    look = ringLook(s.appearance);
    motion = motionLevel(s.island, osReducedMotion());
  }

  const withImage = (items: Item[], id: string, image: string): Item[] =>
    items.map((it) => (it.id === id ? { ...it, image } : it.items ? { ...it, items: withImage(it.items, id, image) } : it));

  /** Simgeler sırayla gelir; gelene kadar öğenin çizimi durur. */
  async function fill(content: Content | null | undefined) {
    if (!content) return;
    broken = content.broken;
    list = content.items;
    draw();
    for (const it of content.items.flatMap((i) => [i, ...(i.items ?? [])])) {
      const image = it.app && (await call<string | null>('cember_icon', { id: it.id }));
      if (!image) continue;
      list = withImage(list, it.id, image);
      draw();
    }
  }

  function open(next: Opening) {
    if (next.turn <= spot.turn) return;
    flushSync(() => {
      spot = next;
      setLive(null);
      ring.show(...rel(next.x, next.y));
    });
    // İlk kare çizildikten sonra haber ver: rAF boyamadan önce, ardından gelen mesaj boyamadan sonra çalışır.
    requestAnimationFrame(() => {
      const after = new MessageChannel();
      after.port1.onmessage = () => {
        after.port1.close();
        void call('cember_frame', { turn: next.turn });
        // İçerik ilk kareyi bekletmez.
        void call<Live | null>('cember_live', { turn: next.turn }).then((got) => got && got.turn === spot.turn && ring.open && setLive(got));
      };
      after.port2.postMessage(0);
    });
  }

  onMount(() => {
    const stops = [
      on<Settings>('settings://changed', prefs),
      on<Opening>('cember://open', open),
      on('cember://close', () => {
        ring.hide();
        clearTimeout(drop);
        drop = setTimeout(() => setLive(null), FADE_MS);
      }),
      on('cember://content', () => void call<Content | null>('cember_content').then(fill)),
      on<Change>('cember://status', (change) => setLive(applyChange(live, change))),
      on('cember://release', () => ring.release()),
      // İmleç pencerenin dışındayken yeri Rust'tan gelir.
      on<[number, number]>('cember://move', (at) => ring.move(...rel(...at))),
    ];
    void (async () => {
      const [settings, content] = await Promise.all([call<Settings>('get_settings'), call<Content | null>('cember_content')]);
      prefs(settings);
      void fill(content);
      // Sayfa yüklenmeden açıldıysa olayı kaçırmış olabilir.
      const missed = await call<Opening | null>('cember_opening');
      if (missed) open(missed);
    })();
    return () => {
      clearTimeout(drop);
      stops.forEach((stop) => stop());
    };
  });

  function onkeydown(e: KeyboardEvent) {
    // Alt tek başına bırakılınca Windows pencere menüsüne geçmesin.
    if (e.key === 'Alt' || ring.key(e.key)) e.preventDefault();
  }
</script>

<svelte:window {onkeydown} onkeyup={(e) => e.key === 'Alt' && e.preventDefault()} />
<svelte:document oncontextmenu={(e) => e.preventDefault()} />

<div
  class="stage"
  class:less-motion={motion === 'less'}
  class:reduce-motion={motion === 'off'}
  role="presentation"
  onpointermove={(e) => ring.move(...rel(e.clientX, e.clientY))}
  onpointerdown={(e) => e.button === 0 && ring.click(...rel(e.clientX, e.clientY))}
>
  <div class="center" style:transform="translate({spot.cx}px, {spot.cy}px) scale({spot.scale})">
    <Ring {ring} theme={look.theme} vars={look.vars} title="Çember" idle={broken ? 'Liste dosyası okunamadı' : ring.items.length ? 'Bir yöne git' : 'Gösterilecek öğe yok'} />
  </div>
</div>
