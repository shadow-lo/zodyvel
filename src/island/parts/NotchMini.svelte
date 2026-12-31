<script lang="ts" module>
  export type MiniAction =
    | { op: 'stop'; session: string }
    | { op: 'front'; session: string }
    | { op: 'detail'; session: string }
    | { op: 'write'; session: string }
    | { op: 'close' }
    | { op: 'music'; action: 'toggle' | 'next' | 'prev' }
    | { op: 'musicFocus' }
    | { op: 'timer'; action: 'start' | 'pause' | 'add' | 'reset'; id: number };
</script>

<script lang="ts">
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  // Mini pencereler (Faz 9; eskiz design/eskiz-paket3.html ekran 1–3): fare bir hapa gelince ('Mini pencere'
  // kipinde) hap bu pencereye büyür. Mini AI 540×140, Mini Oynatıcı 420×112, Mini Kronometre 420×128.
  // Boşta hiçbir şey kıpırdamaz: saniyelik sayaç yalnız pencere açıkken ve bir şey sürerken çalışır,
  // ilerleme çizgisi yalnız transform (scaleX) ile güncellenir.
  import Crew from '../../mascot/Crew.svelte';
  import { characterOf } from '../../mascot/characters';
  import { holdJobs, jobName } from '../../lib/agent-hold';
  import { clockText } from '../../lib/clock-cards';
  import { toolName } from '../../lib/format';
  import { meterItems, MINI_SIZE, type LiveItem, type MiniKind } from '../../lib/live';
  import { stepVerb } from '../../lib/steps';
  import type { AgentSession, AgentStep, MeterState, NowPlaying, ZodyMood } from '../../lib/types';
  import { led } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import Px from './Px.svelte';
  import Ring from './Ring.svelte';

  interface Props {
    kind: MiniKind;
    /** Mini AI: oturum (çalışan hap ya da bitti/hata bildirimi). */
    session?: AgentSession | null;
    /** Mini Oynatıcı: çalan (ya da pencere açıkken duraklatılan) şarkı ve kapağı. */
    music?: NowPlaying | null;
    art?: string | null;
    /** Mini Kronometre: bütün Zodymetreler ve fareyle gelinen hap. */
    meters?: MeterState[];
    item?: LiveItem | null;
    /** Saniyelik saat (Zodymetre çalışırken ada saniyede bir ilerletir). */
    now: number;
    reduce?: boolean;
    onaction: (action: MiniAction) => void;
  }
  let { kind, session = null, music = null, art = null, meters = [], item = null, now, reduce = false, onaction }: Props = $props();

  const px = usePixel();
  const size = $derived(MINI_SIZE[kind]);

  // Kendi saniyelik saati: yalnız AI turu ya da şarkı sürerken ve pencere açıkken (bileşen kapanınca durur).
  const tick = $derived(seconds.now);
  const ticking = $derived((kind === 'ai' && session?.status === 'running') || (kind === 'music' && Boolean(music?.playing)));
  $effect(() => {
    if (!ticking) return;
    return tickSeconds();
  });
  const at = $derived(Math.max(now, tick));

  // ---------- Mini AI ----------
  const MOOD: Record<string, ZodyMood> = { running: 'working', done: 'done', error: 'error', waiting_input: 'attention' };
  const mood = $derived<ZodyMood>(session ? (MOOD[session.status] ?? 'idle') : 'idle');
  // Sade B (design/sade-B-bildirim.html): tek renk durumdan; renk alanı, Zody gözleri ve süre aynı renkte.
  const tone = $derived(mood === 'done' ? 'var(--st-done)' : mood === 'error' ? 'var(--st-error)' : mood === 'attention' ? 'var(--st-approval)' : 'var(--st-working)');
  const turn = $derived.by(() => {
    if (!session) return [] as AgentStep[];
    const from = session.turnStartedAt ?? session.statusSince;
    return session.steps.filter(s => !s.sub && s.at >= from && s.kind !== 'prompt');
  });
  const current = $derived([...turn].reverse().find(s => s.state === 'now') ?? turn.at(-1) ?? null);
  const elapsed = $derived.by(() => {
    if (!session) return '';
    const from = session.turnStartedAt ?? session.statusSince;
    const to = session.status === 'running' ? at : (session.turnEndedAt ?? session.statusSince);
    return clockText(Math.max(0, to - from));
  });
  const statusText = $derived(
    !session ? '' : session.status === 'running' ? (session.holding ? 'Arka planda' : 'Çalışıyor') : session.status === 'waiting_input' ? 'Seni bekliyor' : session.status === 'error' ? 'Hata' : session.stopped ? 'Durduruldu' : 'Bitti',
  );
  /** Tek sakin satır: tur sürerken anlık adım, bitince son cevabın başı (Markdown işaretleri atılır). */
  const detail = $derived.by(() => {
    if (!session) return '';
    if (session.holding) return holdJobs(session).map(jobName).join(', ');
    if (session.status === 'running' && current) return [stepVerb(current), current.target && current.kind !== 'done' ? current.target : ''].filter(Boolean).join(' ');
    const text = (session.status !== 'running' && session.status !== 'error' ? session.lastReply : null) ?? session.step;
    return text
      .replace(/```[\s\S]*?```/g, ' ')
      .replace(/[`*_#>]+/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
      .replace(/\s+/g, ' ')
      .trim();
  });
  // ---------- Mini Oynatıcı ----------
  const position = $derived.by(() => {
    if (!music) return 0;
    const moved = music.playing ? Math.max(0, at - music.updatedAt) : 0;
    return Math.min(music.durationMs || Infinity, music.positionMs + moved);
  });
  const progress = $derived(music?.durationMs ? Math.min(1, position / music.durationMs) : 0);

  // ---------- Mini Kronometre ----------
  const timers = $derived(meterItems(meters, at).slice(0, 3));
  let picked = $state<number | null>(null);
  const timer = $derived(timers.find(t => t.meterId === (picked ?? item?.meterId)) ?? timers[0] ?? null);
</script>

<div class="mini {kind}" class:still={reduce} style:width="{size.w}px">
  {#if kind === 'ai' && session}
    <span class="field" style:--c={tone} aria-hidden="true"></span>
    <Crew who={characterOf(session.tool)} {mood} size={64} body={px?.on ? '#b9c0dc' : 'var(--wa-16)'} eyeColor={tone} />
    <div class="txt">
      <span class="eyebrow">{statusText} · {elapsed}</span>
      <b class="title">{session.project}</b>
      <span class="sub">{detail}{detail ? ' · ' : ''}{toolName(session.tool)}</span>
    </div>
    <div class="acts">
      <button class="x" title="Kapat" aria-label="Kapat" onclick={() => onaction({ op: 'close' })}>
        <Px name="x"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></Px>
      </button>
      <!-- Tek düğme; kartın boş yeri ayrıntıyı açar (alttaki hap). -->
      {#if session.status === 'running'}
        {#if session.attach}
          <button class="btn main" onclick={() => onaction({ op: 'stop', session: session.id })}>Durdur</button>
        {:else if session.app}
          <button class="btn main" onclick={() => onaction({ op: 'front', session: session.id })}>Pencereye git</button>
        {:else}
          <button class="btn main" onclick={() => onaction({ op: 'detail', session: session.id })}>Ayrıntı</button>
        {/if}
      {:else}
        <button class="btn main" onclick={() => onaction({ op: 'write', session: session.id })}>Yaz</button>
      {/if}
    </div>
  {:else if kind === 'music' && music}
    <span class="cover">{#if art}<img src={art} alt="" />{/if}</span>
    <div class="tx">
      <b>{music.title}</b>
      <span class="ar"
        ><span class="who">{music.artist}</span>{#if music.app}{#if music.artist}<small> · </small>{/if}<!-- Kaynak (Chrome, Spotify): medyanın çaldığı açık uygulamaya / sekmeye geçer. --><button
            class="src"
            title={`${music.app} penceresine geç`}
            onclick={() => onaction({ op: 'musicFocus' })}
            >{music.app}<Px name="ne" size={7}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6h9v9M18 6L7 17" /></svg></Px></button
          >{/if}</span
      >
      <div class="ctl">
        <button class="c" title="Önceki" aria-label="Önceki" disabled={!music.canPrev} onclick={() => onaction({ op: 'music', action: 'prev' })}>
          <Px name="prev"><svg viewBox="0 0 24 24"><path d="M7 5v14M19 5L9 12l10 7z" /></svg></Px>
        </button>
        <button class="c pp" title={music.playing ? 'Duraklat' : 'Oynat'} aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => onaction({ op: 'music', action: 'toggle' })}>
          {#if music.playing}
            <Px name="pause"><svg viewBox="0 0 24 24"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg></Px>
          {:else}
            <Px name="play"><svg viewBox="0 0 24 24"><path d="M7 4l13 8-13 8z" /></svg></Px>
          {/if}
        </button>
        <button class="c" title="Sonraki" aria-label="Sonraki" disabled={!music.canNext} onclick={() => onaction({ op: 'music', action: 'next' })}>
          <Px name="next"><svg viewBox="0 0 24 24"><path d="M17 5v14M5 5l10 7-10 7z" /></svg></Px>
        </button>
      </div>
      {#if music.durationMs > 0}
        <div class="prog">
          <span>{clockText(position)}</span>
          <span class="tr"><i style:transform="scaleX({progress})"></i></span>
          <span>{clockText(music.durationMs)}</span>
        </div>
      {/if}
    </div>
  {:else if kind === 'timer' && timer}
    {#if timers.length > 1}
      <div class="ktabs">
        {#each timers as t (t.key)}
          <button class="ktab" class:on={t.key === timer.key} onclick={() => (picked = t.meterId ?? null)}>
            <Ring ratio={t.ratio ?? 0} size={14} stroke={3} color={t.color || 'var(--accent)'} />{t.title} <span class="tnum">{t.time}</span>
          </button>
        {/each}
      </div>
    {/if}
    <div class="bd">
      <div class="rg" class:paused={!timer.running} style:--k={timer.color || 'var(--accent)'}>
        <Ring ratio={timer.ratio ?? 0} size={92} stroke={4.5} color={timer.color || 'var(--accent)'} />
        <b {...led(!!px?.on, timer.time)}>{timer.time}</b>
        <small>{timer.running ? 'kalan' : 'duraklatıldı'}</small>
      </div>
      <div class="tx">
        <div class="t1">Zodymetre{timers.length > 1 ? ` · ${timers.length} sayaç` : ''}</div>
        <div class="t2">{timer.title}</div>
        <div class="bt">
          <button class="btn" onclick={() => onaction({ op: 'timer', action: timer.running ? 'pause' : 'start', id: timer.meterId ?? 0 })}>{timer.running ? 'Duraklat' : 'Devam'}</button>
          <button class="btn" onclick={() => onaction({ op: 'timer', action: 'add', id: timer.meterId ?? 0 })}>+5 dk</button>
          <button class="btn ghost" onclick={() => onaction({ op: 'timer', action: 'reset', id: timer.meterId ?? 0 })}>Bitir</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  /* Boş yere tıklama alttaki hapın düğmesine geçer (ilgili sekme açılır); yalnız düğmeler tıklanır. */
  .mini {
    position: relative;
    z-index: 1;
    height: 100%;
    pointer-events: none;
    white-space: normal;
    animation: show var(--t-fast) var(--ease) both;
  }
  .mini button {
    pointer-events: auto;
  }
  @keyframes show {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.98);
    }
  }
  .mini.still {
    animation: none;
  }
  .btn {
    font: inherit;
    font-size: var(--fs-11-5);
    white-space: nowrap;
    padding: 4px 11px;
    border-radius: 9px;
    color: var(--text);
    background: var(--surface-2);
    box-shadow: inset 0 1px 0 var(--wa-8);
  }
  .btn:hover {
    background: var(--surface-3);
  }
  .btn.ghost {
    background: none;
    box-shadow: inset 0 0 0 1px var(--line);
    color: var(--text-2);
  }
  .btn svg {
    width: 13px;
    height: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
    stroke-linecap: round;
  }

  /* Mini AI (sade B): kutu yok; sol yarıda durum rengi, tek başlık, tek sakin satır, tek düğme. */
  .ai {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px 14px 22px;
  }
  .ai > :not(.field) {
    position: relative;
  }
  .field {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: linear-gradient(100deg, color-mix(in srgb, var(--c) 55%, transparent) 0%, color-mix(in srgb, var(--c) 18%, transparent) 36%, transparent 68%);
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .eyebrow {
    font-size: var(--fs-12);
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .title {
    margin-top: 1px;
    font-size: 17px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    margin-top: 3px;
    font-size: var(--fs-12-5, 12.5px);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    flex: none;
    align-self: stretch;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: space-between;
  }
  .ai .btn.main {
    height: 30px;
    padding: 0 14px;
    border-radius: 10px;
    background: var(--primary-bg);
    color: var(--primary-ink);
    font-weight: 600;
    font-size: var(--fs-12-5, 12.5px);
    box-shadow: inset 0 0 0 1px var(--primary-line);
  }
  .ai .btn.main:hover {
    background: var(--primary-bg-hover);
  }
  .x {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-3);
  }
  .x:hover {
    color: var(--text);
  }
  .x svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
    stroke-linecap: round;
  }
  /* Mini Oynatıcı */
  .music {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 4px 16px 10px 12px;
  }
  .cover {
    width: 84px;
    height: 84px;
    border-radius: 14px;
    flex: none;
    overflow: hidden;
    background: var(--cover-fallback);
    box-shadow: 0 6px 22px color-mix(in srgb, var(--cover, var(--coral)) 38%, transparent);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .music .tx {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .music .tx b {
    font-size: var(--fs-15);
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ar {
    font-size: var(--fs-12-5, 12.5px);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ar {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .ar .who {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .src {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    margin-left: 2px;
    padding: 1px 7px;
    border-radius: 999px;
    font: inherit;
    font-size: var(--fs-11);
    color: var(--text-2);
    background: var(--wa-6);
    cursor: pointer;
  }
  .src:hover {
    color: var(--text-1);
    background: var(--wa-10);
  }
  .src svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
  }
  .music small {
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .c {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  .c:hover:not(:disabled) {
    color: var(--text);
  }
  .c:disabled {
    opacity: 0.35;
  }
  .c svg {
    width: 14px;
    height: 14px;
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .c.pp {
    width: 34px;
    height: 34px;
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .c.pp svg {
    width: 12px;
    height: 12px;
  }
  .prog {
    margin-top: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--fs-10-5, 10.5px);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .tr {
    flex: 1;
    height: 3px;
    border-radius: 3px;
    background: var(--wa-10);
    overflow: hidden;
  }
  .tr i {
    display: block;
    height: 100%;
    width: 100%;
    border-radius: 3px;
    background: linear-gradient(90deg, #ffb08a, #c3a2ff);
    transform-origin: left;
  }

  /* Mini Kronometre */
  .timer {
    padding: 4px 14px 12px;
  }
  .ktabs {
    display: flex;
    gap: 4px;
    margin-bottom: 4px;
  }
  .ktab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-11-5);
    padding: 3px 9px 3px 6px;
    border-radius: 99px;
    color: var(--text-3);
    border: 1px solid transparent;
  }
  .ktab.on {
    background: var(--surface-2);
    color: var(--text);
    border-color: var(--line);
  }
  .tnum {
    font-variant-numeric: tabular-nums;
  }
  .bd {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .rg {
    position: relative;
    width: 92px;
    height: 92px;
    flex: none;
    display: grid;
    place-items: center;
  }
  .rg :global(svg) {
    position: absolute;
    inset: 0;
  }
  .rg.paused {
    opacity: 0.55;
  }
  .rg b {
    position: relative;
    font-size: 19px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    background: linear-gradient(180deg, #fff 35%, var(--k));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .rg small {
    position: absolute;
    bottom: 20px;
    font-size: var(--fs-10, 10px);
    color: var(--text-3);
  }
  .timer .tx {
    flex: 1;
    min-width: 0;
  }
  .t1 {
    font-size: var(--fs-11-5);
    color: var(--text-3);
  }
  .t2 {
    font-size: var(--fs-15);
    font-weight: 650;
    margin: 1px 0 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .timer .bt {
    flex-wrap: wrap;
  }
</style>
