<script lang="ts">
  // Ses paneli (D4): şimdi çalan, ses düzeyi ve sessiz, çıkış aygıtı, uygulama sesleri, hızlı ayarlar (Wi-Fi,
  // Bluetooth, karanlık kip), pil. Dock widget'larıyla aynı siyah kartlar (--dock-card); vurgu rengi yalnız ana
  // sürgüde, oynat düğmesinde ve açık olan ayarda. Hepsi var olan Rust komutları (Kontroller, Müzik, Güç); yeni sistem kodu yok.
  // Ses değişikliği dock'taki simgeye `dock://volume` olayıyla bildirilir. Başka yoldan değişen ses (klavye, başka
  // uygulama) panel açıkken `dock://volume-live` ile gelir (src-tauri/src/dock/volume.rs).
  // Katlanır "Uygulama sesleri" (src-tauri/src/mixer.rs): uygulama başına düzey ve
  // sessiz, en altta sistem sesleri. Liste yalnız panel açıkken okunur; bölüm açık ve pencere odaktayken 3 sn'de bir
  // tazelenir (sürüklerken değil). Kaydırıcı komutları kısıtlanır (throttle), bırakınca son değer gider.
  import { emit } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import { call, callOrThrow, inTauri, on } from '../../lib/ipc';
  import type { MusicUpdate, NowPlaying } from '../../lib/types';
  import { led } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import Pix from './Pix.svelte';
  import { batteryPath } from './pixel-panel';
  import { initial, throttle } from './widgets';
  import type { AppSession, Mixer } from './widgets';

  const px = usePixel();
  const HEAD = /kulak|head|bud|pods/i;
  const MIX_KEY = 'zodyvel.flyout.mixerOpen';
  let mixOpen = $state(readMixOpen());
  let mixer = $state<Mixer | null>(null);
  let mixIcons = $state<Record<number, string | null>>({});
  let dragging = false;
  const senders = new Map<string, ReturnType<typeof throttle<[number]>>>();
  const mixRows = $derived(mixer ? [...mixer.apps, ...(mixer.system ? [mixer.system] : [])] : []);

  function readMixOpen(): boolean {
    try {
      return localStorage.getItem(MIX_KEY) === '1';
    } catch {
      return false;
    }
  }
  function toggleMix() {
    mixOpen = !mixOpen;
    try {
      localStorage.setItem(MIX_KEY, mixOpen ? '1' : '0');
    } catch {
      // Depolama kapalıysa bölüm her açılışta katlı başlar.
    }
    if (mixOpen) void readMixer();
  }
  async function readMixer() {
    if (dragging) return;
    const m = await call<Mixer>('mixer_list');
    if (!m) {
      mixer ??= { system: null, apps: [] };
      return;
    }
    if (dragging) return;
    mixer = m;
    for (const a of m.apps) {
      if (a.pid in mixIcons) continue;
      mixIcons[a.pid] = null;
      void call<string | null>('mixer_icon', { pid: a.pid }).then(url => (mixIcons[a.pid] = url ?? null));
    }
  }
  const key = (a: AppSession) => (a.system ? 'system' : String(a.pid));
  function sender(a: AppSession) {
    const k = key(a);
    let s = senders.get(k);
    if (!s) {
      const pid = a.system ? null : a.pid;
      s = throttle((level: number) => void call('mixer_level', { pid, level }), 70);
      senders.set(k, s);
    }
    return s;
  }
  function mixLevel(a: AppSession, level: number) {
    a.level = level;
    if (a.muted && level > 0) {
      a.muted = false;
      void call('mixer_mute', { pid: a.system ? null : a.pid, muted: false });
    }
    sender(a)(level);
  }
  function mixDone(a: AppSession) {
    sender(a).flush();
    dragging = false;
  }
  async function mixMute(a: AppSession) {
    a.muted = !a.muted;
    try {
      await callOrThrow('mixer_mute', { pid: a.system ? null : a.pid, muted: a.muted });
    } catch {
      // Uygulama kapanmışsa liste güncellensin.
      void readMixer();
    }
  }

  type Volume = { level: number; muted: boolean; device: string | null };
  type Output = { id: string; name: string; kind: string | null; default: boolean };
  type Controls = {
    wifi: boolean | null;
    wifiName: string | null;
    bluetooth: boolean | null;
    volume: Volume | null;
    dark: boolean | null;
  };
  type Battery = { percent: number; plugged: boolean; charging: boolean; saver: boolean; minutesLeft: number | null };

  let controls = $state<Controls | null>(null);
  let volume = $state<Volume | null>(null);
  let outputs = $state<Output[]>([]);
  let busy = $state(false);
  let music = $state<NowPlaying | null>(null);
  let art = $state<string | null>(null);
  let battery = $state<Battery | null>(null);
  let toggling = $state('');

  const shown = $derived(volume ? (volume.muted ? 0 : volume.level) : 0);

  function tell() {
    if (inTauri && volume) void emit('dock://volume', { level: volume.level, muted: volume.muted });
  }
  function readVolume() {
    void call<Controls>('controls_read').then(c => {
      if (!c) return;
      controls = c;
      volume = c.volume;
    });
    void call<Output[]>('controls_outputs').then(list => (outputs = list ?? outputs));
  }
  function setLevel(level: number) {
    if (!volume) return;
    volume.level = level;
    if (volume.muted && level > 0) volume.muted = false;
    void call('controls_volume', { level, muted: null });
    tell();
  }
  function toggleMute() {
    if (!volume) return;
    volume.muted = !volume.muted;
    void call('controls_volume', { level: null, muted: volume.muted });
    tell();
  }
  function wheel(event: WheelEvent) {
    if (!volume) return;
    event.preventDefault();
    setLevel(Math.max(0, Math.min(100, volume.level + (event.deltaY < 0 ? 2 : -2))));
  }
  async function pick(o: Output) {
    if (o.default || busy) return;
    busy = true;
    const r = await call<{ controls: { volume: Volume | null }; outputs: Output[] }>('controls_output', { id: o.id });
    if (r) {
      outputs = r.outputs;
      volume = r.controls.volume;
      tell();
    }
    busy = false;
  }

  async function radio(kind: 'wifi' | 'bluetooth') {
    const on = controls?.[kind];
    if (on == null || toggling) return;
    toggling = kind;
    const next = await call<Controls>('controls_radio', { kind, on: !on });
    if (next) controls = next;
    toggling = '';
  }
  async function dark() {
    if (controls?.dark == null || toggling) return;
    toggling = 'dark';
    const next = await call<Controls>('controls_dark', { on: !controls.dark });
    if (next) controls = next;
    toggling = '';
  }

  async function readMusic() {
    const m = await call<MusicUpdate>('music_snapshot');
    music = m?.now ?? null;
    // Kapak yalnız bu bilgisayardan gelir (`zart` protokolü).
    if ((m?.art ?? null) !== art) art = m?.art ?? null;
  }
  function media(action: 'prev' | 'toggle' | 'next') {
    if (!music) return;
    if (action === 'toggle') music.playing = !music.playing;
    void call('music_control', { action });
    // Uygulama durumu biraz gecikmeyle bildirir.
    window.setTimeout(() => void readMusic(), 450);
  }

  function batteryText(b: Battery): string {
    if (b.charging) return `%${b.percent} · şarj oluyor`;
    if (b.plugged) return `%${b.percent} · prizde`;
    if (b.minutesLeft) {
      const h = Math.floor(b.minutesLeft / 60);
      return `%${b.percent} · ${h ? `${h} sa ` : ''}${b.minutesLeft % 60} dk kaldı`;
    }
    return `%${b.percent}`;
  }

  /** Tarayıcı önizlemesi (pnpm dev). */
  function demo(d: typeof import('../demo').demoVolume) {
    ({ controls, outputs, battery, music, mixer } = structuredClone(d));
    volume = d.controls.volume;
    mixIcons = d.icons;
  }

  onMount(() => {
    if (import.meta.env.DEV && !inTauri) void import('../demo').then(m => demo(m.demoVolume));
    readVolume();
    void call<Battery | null>('power_status').then(b => (battery = b ?? battery));
    if (!inTauri) return;
    void readMusic();
    void readMixer();
    // Panel açıkken çalan parça değişirse görünsün (olaylar yalnız adaya gider).
    const timer = window.setInterval(() => void readMusic(), 2000);
    // Mikser: yalnız bölüm açık ve panel görünür/odaktayken (gizli panel okuma yapmaz).
    const mixTimer = window.setInterval(() => {
      if (mixOpen && document.hasFocus()) void readMixer();
    }, 3000);
    const stops = [
      on<{ level: number; muted: boolean; dock: boolean }>('dock://volume-live', v => {
        if (!volume) return;
        volume.level = v.level;
        volume.muted = v.muted;
        if (!v.dock) tell();
      }),
      // Çıkış panelden seçildiyse yanıtı zaten geliyor.
      on('dock://volume-device', () => !busy && readVolume()),
    ];
    return () => {
      stops.forEach(stop => stop());
      window.clearInterval(timer);
      window.clearInterval(mixTimer);
      senders.forEach(s => s.flush());
    };
  });
