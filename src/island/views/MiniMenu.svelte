<script lang="ts">
  // Karşılamada mini menü (Özellikler › Ada, varsayılan kapalı; 07.12.2026). Eski Kaynaklar minisinin
  // (solda öne çıkan kart, sağda Mail/GitHub ve oturum karoları) küçük, Zody temasına giydirilmiş hâli. Yalnız
  // Zody temasında, onay ve uzaktan sahnesi dışında çizilir (shell.menu). Veri lib/sources.svelte.ts hubView'dan:
  // sol kart `featured`, karolar `tiles`. Her oturum karosunda kendi küçük Dots'u (lib/glance.ts agentDot).
  // Karoya ilk dokunuş sol kartı ona çevirir (2 dk), seçili karoya ya da sol karta dokunmak ayrıntıyı açar.
  // Hareket yalnız transform/opacity; boşta hiçbir şey oynamaz (Dots döngüsü yalnız düşünen/çalışan oturumda).
  import { fadeText } from '../../lib/fade-text';
  import { firstWords, greeting } from '../../lib/cockpit';
  import { agentDot, idleSay } from '../../lib/glance';
  import { data, openSettings, type IslandContext } from '../../lib/store.svelte';
  import { hub, hubView, sourceState } from '../../lib/sources.svelte';
  import { countText, tileSession, TILE_COLORS, type SourceId, type Tile } from '../../lib/sources';
  import { since, toolName } from '../../lib/format';
  import type { DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';
  import ZodyDots from '../parts/ZodyDots.svelte';
  import SourceZody from '../parts/SourceZody.svelte';
  import MusicStrip from '../parts/MusicStrip.svelte';
  import { todoListOn } from '../../lib/types';

  interface Props {
    ctx: IslandContext;
    /** Zody'nin genel Dots durumu ve tema yerleşimi (çentikle aynı). */
    zdots: { state: DotState; slot: DotsSlot };
    /** Z4 müzik şeridi (modül kapalıyken hiç gelmez). */
    strip?: boolean;
    /** AI ayrıntısı. */
    onopen: () => void;
    onmusic: () => void;
    onsource: (id: SourceId) => void;
    onsession: (id: string) => void;
  }
  let { ctx, zdots, strip = false, onopen, onmusic, onsource, onsession }: Props = $props();

  /** Karo Dots'u: tek sıra beş nokta, yüz ve göz kırpma yok (ZodyRow ile aynı). */
  const TILE_SLOT: DotsSlot = { kind: 'pulse', count: 5, rows: 1, blink: false, smile: false };
  const ROWS = 3;

  const now = $derived(Math.max(data.minute, Date.now()));
  const view = $derived(hubView(ctx, now));
  const shownId = $derived(view.shown);
  const lead = $derived.by(() => {
    const id = shownId === 'zody' || shownId === 'mail' || shownId === 'github' ? null : tileSession(shownId);
    return id ? (ctx.agents.find(a => a.id === id) ?? null) : null;
  });
  const hello = $derived(greeting(new Date(now).getHours(), data.settings.appearance.name));
  const say = $derived(idleSay({ asleep: data.asleep, tired: ctx.tired, openTodos: todoListOn(data.settings.modules) ? (ctx.today?.todos.filter(t => !t.done).length ?? 0) : 0, playing: Boolean(strip && ctx.music?.playing) }));

  const STATUS: Record<string, string> = { running: 'Çalışıyor', waiting_input: 'Cevabını bekliyor', waiting_approval: 'Onayını bekliyor', done: 'Bitti', error: 'Hata verdi' };
  const doing = $derived(lead ? lead.step || firstWords(lead.lastReply, 80) || STATUS[lead.status] || '' : '');

  const src = $derived(shownId === 'mail' || shownId === 'github' ? sourceState(shownId) : null);
  const srcRows = $derived(src ? (src.id === 'mail' ? src.items.filter(i => i.unread) : src.items).slice(0, ROWS) : []);

  function agentOf(t: Tile) {
    const id = tileSession(t.id);
    return id ? (ctx.agents.find(a => a.id === id) ?? null) : null;
  }
  function tileIcon(t: Tile): string {
    return t.kind === 'codex' ? 'CX' : 'CC';
  }
  function openTile(t: Tile) {
    const id = tileSession(t.id);
    if (id) onsession(id);
    else if (t.id === 'mail' || t.id === 'github') onsource(t.id);
    else onopen();
  }
  function pick(t: Tile) {
    if (t.id === 'more' || shownId === t.id) return openTile(t);
    hub.pick = { id: t.id, at: Date.now() };
  }
  function openShown() {
    if (lead) onsession(lead.id);
    else if (shownId === 'mail' || shownId === 'github') onsource(shownId);
    else onopen();
  }
  function readMail(id: string) {
    hub.mailFocus = id;
    onsource('mail');
  }
</script>

<div class="menu">
  <div class="top">
    <!-- Sol kart: o an öne çıkan (onay bekleyen/çalışan oturum › kırık CI › okunmamış mail › Zody). -->
    <section class="hero" style:--k={lead ? TILE_COLORS[lead.tool === 'codex' ? 'codex' : 'claude'] : src ? TILE_COLORS[src.id] : 'var(--accent)'}>
      {#if lead}
        <button class="me" onclick={openShown} title="Ayrıntıyı aç"><ZodyDots state={agentDot(lead, now)} slot={zdots.slot} face={34} stack framed /></button>
        <button class="tx" onclick={openShown} title="Ayrıntıyı aç">
          <span class="eb">{toolName(lead.tool)} · {lead.project}</span>
          <span class="hi" use:fadeText={doing}>{doing}</span>
          <span class="say">{STATUS[lead.status] ?? ''} · {since(lead.turnStartedAt ?? lead.statusSince, now)}</span>
        </button>
      {:else if src}
        <button class="me" onclick={openShown} title="{src.id === 'mail' ? 'Mail' : 'GitHub'} sekmesini aç"><SourceZody tile={src.id} tone={src.status === 'error' ? 'alert' : src.badge ? 'attention' : 'calm'} mood={src.status === 'error' ? 'error' : src.badge ? 'attention' : 'idle'} size={34} bump={hub.bump?.id === src.id ? hub.bump.key : null} /></button>
        <span class="tx">
          <button class="eb hd" onclick={openShown}>{src.id === 'mail' ? 'Mail' : 'GitHub'}{#if src.badge > 0}<b class="tnum">{countText(src.badge)}{src.id === 'mail' ? ' okunmamış' : ''}</b>{/if}<i aria-hidden="true">↗</i></button>
          {#each srcRows as item (item.id)}
            <button class="sub" onclick={() => (src.id === 'mail' ? readMail(item.id) : onsource('github'))} title="{item.title} · {item.summary}"><i class="pt" aria-hidden="true"></i><b>{item.title}</b><span>{item.summary}</span></button>
          {:else}
            <span class="say">{src.status === 'ok' ? (src.id === 'mail' ? 'Okunmamış mail yok.' : 'Yeni bir şey yok.') : src.status === 'error' ? (src.error ?? 'Bağlantıda sorun var.') : 'Bağlanıyor…'}</span>
          {/each}
        </span>
      {:else}
        <span class="me"><ZodyDots state={zdots.state} slot={zdots.slot} face={34} stack framed greet /></span>
        <button class="tx" onclick={onopen} title="AI'ı aç">
          <span class="hi" use:fadeText={hello}>{hello}</span>
          <span class="say">{say}</span>
        </button>
      {/if}
    </section>

    <!-- Sağ: Mail ve GitHub hep önce, sonra her oturum ayrı karo (en çok 6). -->
    <section class="grid" aria-label="Kaynaklar">
      {#each view.tiles as t (t.id)}
        {@const a = agentOf(t)}
        <button class="tile {t.tone}" class:on={shownId === t.id} style:--k={TILE_COLORS[t.kind]} onclick={() => pick(t)} title={t.hint ?? t.label}>
          {#if a}
            <span class="ic">{tileIcon(t)}</span>
            <span class="nm">{t.label}</span>
            <span class="dc"><ZodyDots state={agentDot(a, now)} slot={TILE_SLOT} limits={a.limit ? [0] : []} /></span>
          {:else if t.id === 'more'}
            <span class="nm more">{t.label}</span>
          {:else}
            <SourceZody tile={t.kind} tone={t.tone} size={18} bump={hub.bump?.id === t.id ? hub.bump.key : null} />
            <span class="nm">{t.label}</span>
            {#if t.count}<b class="badge tnum">{countText(t.count)}</b>{:else if t.note}<small class="note">{t.note}</small>{/if}
          {/if}
        </button>
      {/each}
      {#if view.tiles.length < 6}
        <button class="tile add" onclick={openSettings} title="Ayarlar › Mesaj ve mail">+ Kaynak ekle</button>
      {/if}
      {#if view.noSessions}<small class="paused">Çalışan Claude oturumu yok</small>{/if}
    </section>
  </div>

  {#if strip && ctx.music}
    <MusicStrip music={ctx.music} onopen={onmusic} />
  {/if}
</div>

<style>
  .menu {
    /* --bar-h: üst çubuk (+ Sekmeler karşılamasında alttaki sabitlenenler satırı; Island.svelte barFor). */
    height: calc(100% - var(--bar-h, 36px));
    padding: 2px 18px 10px;
    display: flex;
    flex-direction: column;
  }
  button {
    font: inherit;
    color: inherit;
    border: 0;
    background: none;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  .top {
    flex: none;
    height: 136px;
    display: flex;
    gap: 8px;
    min-height: 0;
  }
  /* Sol kart: Zody teması hero kartı (zemin + ince kenar, 16 px köşe); renk yalnız ince üst çizgide. */
  .hero {
    flex: 1;
    min-width: 0;
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-radius: 16px;
    background: var(--wa-5);
    border: 1px solid var(--wa-8);
    overflow: hidden;
  }
  .hero::before {
    content: '';
    position: absolute;
    inset: 0 16px auto;
    height: 1.5px;
    border-radius: 1px;
    background: var(--k);
    opacity: 0.55;
  }
  .me {
    flex: none;
    --dot-size: 4px;
    --dot-gap: 3px;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    line-height: 1.3;
  }
  .eb {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-11);
    font-weight: 600;
    color: var(--k);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hd b {
    font-weight: 600;
    color: var(--text-2);
  }
  .hd i {
    margin-left: auto;
    font-style: normal;
    color: var(--text-3);
  }
  .hi {
    font-size: var(--fs-14, 14px);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
  }
  .say {
    font-size: var(--fs-11);
    color: var(--text-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: var(--fs-11);
    white-space: nowrap;
    transition: transform var(--t-fast) var(--ease);
  }
  .sub:hover {
    transform: translateX(2px);
  }
  .sub b {
    flex: none;
    max-width: 50%;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
    color: var(--text);
  }
  .sub span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text-3);
  }
  .pt {
    flex: none;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--k);
  }
  /* Sağ ızgara: 2 sütun, 30 px karolar; renk yalnız kenarda ve noktalarda. */
  .grid {
    flex: none;
    width: 262px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-auto-rows: 30px;
    align-content: start;
    gap: 6px;
  }
  .tile {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px 0 5px;
    border-radius: 10px;
    background: var(--wa-5);
    border: 1px solid color-mix(in srgb, var(--k) 22%, transparent);
    font-size: var(--fs-11-5, 11.5px);
    color: var(--text);
    transition:
      transform var(--t-fast) var(--ease),
      background-color var(--t-fast);
    --dot-size: 3px;
    --dot-gap: 2px;
  }
  .tile:hover {
    background: var(--wa-9);
    transform: translateY(-1px);
  }
  .tile.on {
    border-color: color-mix(in srgb, var(--k) 60%, transparent);
    background: color-mix(in srgb, var(--k) 10%, var(--wa-5));
  }
  .tile.attention {
    border-color: color-mix(in srgb, var(--amber) 40%, transparent);
  }
  .tile.alert {
    border-color: color-mix(in srgb, var(--red) 40%, transparent);
  }
  .ic {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    display: grid;
    place-items: center;
    font-size: 8.5px;
    font-weight: 700;
    background: color-mix(in srgb, var(--k) 16%, transparent);
    color: var(--k);
  }
  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nm.more {
    text-align: center;
    color: var(--text-2);
  }
  .dc {
    flex: none;
    display: flex;
  }
  .badge {
    flex: none;
    min-width: 17px;
    height: 17px;
    padding: 0 5px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    font-size: var(--fs-10-5);
    font-weight: 700;
    color: var(--on-amber);
    background: var(--amber);
  }
  .note {
    flex: none;
    font-size: var(--fs-10-5);
    color: var(--text-3);
  }
  .alert .note {
    color: var(--red);
  }
  .off .nm {
    color: var(--text-3);
  }
  .add {
    justify-content: center;
    color: var(--text-2);
    background: transparent;
    border: 1px dashed var(--wa-16);
  }
  .paused {
    grid-column: 1 / -1;
    font-size: var(--fs-11);
    color: var(--text-3);
    padding-left: 2px;
  }
</style>
