<script lang="ts">
  import { fadeText } from '../../lib/fade-text';
  // Mini ada, tek sahne (sade tasarım B, Faz 2; design/sade-B-v2.html "Mini ada"). Bir anda tek sahne:
  // onay › uzaktan › çalışan › bitti › müzik › saat (lib/scene.ts). Renk alanı adanın kendisinde (ColorField),
  // sahnenin sol yarısını doldurur; burada kutu, kenar ya da renkli rozet yok. Diğer her şey altta renksiz
  // tek satırda. Süreler dakika çözünürlüğünde (data.minute): saniyelik sayaç ve boşta animasyon yok.
  import Zody from '../../mascot/Zody.svelte';
  import Crew from '../../mascot/Crew.svelte';
  import { characterOf } from '../../mascot/characters';
  import { since, toolName, windowLabel } from '../../lib/format';
  import { agentMood } from '../../lib/mood';
  import { stepVerb } from '../../lib/steps';
  import { answerApproval, data, focusSession, foldApproval, musicControl, openSettings, passToTool, type IslandContext } from '../../lib/store.svelte';
  import { hubOn, sourceState } from '../../lib/sources.svelte';
  import { parseMarkdown } from '../../lib/markdown';
  import { recentEdits, todoProgress } from '../../lib/agent-view';
  import { remote, remoteStop } from '../../lib/remote.svelte';
  import { remoteView } from '../../lib/remote';
  import type { DockItem, Scene } from '../../lib/scene';
  import type { SourceId } from '../../lib/sources';
  import ApprovalCard from '../parts/ApprovalCard.svelte';
  import { writeMode } from '../../lib/write';
  import ZodyDots from '../parts/ZodyDots.svelte';
  import type { DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';
  import type { Tab } from '../../lib/tabs';
  import { idleSay, rowsSay, type GlanceLine, type JobChip } from '../../lib/glance';
  import ZodyRow from '../parts/ZodyRow.svelte';
  import JobsStrip from '../parts/JobsStrip.svelte';
  import { greeting } from '../../lib/cockpit';
  import MusicStrip from '../parts/MusicStrip.svelte';
  import Px from '../parts/Px.svelte';
  import { todoListOn } from '../../lib/types';

  interface Props {
    ctx: IslandContext;
    scene: Scene;
    dock: DockItem[];
    onopen: () => void;
    onmusic: () => void;
    /** Yazma sahnesi (Yeni görünüm + özellik açıksa verilir): "Yaz" o oturumla açar. */
    onwrite?: (target: string) => void;
    /** Mail/GitHub ayrıntısı (alt satırdan). */
    onsource?: (id: SourceId) => void;
    /** Z3 ilk açılan alan (lib/glance.ts): sahnenin altındaki kısa satırlar. */
    lines?: GlanceLine[];
    /** Z3: temada Dots yeri varsa Zody yüzü noktalarla çizilir; null: eski tek Zody. */
    zdots?: { state: DotState; slot: DotsSlot } | null;
    /** Z4: ilk açılan alanın ikinci bölümü, müzik şeridi (shell.musicStrip; modül kapalıyken hiç gelmez). */
    strip?: boolean;
    onsession?: (id: string) => void;
    ontab?: (tab: Tab) => void;
    /** Hızlı erişim (07.12.2026): Zody alanında alt satırın sağında tek tıkla Mail ve GitHub. */
    quick?: boolean;
    /** R2 liste kipi: oturumların hepsi satırda (sahnedeki dahil), hero küçük. */
    rows?: boolean;
    /** R2 İşlerim şeridi (J1 doldurur; boşken çizilmez). */
    jobs?: JobChip[];
    onjob?: (id: string) => void;
  }
  let { ctx, scene, dock, onopen, onmusic, onwrite, onsource, lines = [], zdots = null, strip = false, onsession, ontab, quick = false, rows = false, jobs = [], onjob }: Props = $props();

  // ---------- Hızlı erişim: Mail hep önce, sonra GitHub (2026-10 Kaynaklar kararı; aşağı itilmez) ----------
  // Kaynak kapalıysa simge soluk durur ve Ayarlar'ı açar (bağlamak için tek tık). Sayı rozette; alt satır tekrar etmez.
  // Onay ve uzaktan sahnesinde yok (tek iş tam ekranda).
  const quickOn = $derived(quick && scene.kind !== 'approval' && scene.kind !== 'remote');
  const mailOn = $derived(ctx.tabs.includes('mail'));
  const githubOn = $derived(hubOn() && data.settings.features.sourceGithub);
  const mailBadge = $derived(hubOn() && data.settings.features.sourceMail ? sourceState('mail').badge : 0);
  const githubBadge = $derived(githubOn ? sourceState('github').badge : 0);
  function quickGo(id: SourceId, on: boolean) {
    if (on) onsource?.(id);
    else openSettings();
  }

  const now = $derived(Math.max(data.minute, Date.now()));

  // ---------- Z3: Zody alanı ve kısa satırlar ----------
  // Satırlar sahnede olmayan oturumları zaten gösteriyorsa alt satırdaki "AI +N oturum" tekrar etmez.
  // Müzik şeridi varken alt satırdaki "Müzik" de tekrar etmez.
  const shownDock = $derived(
    dock.filter(d => !(d.id === 'ai' && lines.some(l => 'session' in l.go)) && !(d.id === 'music' && strip && ctx.music) && !(quickOn && (d.id === 'mail' || d.id === 'github'))),
  );
  const hello = $derived(greeting(new Date(now).getHours(), data.settings.appearance.name));
  const say = $derived(idleSay({ asleep: data.asleep, tired: ctx.tired, openTodos: todoListOn(data.settings.modules) ? (ctx.today?.todos.filter(t => !t.done).length ?? 0) : 0, playing: Boolean(strip && ctx.music?.playing) }));
  const rowsHead = $derived(rows ? rowsSay(lines) : null);
  /** Satır simgesi: araç (AI aracı CC, Codex CX); Zodyvel'in başlattığı görev Z. */
  function rowIcon(id: string): { text: string; zody: boolean } {
    const a = ctx.agents.find(x => x.id === id);
    if (!a) return { text: '', zody: false };
    if (a.taskNo) return { text: 'Z', zody: true };
    return { text: a.tool === 'claude' ? 'CC' : a.tool === 'codex' ? 'CX' : String(a.tool).slice(0, 2).toUpperCase(), zody: false };
  }
  function lineClick(l: GlanceLine) {
    if ('session' in l.go) onsession?.(l.go.session);
    else ontab?.(l.go.tab);
  }

  const approval = $derived(ctx.approvals[0]);
  const lead = $derived(scene.lead ? (ctx.agents.find(a => a.id === scene.lead) ?? null) : null);

  // ---------- Onay ----------
  // Birden çok istek bekliyorsa ‹ › ile aralarında geçilir; öne alınan istek kısayolların da hedefidir.
  const queue = $derived(data.settings.modules.agents ? data.approvals.filter(r => !ctx.folded.includes(r)) : []);
  const foldable = $derived(data.settings.features.foldCard);
  const position = $derived(approval ? queue.findIndex(r => r.id === approval.id) : -1);
  function shift(by: number) {
    const target = queue[(position + by + queue.length) % queue.length];
    if (target) data.approvalFirst = target.id;
  }
  const upcoming = $derived.by(() => {
    if (queue.length < 2 || position < 0) return undefined;
    return queue[(position + 1) % queue.length]!.project;
  });
  let passError = $state<string | null>(null);
  const askApp = $derived(approval ? (ctx.agents.find(a => a.id === approval.sessionId)?.app ?? null) : null);
  const planSteps = $derived.by(() => {
    if (approval?.kind !== 'plan' || !approval.plan) return 0;
    const list = parseMarkdown(approval.plan).find(b => b.t === 'list' && b.ordered);
    return list?.t === 'list' ? list.items.filter(i => i.depth === 0).length : 0;
  });

  // ---------- Çalışan / bitti ----------
  const progress = $derived(lead ? todoProgress(lead.todos) : null);
  const current = $derived([...(lead?.steps ?? [])].reverse().find(s => !s.sub && s.kind !== 'prompt') ?? null);
  const doing = $derived.by(() => {
    if (!lead) return '';
    if (progress?.current) return progress.current.active || progress.current.text;
    if (current) return [stepVerb(current), current.target && current.kind !== 'done' ? current.target : ''].filter(Boolean).join(' ');
    return lead.step;
  });
  // G2 düzenleme şeridi: çalışırken turda son değişen iki dosya; tıklayınca ayrıntıda o dosyanın farkı.
  const edits = $derived(lead && scene.kind === 'working' ? recentEdits(lead.changed) : []);
  function openEdit(step: number) {
    if (!lead) return;
    data.selected = lead.id;
    data.usageOpen = false;
    data.detailTab = 'changed';
    data.detailStep = step;
    onopen();
  }
  /** G3: bu süreden yeni biten turda tek seferlik yeşil nabız. */
  const FRESH_DONE_MS = 8_000;
  const reply = $derived.by(() => {
    const text = lead?.lastReply ?? '';
    return text
      .replace(/```[\s\S]*?```/g, ' ')
      .replace(/[`*_#>]+/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
      .replace(/\s+/g, ' ')
      .trim();
  });
  const writable = $derived(Boolean(onwrite && lead && writeMode(lead) !== 'blocked'));
  const canNote = $derived(Boolean(lead?.canNote) && data.settings.features.agentNotes);
  function note() {
    if (!lead) return;
    data.selected = lead.id;
    data.noteFocus = true;
    onopen();
  }

  // ---------- Uzaktan ----------
  const rv = $derived(scene.kind === 'remote' ? remoteView(remote.state, remote.endShown, now, remote.at) : null);

  // ---------- Saat ----------
  const clockNow = $derived(new Date(data.minute || Date.now()));
  const hhmm = $derived(clockNow.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const day = $derived(clockNow.toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long' }));

  function dockClick(id: DockItem['id']) {
    if (id === 'music') onmusic();
    else if (id === 'mail' || id === 'github') onsource?.(id);
    else onopen();
  }
</script>

{#snippet later()}
  {#if foldable && approval?.actionable}
    <button class="fold" onclick={() => approval && foldApproval(approval.id)} title="Kartı küçült, sonra cevapla">Sonra ⌄</button>
  {/if}
{/snippet}

{#snippet nav()}
  {#if queue.length > 1}
    <span class="queue">
      <button class="qb" onclick={() => shift(-1)} aria-label="Önceki istek">‹</button>
      <span>{position + 1}/{queue.length}</span>
      <button class="qb" onclick={() => shift(1)} aria-label="Sonraki istek">›</button>
    </span>
  {/if}
{/snippet}

<div class="body">
  {#if scene.kind === 'approval' && approval?.kind === 'question'}
    <section class="slot ask">
      <span class="who"><span class="eyebrow">Soru · {toolName(approval.tool)} · {approval.project}</span>{@render nav()}{@render later()}</span>
      <p class="title two">“{approval.questions[0]?.question ?? approval.detail}”{#if approval.questions.length > 1}<small> ve {approval.questions.length - 1} soru daha</small>{/if}</p>
      <span class="sub">{approval.action}{#if upcoming}{` · Sıradaki: ${upcoming}`}{/if}</span>
      {#if passError}<p class="err">{passError}</p>{/if}
      <div class="acts">
        {#if approval.actionable}
          <button class="btn" onclick={async () => (passError = await passToTool(approval.id))}>Araçta cevapla</button>
          <button class="btn main" onclick={onopen}>Cevapla</button>
        {:else}
          <span class="native">
            {#if approval.closedEarly}
              {toolName(approval.tool)} adayı beklemedi (bağlantı kaydı eski). Ayarlar › Yapay zekâ › Claude Code › Güncelle.
            {:else if approval.nativeOnly}
              {toolName(approval.tool)} bu soruyu kendi penceresinde soruyor.
            {:else}
              Adadaki süre doldu; {toolName(approval.tool)} penceresinde cevapla.
            {/if}
          </span>
          {#if askApp}<button class="btn" onclick={async () => (passError = await focusSession(approval.sessionId))}>{windowLabel(askApp)} ↗</button>{/if}
          <button class="btn" onclick={async () => (passError = await passToTool(approval.id))}>Kapat</button>
        {/if}
      </div>
    </section>
  {:else if scene.kind === 'approval' && approval?.kind === 'plan'}
    <section class="slot ask">
      <span class="who"><span class="eyebrow">Plan · {toolName(approval.tool)} · {approval.project}{#if planSteps}{` · ${planSteps} adım`}{/if}</span>{#if approval.demo}<small>Örnek</small>{/if}{@render nav()}{@render later()}</span>
      <p class="title two">{approval.detail}</p>
      {#if upcoming}<span class="sub">Sıradaki: {upcoming}</span>{/if}
      {#if passError}<p class="err">{passError}</p>{/if}
      <div class="acts">
        {#if approval.actionable}
          <button class="btn" onclick={async () => (passError = await answerApproval(approval.id, 'deny'))}>Reddet</button>
          <button class="btn" onclick={onopen}>Oku</button>
          <button class="btn main" onclick={async () => (passError = await answerApproval(approval.id, 'allow'))}>Onayla</button>
        {:else}
          <span class="native">Kararı {toolName(approval.tool)} penceresinde ver.</span>
          {#if askApp}<button class="btn" onclick={async () => (passError = await focusSession(approval.sessionId))}>{windowLabel(askApp)} ↗</button>{/if}
          <button class="btn" onclick={async () => (passError = await passToTool(approval.id))}>Kapat</button>
        {/if}
      </div>
    </section>
  {:else if scene.kind === 'approval' && approval}
    <section class="slot ask plain">
      <ApprovalCard request={approval} extra={ctx.approvals.length - 1} next={upcoming} {nav} onfile={onopen} onlater={foldable ? () => foldApproval(approval.id) : undefined} />
    </section>
  {:else if scene.kind === 'remote' && rv}
    <section class="slot">
      <Zody mood={rv.face === 'working' ? 'working' : rv.face === 'error' ? 'error' : 'attention'} size={64} body="var(--wa-16)" eyeColor="var(--st-remote)" />
      <span class="txt">
        <span class="eyebrow">Zody bilgisayarı kullanıyor{rv.tag ? ` · ${rv.tag}` : ''}</span>
        <span class="title" use:fadeText={rv.title}>{rv.title}</span>
        <span class="sub">{rv.detail} · Esc 1 sn ya da Ctrl+Alt+Z ile dur</span>
      </span>
      <span class="acts"><button class="btn main" onclick={() => void remoteStop()}>Durdur</button></span>
    </section>
  {:else if rows && zdots && rowsHead}
    <!-- R2 liste kipi (eskiz v2 A): küçük hero, altında her oturum kendi satırında kendi Dots'uyla. -->
    <section class="slot hero compact">
      <span class="me"><ZodyDots state={zdots.state} slot={zdots.slot} face={30} stack framed /></span>
      <span class="txt">
        <span class="hi" use:fadeText={rowsHead.title}>{rowsHead.title}</span>
        <span class="say">{rowsHead.say}</span>
      </span>
      <span class="clock">
        <span class="hm">{hhmm}</span>
        <span class="day">{day}</span>
      </span>
    </section>
  {:else if (scene.kind === 'working' || scene.kind === 'done') && lead}
    <section class="slot click">
      <!-- Sahnenin tamamı ayrıntıyı açar; düğmeler kendi işini yapar. -->
      <button class="cover" onclick={onopen} title="Ayrıntıyı aç" aria-label="{lead.project} ayrıntısını aç"></button>
      <!-- G3 bitti anı: tur yeni bittiyse yeşil çerçeve bir kez nabız atar (opacity), sonra durur. -->
      {#if scene.kind === 'done' && !scene.failed && now - lead.statusSince < FRESH_DONE_MS}
        {#key lead.statusSince}<i class="pulse once" aria-hidden="true"></i>{/key}
      {/if}
      {#if zdots}
        <span class="me"><ZodyDots state={zdots.state} slot={zdots.slot} face={44} stack framed /></span>
      {:else}
        <Crew who={characterOf(lead.tool)} mood={agentMood(lead.status, lead.asleep)} size={64} body="var(--wa-16)" eyeColor={scene.kind === 'working' ? 'var(--st-working)' : scene.failed ? 'var(--st-error)' : 'var(--st-done)'} />
      {/if}
      <span class="txt">
        {#if scene.kind === 'working'}
          <span class="eyebrow">{lead.status === 'running' ? (lead.holding ? 'Arka planda' : 'Çalışıyor') : 'Seni bekliyor'} · {since(lead.turnStartedAt ?? lead.statusSince, now)}</span>
          <span class="title" use:fadeText={lead.project}>{lead.project}</span>
          <span class="sub" use:fadeText={doing + lead.tool}>{doing}{doing ? ' · ' : ''}{toolName(lead.tool)}</span>
          {#if edits.length}
            <!-- Yeni satır aşağıdan kayarak gelir, eskisi solar; sayı değişince kısa bir rulo. Yalnız transform/opacity. -->
            <span class="edits">
              {#each edits as f, i (f.path)}
                <button class="ed once" class:old={i > 0} onclick={() => openEdit(f.step)} title="{f.path} · farkı göster">
                  <span class="en mono">{f.name}</span>
                  {#key `${f.added}-${f.removed}`}<span class="nums once"><span class="add">+{f.added}</span> <span class="del">−{f.removed}</span></span>{/key}
                </button>
              {/each}
            </span>
          {/if}
          {#if progress}
            <span class="prog" title="Yapılacaklar {progress.done}/{progress.total}"><i style:transform="scaleX({progress.done / progress.total})"></i></span>
          {/if}
        {:else}
          <span class="eyebrow">{scene.failed ? 'Hata' : 'Bitti'} · {since(lead.statusSince, now)}</span>
          <span class="title">{lead.project} {scene.failed ? 'hata verdi' : 'tamamlandı'}</span>
          <!-- G3: son adım yerine AI aracının son mesajının ilk iki satırı; yeni istem gelince sahne çalışıyora döner. -->
          <span class="sub" class:reply={!!reply} title={reply || undefined}>{(scene.failed && lead.step) || reply || (lead.turnFiles ? `${lead.turnFiles} dosya değişti` : toolName(lead.tool))}</span>
        {/if}
      </span>
      <span class="acts">
        {#if writable}<button class="btn" onclick={() => lead && onwrite?.(lead.id)}>Yaz</button>
        {:else if lead.canTask && scene.kind === 'done'}<button class="btn" onclick={note}>Görev ver</button>
        {:else if canNote}<button class="btn" onclick={note}>Not bırak</button>{/if}
      </span>
    </section>
  {:else if scene.kind === 'music' && ctx.music && !zdots}
    <!-- Zody/Saat temasında müzik sahnesi yok: Zody alanı kalır, müzik aşağıdaki şeride iner (Z4). -->
    {@const m = ctx.music}
    <section class="slot">
      <span class="art">{#if data.artUrl}<img src={data.artUrl} alt="" />{/if}</span>
      <span class="txt">
        <span class="eyebrow">{m.playing ? 'Çalıyor' : 'Duraklatıldı'}{m.app ? ` · ${m.app}` : ''}</span>
        <span class="title" use:fadeText={m.title}>{m.title}</span>
        <span class="sub" use:fadeText={m.artist}>{m.artist}</span>
      </span>
      <span class="acts">
        <button class="btn round" aria-label="Önceki" disabled={!m.canPrev} onclick={() => musicControl('prev')}><Px name="prev"><svg viewBox="0 0 24 24"><path d="M7 5v14M19 5L9 12l10 7z" /></svg></Px></button>
        <button class="btn round main" aria-label={m.playing ? 'Duraklat' : 'Oynat'} disabled={!m.canToggle} onclick={() => musicControl('toggle')}>
          {#if m.playing}<Px name="pause"><svg viewBox="0 0 24 24"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg></Px>{:else}<Px name="play"><svg viewBox="0 0 24 24"><path d="M7 4l13 8-13 8z" /></svg></Px>{/if}
        </button>
        <button class="btn round" aria-label="Sonraki" disabled={!m.canNext} onclick={() => musicControl('next')}><Px name="next"><svg viewBox="0 0 24 24"><path d="M17 5v14M5 5l10 7-10 7z" /></svg></Px></button>
      </span>
    </section>
  {:else if zdots}
    <!-- Z3 Zody alanı (eskiz "hero"): solda Dots'lu Zody, ortada selam ve tek cümle, sağda saat. Açılınca bir kez göz kırpar. -->
    <section class="slot hero">
      <span class="me"><ZodyDots state={zdots.state} slot={zdots.slot} face={44} stack framed greet /></span>
      <span class="txt">
        <span class="hi" use:fadeText={hello}>{hello}</span>
        <span class="say">{say}</span>
      </span>
      <span class="clock">
        <span class="hm">{hhmm}</span>
        <span class="day">{day}</span>
      </span>
    </section>
  {:else}
    <section class="slot">
      <span class="txt">
        <span class="big">{hhmm}</span>
        <span class="sub">{day}</span>
      </span>
      <Crew who="zody" mood={ctx.mood} tired={ctx.tired} size={56} body="var(--wa-16)" alive interactive />
    </section>
  {/if}

  <!-- Z3 kısa satırlar: gövdenin doğrudan çocukları, böylece adanın G4 kademesiyle tek tek belirirler. -->
  {#if rows}<div class="sec">Oturumlar <span>{lines.filter(l => l.dot).length}</span></div>{/if}
  {#each lines as l (l.key)}
    {#if l.dot}
      {@const ic = rowIcon(l.key)}
      <ZodyRow title={l.label} sub={l.text} meta={l.right} dot={l.dot} icon={ic.text} zody={ic.zody} hint="Ayrıntıyı aç" onclick={() => lineClick(l)} />
    {:else}
    <button class="ln" data-tone={l.tone} onclick={() => lineClick(l)} title={'session' in l.go ? 'Ayrıntıyı aç' : l.go.tab === 'todos' ? 'Yapılacaklar' : 'Ajanda'}>
      <i class="k" aria-hidden="true"></i>
      <b>{l.label}</b>
      <span class="lt">{l.text}</span>
      <span class="r">{l.right}</span>
    </button>
    {/if}
  {/each}

  <!-- R2 İşlerim şeridi: Zody'nin işleri (J1 doldurana kadar boş, çizilmez). -->
  {#if jobs.length}<JobsStrip {jobs} {onjob} />{/if}

  <!-- Z4 müzik şeridi: satırların altında, gövdenin doğrudan çocuğu (G4 kademesiyle en son belirir). -->
  {#if strip && ctx.music}
    <MusicStrip music={ctx.music} onopen={onmusic} />
  {/if}

  <div class="dock">
    {#each shownDock as d (d.id)}
      <button onclick={() => dockClick(d.id)} title={d.missed ? 'Bir onayın süresi doldu, araçta bekliyor' : undefined}>{#if d.missed}<i class="missed"></i>{/if}{d.label} <b>{d.value}</b></button>
    {/each}
    {#if quickOn}
      <span class="quick">
        <button class="qk" class:dim={!mailOn} onclick={() => quickGo('mail', mailOn)} title={mailOn ? 'Mail' : "Mail kapalı · Ayarlar'da aç"} aria-label="Mail">
          <Px name="mail"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="3.5" width="12" height="9" rx="2" /><path d="M2.6 4.6 8 8.8l5.4-4.2" /></svg></Px>
          {#if mailBadge > 0}<b>{mailBadge > 99 ? '99+' : mailBadge}</b>{/if}
        </button>
        <button class="qk" class:dim={!githubOn} onclick={() => quickGo('github', githubOn)} title={githubOn ? 'GitHub' : 'GitHub kapalı · Ayarlar › Mesaj ve mail › GitHub'} aria-label="GitHub">
          <svg viewBox="0 0 16 16" aria-hidden="true"><path class="fill" d="M8 1.3a6.7 6.7 0 0 0-2.1 13c.3 0 .5-.2.5-.4v-1.3c-1.9.4-2.3-.8-2.3-.8-.3-.8-.7-1-.7-1-.6-.4 0-.4 0-.4.7 0 1 .7 1 .7.6 1 1.6.7 2 .6 0-.4.2-.7.4-.9-1.5-.2-3-.7-3-3.3 0-.7.2-1.3.7-1.8-.1-.2-.3-.9.1-1.8 0 0 .6-.2 1.8.7a6.2 6.2 0 0 1 3.3 0c1.3-.9 1.8-.7 1.8-.7.4.9.2 1.6.1 1.8.4.5.7 1.1.7 1.8 0 2.6-1.6 3.1-3 3.3.2.2.4.6.4 1.2v1.8c0 .2.2.5.5.4A6.7 6.7 0 0 0 8 1.3Z" /></svg>
          {#if githubBadge > 0}<b>{githubBadge > 99 ? '99+' : githubBadge}</b>{/if}
        </button>
      </span>
    {/if}
  </div>
</div>

<style>
  .body {
    /* --bar-h: üst çubuk (+ Sekmeler karşılamasında alttaki sabitlenenler satırı; Island.svelte barFor). */
    height: calc(100% - var(--bar-h, 36px));
    padding: 0 26px 8px;
    display: flex;
    flex-direction: column;
  }
  /* Sahne: kutu yok, ayırma boşlukla. Renk alanı adanın altında (ColorField). */
  .slot {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    gap: 18px;
    text-align: left;
  }
  .slot.ask {
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 4px;
  }
  .slot.plain {
    display: block;
    padding-top: 2px;
  }
  .click {
    position: relative;
  }
  .edits {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin-top: 5px;
    pointer-events: auto;
    position: relative;
  }
  .ed {
    display: flex;
    gap: 8px;
    align-items: baseline;
    max-width: 100%;
    font-size: var(--fs-11);
    color: var(--text-2);
    text-align: left;
    animation: edit-in var(--t-base) var(--ease) backwards;
    transition: opacity var(--t-base) var(--ease);
  }
  .ed.old {
    opacity: 0.5;
  }
  .ed:hover {
    color: var(--text);
    opacity: 1;
  }
  .en {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nums {
    flex: none;
    display: inline-block;
    animation: z-roll var(--t-fast) var(--ease) both;
  }
  .add {
    color: var(--green);
  }
  .del {
    color: var(--red);
  }
  @keyframes edit-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  .sub.reply {
    white-space: normal;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.32;
  }
  .pulse {
    position: absolute;
    inset: -6px -8px;
    border: 1.5px solid var(--st-done);
    border-radius: 16px;
    opacity: 0;
    pointer-events: none;
    animation: done-pulse 900ms var(--ease) 1 both;
  }
  @keyframes done-pulse {
    35% {
      opacity: 0.85;
    }
    to {
      opacity: 0;
    }
  }
  .cover {
    position: absolute;
    inset: 0;
  }
  .click .txt {
    pointer-events: none;
  }
  .click .acts {
    position: relative;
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title {
    margin: 2px 0 0;
    font-size: 19px;
    font-weight: 650;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title.two {
    font-size: var(--fs-xl);
    white-space: normal;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .title small {
    font-weight: 400;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .sub {
    margin-top: 3px;
    font-size: var(--fs-13);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .big {
    font-size: 40px;
    font-weight: 600;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .prog {
    margin-top: 8px;
    width: 140px;
    height: 3px;
    border-radius: 3px;
    background: var(--wa-12);
    overflow: hidden;
  }
  .prog i {
    display: block;
    height: 100%;
    background: var(--text);
    transform-origin: left;
    transition: transform var(--t-base) var(--ease);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .who small {
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .acts {
    flex: none;
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: flex-end;
  }
  .ask .acts {
    margin-top: 8px;
  }
  /* Tek beyaz vurgu: ana düğme. Diğer düğmeler renksiz. */
  .btn {
    height: 30px;
    padding: 0 14px;
    border-radius: 10px;
    font-weight: 600;
    font-size: var(--fs-12-5);
    color: var(--text);
    background: var(--wa-8);
  }
  .btn:hover:not(:disabled) {
    background: var(--wa-14);
  }
  .btn.main {
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .btn.main:hover:not(:disabled) {
    background: var(--primary-bg-hover);
  }
  .btn:disabled {
    opacity: 0.35;
  }
  .btn.round {
    width: 34px;
    padding: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
  }
  .btn.round.main {
    width: 40px;
    height: 40px;
  }
  .btn svg {
    width: 13px;
    height: 13px;
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .art {
    flex: none;
    width: 76px;
    height: 76px;
    border-radius: 16px;
    overflow: hidden;
    background: var(--cover-fallback);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .fold {
    flex: none;
    margin-left: auto;
    padding: 1px 9px;
    border-radius: 999px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .queue + .fold {
    margin-left: 0;
  }
  .fold:hover {
    color: var(--text);
  }
  .queue {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    flex: none;
    color: var(--text-2);
    font-size: var(--fs-11);
    font-variant-numeric: tabular-nums;
  }
  .qb {
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: var(--wa-8);
    color: var(--text);
  }
  .err {
    margin: 0;
    color: var(--red);
    font-size: var(--fs-12);
  }
  .native {
    flex: 1;
    min-width: 0;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  /* Z3 Zody alanı. Noktalar biraz büyük (eskiz: 6.5 px); renk yalnız noktalarda, yazılar sade. */
  .me {
    flex: none;
    width: 64px;
    display: flex;
    justify-content: center;
    --dot-size: 6.5px;
    --dot-gap: 5px;
  }
  .hero {
    gap: 16px;
  }
  /* R2 liste kipi: hero küçülür (HERO_COMPACT_SAVE), noktalar ve yazı biraz ufalır. */
  .hero.compact {
    gap: 12px;
  }
  .compact .me {
    width: 48px;
    --dot-size: 4.5px;
    --dot-gap: 3.5px;
  }
  .compact .hi {
    font-size: 15px;
    text-overflow: ellipsis;
  }
  .compact .say {
    margin-top: 2px;
    font-size: var(--fs-12);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .compact .hm {
    font-size: 20px;
  }
  .compact .day {
    margin-top: 3px;
  }
  .sec {
    flex: none;
    height: 18px;
    margin-bottom: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .sec span {
    font-weight: 600;
    letter-spacing: 0;
    color: var(--text-2);
  }
  .hi {
    font-size: 19px;
    font-weight: 650;
    letter-spacing: -0.01em;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
  }
  .say {
    margin-top: 4px;
    font-size: var(--fs-13);
    line-height: 1.4;
    color: var(--text-2);
  }
  .clock {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }
  .hm {
    font-size: 28px;
    font-weight: 600;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .day {
    margin-top: 5px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  /* Kısa satırlar: tek ince cam şerit, solda durum noktası. Üzerine gelince yalnız zemin aydınlanır. */
  .ln {
    flex: none;
    height: 26px;
    margin-bottom: 4px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    border-radius: var(--r-m);
    background: var(--wa-5);
    font-size: var(--fs-12);
    text-align: left;
    color: var(--text-2);
    --c: var(--text-3);
  }
  .ln:hover {
    background: var(--wa-10);
  }
  .ln[data-tone='wait'] {
    --c: var(--st-approval);
  }
  .ln[data-tone='work'] {
    --c: var(--st-working);
  }
  .ln[data-tone='done'] {
    --c: var(--st-done);
  }
  .ln[data-tone='error'] {
    --c: var(--st-error);
  }
  .ln[data-tone='plan'] {
    --c: var(--accent);
  }
  .k {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
  }
  .ln b {
    flex: none;
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
    color: var(--text);
  }
  .lt {
    min-width: 0;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ln .r {
    flex: none;
    font-size: var(--fs-11);
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
  }
  /* Renksiz alt satır: sahnede olmayanların özeti. */
  .dock {
    flex: none;
    height: 20px;
    display: flex;
    gap: 16px;
    font-size: var(--fs-12);
    color: var(--text-3);
    min-width: 0;
  }
  .dock button {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 200px;
  }
  .dock button:hover {
    color: var(--text-2);
  }
  .dock b {
    color: var(--text-2);
    font-weight: 600;
  }
  /* Hızlı erişim: alt satırın sağında iki küçük simge; renk yok, üzerine gelince yalnız zemin (geçişsiz). */
  .quick {
    margin-left: auto;
    flex: none;
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .dock .qk {
    height: 22px;
    min-width: 26px;
    margin-top: -2px;
    padding: 0 6px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    color: var(--text-2);
    background: var(--wa-6);
    max-width: none;
  }
  .dock .qk:hover {
    color: var(--text);
    background: var(--wa-12);
  }
  .qk.dim {
    opacity: 0.7;
  }
  .qk svg {
    width: 14px;
    height: 14px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linejoin: round;
  }
  .qk svg .fill {
    fill: currentColor;
    stroke: none;
  }
  .qk b {
    font-size: var(--fs-11);
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  /* G1: süresi dolan onay; durağan nokta, animasyonsuz. */
  .missed {
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 5px;
    border-radius: 50%;
    background: var(--working);
    vertical-align: 1px;
  }
</style>