</script>

{#snippet speaker(level: number, muted: boolean, box = 18)}
  <Pix name={muted || level === 0 ? 'mute' : level > 50 ? 'vol' : 'volLow'} {box}><svg viewBox="0 0 24 24" aria-hidden="true">
    <path class="fill" d="M4 9h4l5-4v14l-5-4H4z" />
    {#if muted || level === 0}<path d="M17 9.5l5 5M22 9.5l-5 5" />{:else}<path d="M16.5 9.5a3.5 3.5 0 0 1 0 5" />{#if level > 50}<path d="M19 7a7 7 0 0 1 0 10" />{/if}{/if}
  </svg></Pix>
{/snippet}

{#if music}
  <div class="card music">
    <span class="art" aria-hidden="true">
      {#if art}
        <img src={art} alt="" onerror={() => (art = null)} />
      {:else}
        <Pix name="music" box={18}><svg viewBox="0 0 24 24"><path d="M9 18V6l10-2v12" /><circle cx="6.5" cy="18" r="2.5" /><circle cx="16.5" cy="16" r="2.5" /></svg></Pix>
      {/if}
    </span>
    <span class="meta">
      <b>{music.title || 'Bilinmeyen parça'}</b>
      <small>{music.artist || music.app}</small>
    </span>
    <span class="ctl">
      <button aria-label="Önceki" disabled={!music.canPrev} onclick={() => media('prev')}>
        <Pix name="prev" box={15}><svg class="solid" viewBox="0 0 24 24"><path d="M7 6v12M18 6l-8 6 8 6z" /></svg></Pix>
      </button>
      <button class="play" aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => media('toggle')}>
        {#if music.playing}
          <Pix name="pause" box={15}><svg class="bars" viewBox="0 0 24 24"><path d="M9 6.5v11M15 6.5v11" /></svg></Pix>
        {:else}
          <Pix name="play" box={15}><svg class="solid" viewBox="0 0 24 24"><path d="M8.5 6l9.5 6-9.5 6z" /></svg></Pix>
        {/if}
      </button>
      <button aria-label="Sonraki" disabled={!music.canNext} onclick={() => media('next')}>
        <Pix name="next" box={15}><svg class="solid" viewBox="0 0 24 24"><path d="M17 6v12M6 6l8 6-8 6z" /></svg></Pix>
      </button>
    </span>
  </div>
{/if}

<section class="card" aria-label="Ses">
  {#if volume}
    <div class="head">
      <button class="mute" class:on={volume.muted} aria-label={volume.muted ? 'Sesi aç' : 'Sessize al'} aria-pressed={volume.muted} onclick={toggleMute}>
        {@render speaker(volume.level, volume.muted)}
      </button>
      <span class="meta">
        <b>{volume.muted ? 'Sessiz' : 'Ses'}</b>
        <small>{volume.device ?? ''}</small>
      </span>
      <span class="num" {...led(!!px?.on, String(shown))}>{shown}</span>
    </div>
    <!-- Dolgu ayrı katman: yalnız transform ile kayar. Tutamaç çizgisi dolgunun ucunda kalır. -->
    <div class="slide" class:off={volume.muted} style:--f={shown / 100}>
      <i aria-hidden="true"></i>
      <input
        type="range"
        min="0"
        max="100"
        step="1"
        aria-label="Ses düzeyi"
        value={shown}
        oninput={e => setLevel(Number(e.currentTarget.value))}
        onwheel={wheel}
      />
    </div>
  {:else}
    <small class="dim">Ses aygıtı okunamadı.</small>
  {/if}
  <!-- Tek çıkış varsa adı zaten üstte yazıyor. -->
  {#if outputs.length > 1}
    <div class="outs" role="group" aria-label="Çıkış">
      {#each outputs as o (o.id)}
        <button class="out" class:on={o.default} aria-pressed={o.default} disabled={busy} onclick={() => pick(o)}>
          <Pix name={HEAD.test(`${o.name} ${o.kind ?? ''}`) ? 'head' : 'box'} box={18}><svg viewBox="0 0 24 24" aria-hidden="true">
            {#if HEAD.test(`${o.name} ${o.kind ?? ''}`)}
              <path d="M4 15v-3a8 8 0 0 1 16 0v3M4 15h3v5H5a1 1 0 0 1-1-1zM20 15h-3v5h2a1 1 0 0 0 1-1z" />
            {:else}
              <rect x="6" y="3" width="12" height="18" rx="2.5" /><circle cx="12" cy="14" r="3" /><circle cx="12" cy="7.5" r="0.9" />
            {/if}
          </svg></Pix>
          <span class="name">{o.name}{#if o.kind}<small>{o.kind}</small>{/if}</span>
          {#if o.default}<Pix name="ok" box={16}><svg class="tick" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></Pix>{/if}
        </button>
      {/each}
    </div>
  {/if}
</section>

<section class="card acc">
  <button class="acc-h" aria-expanded={mixOpen} onclick={toggleMix}>
    <span>Uygulama sesleri</span>
    <span class="r">
      {#if mixer}{mixer.apps.length}{/if}
      <Pix name={mixOpen ? 'up' : 'down'} box={14}><svg class="chev" class:open={mixOpen} viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg></Pix>
    </span>
  </button>
  {#if mixOpen}
    <div class="mix" in:fade={{ duration: 140 }}>
      {#each mixRows as a (key(a))}
        <div class="mrow" class:muted={a.muted}>
          {#if a.system}
            <span class="ic sys" aria-hidden="true">
              <Pix name="bell" box={15}><svg viewBox="0 0 24 24"><path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5a2 2 0 0 0 4 0" /></svg></Pix>
            </span>
          {:else if mixIcons[a.pid]}
            <img class="ic" src={mixIcons[a.pid]} alt="" />
          {:else}
            <span class="ic letter" aria-hidden="true">{initial(a.name)}</span>
          {/if}
          <span class="nm" title={a.name}>{a.name}</span>
          <input
            type="range"
            class="sm"
            class:off={a.muted}
            min="0"
            max="100"
            step="1"
            aria-label={`${a.name} ses düzeyi`}
            value={a.level}
            style:--f={a.level / 100}
            onpointerdown={() => (dragging = true)}
            oninput={e => mixLevel(a, Number(e.currentTarget.value))}
            onchange={() => mixDone(a)}
            onpointerup={() => mixDone(a)}
          />
          <span class="vl">{a.muted ? 0 : a.level}</span>
          <button class="mb" class:on={a.muted} aria-label={a.muted ? `${a.name} sesini aç` : `${a.name} sessize al`} onclick={() => mixMute(a)}>
            {@render speaker(a.level, a.muted, 15)}
          </button>
        </div>
      {:else}
        <small class="dim empty">{mixer ? 'Şu an ses çıkaran uygulama yok.' : 'Okunuyor…'}</small>
      {/each}
    </div>
  {/if}
</section>

{#if controls}
  <div class="quick">
    <button class="card tile" class:on={controls.wifi} aria-pressed={controls.wifi ?? false} disabled={controls.wifi == null || toggling === 'wifi'} onclick={() => radio('wifi')}>
      <i><Pix name="wifi" box={18}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.7 16a5 5 0 0 1 6.6 0" /><circle cx="12" cy="19.2" r="0.9" /></svg></Pix></i>
      <b>Wi-Fi</b><small>{controls.wifi ? controls.wifiName || 'Açık' : controls.wifi == null ? 'Yok' : 'Kapalı'}</small>
    </button>
    <button class="card tile" class:on={controls.bluetooth} aria-pressed={controls.bluetooth ?? false} disabled={controls.bluetooth == null || toggling === 'bluetooth'} onclick={() => radio('bluetooth')}>
      <i><Pix name="bt" box={18}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10-5 4V3l5 4L7 17" /></svg></Pix></i>
      <b>Bluetooth</b><small>{controls.bluetooth ? 'Açık' : controls.bluetooth == null ? 'Yok' : 'Kapalı'}</small>
    </button>
    <button class="card tile" class:on={controls.dark} aria-pressed={controls.dark ?? false} disabled={controls.dark == null || toggling === 'dark'} onclick={dark}>
      <i><Pix name="moon" box={18}><svg viewBox="0 0 24 24" aria-hidden="true"><path class="fill" d="M20.5 14.2A8.7 8.7 0 1 1 9.8 3.5a8.4 8.4 0 0 0 10.7 10.7z" /></svg></Pix></i>
      <b>Karanlık</b><small>{controls.dark ? 'Açık' : 'Kapalı'}</small>
    </button>
  </div>
{/if}

<footer>
  <span>
    {#if battery}
      {#if px?.on}<svg class="pix" viewBox="0 0 11 11" style="width: 22px; height: 22px; margin: -2px" aria-hidden="true"><path d={batteryPath(battery.percent)} /></svg>{:else}<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="2.5" y="7" width="17" height="10" rx="3" /><path d="M22 10.5v3" /><rect class="fill" x="5" y="9.5" width={(12 * battery.percent) / 100} height="5" rx="1" stroke="none" /></svg>{/if}
      {batteryText(battery)}
    {/if}
  </span>
  <button class="link" onclick={() => void call('controls_open', { page: 'sound' })}>Ses ayarları</button>
</footer>

<style>
  svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
  .fill,
  .solid {
    fill: currentColor;
  }
  small {
    font-size: 11.5px;
    color: var(--text-2);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .card {
    margin-bottom: 6px;
    padding: 12px;
    border-radius: 14px;
    background: var(--dock-card);
    box-shadow: inset 0 0 0 1px var(--dock-card-line);
    color: var(--text);
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .meta b,
  .meta small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta b {
    font-size: 13.5px;
    font-weight: 650;
  }
  /* Şimdi çalan */
  .music {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 9px;
  }
  .art {
    flex: none;
    width: 48px;
    height: 48px;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: 9px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .ctl button {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--text-2);
    transition: transform 120ms ease-out;
  }
  .ctl button:hover {
    color: var(--text);
  }
  .ctl .play,
  .ctl .play:hover {
    width: 36px;
    height: 36px;
    background: var(--accent);
    color: var(--on-accent);
  }
  .ctl svg {
    width: 15px;
    height: 15px;
  }
  .ctl .bars {
    stroke-width: 3.4;
  }
  .ctl button:disabled {
    opacity: 0.35;
  }
  /* Ana ses */
  .head {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-bottom: 11px;
  }
  .mute {
    flex: none;
    width: 38px;
    height: 38px;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: var(--surface-3);
    transition: transform 120ms ease-out;
  }
  .mute.on {
    background: var(--text);
    color: var(--dock-card);
  }
  .num {
    font: 700 26px/1 'Segoe UI Variable Display', 'Segoe UI', sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .slide {
    position: relative;
    height: 38px;
    overflow: hidden;
    border-radius: 11px;
    background: var(--surface-3);
  }
  .slide i {
    position: absolute;
    inset: 0;
    border-radius: 11px;
    background: var(--accent);
    transform: translateX(calc((100% - 22px) * (var(--f) - 1)));
  }
  .slide.off i {
    background: rgb(255 255 255 / 0.25);
  }
  .slide:has(input:focus-visible) {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
  input[type='range'] {
    margin: 0;
    appearance: none;
    background: transparent;
    cursor: pointer;
    outline: none;
  }
  /* Boşluk 9 + çizginin yarısı 2 = 11: dolgu ucunun (22 px) tam ortası. */
  .slide input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .slide input::-webkit-slider-runnable-track {
    height: 38px;
    padding: 0 9px;
    box-sizing: border-box;
  }
  .slide input::-webkit-slider-thumb {
    appearance: none;
    width: 4px;
    height: 18px;
    margin-top: 10px;
    border-radius: 2px;
    background: var(--on-accent);
    opacity: 0.75;
    transition: transform 120ms ease-out;
  }
  .slide.off input::-webkit-slider-thumb {
    background: var(--text);
  }
  .slide input:active::-webkit-slider-thumb {
    transform: scaleY(1.2);
  }
  /* Çıkış aygıtları */
  .outs {
    display: grid;
    gap: 2px;
    margin: 10px -5px -5px;
  }
  .out {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 40px;
    padding: 5px 10px;
    border-radius: 10px;
    text-align: left;
    color: var(--text-2);
  }
  .out .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .out small {
    margin-left: 6px;
    font-weight: 400;
  }
  .out.on {
    background: var(--surface-2);
    color: var(--text);
  }
  .tick {
    width: 16px;
    height: 16px;
    stroke-width: 2.4;
    color: var(--accent);
  }
  /* Uygulama sesleri. Açılıp kapanırken yükseklik canlandırılmaz; içerik yalnız opacity ile belirir. */
  .acc {
    padding: 4px;
  }
  .acc-h {
    width: 100%;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 9px;
    border-radius: 10px;
    font-size: 12.5px;
    font-weight: 600;
  }
  .acc-h .r {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .chev {
    width: 14px;
    height: 14px;
    transition: transform 120ms ease-out;
  }
  .chev.open {
    transform: rotate(180deg);
  }
  .mix {
    display: grid;
    gap: 2px;
    max-height: 182px;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .mrow {
    display: grid;
    grid-template-columns: 24px 84px minmax(0, 1fr) 24px 26px;
    align-items: center;
    gap: 8px;
    padding: 5px 5px 5px 9px;
    border-radius: 10px;
  }
  .ic {
    width: 24px;
    height: 24px;
    border-radius: 7px;
  }
  img.ic {
    object-fit: contain;
  }
  .ic.letter,
  .ic.sys {
    display: grid;
    place-items: center;
    background: var(--surface-3);
    font-size: 11px;
    font-weight: 700;
  }
  .ic.sys svg {
    width: 15px;
    height: 15px;
  }
  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }
  .vl {
    font-size: 11.5px;
    text-align: right;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .mb {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
  }
  .mb svg {
    width: 15px;
    height: 15px;
  }
  .mrow.muted :is(.nm, .vl, .ic) {
    opacity: 0.5;
  }
  .sm {
    min-width: 0;
    height: 22px;
  }
  .sm::-webkit-slider-runnable-track {
    height: 5px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--text) calc(6px + (100% - 12px) * var(--f)), var(--surface-3) 0);
  }
  .sm::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -3.5px;
    border-radius: 50%;
    background: var(--text);
    transition: transform 120ms ease-out;
  }
  .sm:active::-webkit-slider-thumb {
    transform: scale(1.2);
  }
  .sm:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: 6px;
  }
  .sm.off {
    opacity: 0.4;
  }
  .empty {
    padding: 4px 9px 9px;
  }
  /* Hızlı ayarlar: açıkken yalnız yuvarlak vurgu renginde. */
  .quick {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .tile {
    display: grid;
    justify-items: start;
    min-width: 0;
    padding: 10px;
    text-align: left;
    transition: transform 120ms ease-out;
  }
  .tile i {
    width: 32px;
    height: 32px;
    margin-bottom: 8px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--surface-3);
  }
  .tile.on i {
    background: var(--accent);
    color: var(--on-accent);
  }
  .tile b,
  .tile small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tile b {
    font-size: 12.5px;
    font-weight: 600;
  }
  .tile:disabled {
    opacity: 0.5;
  }
  .ctl button:active,
  .mute:active,
  .tile:active {
    transform: scale(0.96);
  }
  .out:hover,
  .acc-h:hover,
  .mb:hover,
  .link:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2px 0 6px;
    font-size: 12px;
    color: var(--text-2);
  }
  footer span {
    display: flex;
    align-items: center;
    gap: 7px;
    font-variant-numeric: tabular-nums;
  }
  .link {
    padding: 6px 10px;
    border-radius: 9px;
    font-weight: 600;
    color: var(--text-2);
  }
  .dim {
    color: var(--text-2);
  }
  @media (prefers-reduced-motion: reduce) {
    button,
    .chev,
    input::-webkit-slider-thumb {
      transition: none;
    }
  }
</style>
