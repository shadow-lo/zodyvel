<script lang="ts">
  // Kurulum listesi: Kokpit, Sekmeler ve Piksel temalarında ilk açılış (md/karsilama-liste-devir.md §1, design/karsilama-calisma-alani.html sahne 2). K5'in
  // altı adımlı doğrusal turunun yerine tek ekranda dört satır: Adın · Ajanlarını bağla · Bir onay dene · Ada
  // nasıl açılsın. Sıra serbest, satır yerinde açılır, aynı anda tek satır açık. Solda Zody ve ilerleme halkası.
  // "Sonra bitiririm" (ya da Esc) listeyi kapatır; kalan satır varsa hapta mor nokta bekler (setupPending), göz
  // atmada "Kuruluma devam et" listeyi yeniden açar. Fare kayınca kapanmaz (greeter turu tutar).
  // Güven kuralları K5 ile aynı: ajan dosyalarına önizleme gösterilip "Seçtiklerimi bağla" denmeden hiçbir şey
  // yazılmaz (Ayarlar → Bağlantılar'ın connections_prepare/apply yolu). Deneme onayı sahtedir: komut çalışmaz,
  // answerApproval çağrılmaz, Gelenler'e ve denetim kaydına girmez.
  // Hareket yalnız satır açılınca bir kez (opacity/transform); boşta hiçbir şey kıpırdamaz.
  import { onMount } from 'svelte';
  import { Mascot } from '../../mascot';
  import { call, callOrThrow } from '../../lib/ipc';
  import { agentsTitle, markSetup, SETUP_ROWS, setupState } from '../../lib/peek';
  import { data, saveSettings, startTyping, stopTyping } from '../../lib/store.svelte';
  import { PIXEL_TONES, pixelToneById } from '../../lib/pixel';
  import { LAYOUTS, THEMES, layoutById, themeOf } from '../../lib/theme';
  import type { Inspection, Layout, Settings, SetupPreview, SetupRow, ZodyMood } from '../../lib/types';

  let { onclose }: { onclose: () => void } = $props();

  const NAMES = { claude: 'Claude Code', codex: 'Codex' } as const;
  const BADGE = { claude: 'CC', codex: 'CX' } as const;

  // Ajanlar: Ayarlar → Bağlantılar'ın denetimi. Kurulu olan "Bağlı"; ayar klasörü olan seçilebilir.
  let found = $state<Inspection[] | null>(null);
  let picked = $state<Record<string, boolean>>({});
  const seen = $derived((found ?? []).filter(i => i.exists || i.installed).length);
  const linked = $derived((found ?? []).some(i => i.installed));
  const chosen = $derived((found ?? []).filter(i => picked[i.provider] && !i.installed && i.hookReady));

  const island = $derived(data.settings.island);
  const theme = $derived(themeOf(data.settings.appearance.layout));
  const setup = $derived(setupState({ rows: island.setup, name: data.settings.appearance.name, linked }));
  let open = $state<SetupRow | null>(setupState({ rows: data.settings.island.setup, name: data.settings.appearance.name, linked: false }).first);

  let name = $state(data.settings.appearance.name);
  let previews = $state<SetupPreview[]>([]);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let wrote = $state<string | null>(null);
  let answer = $state<'allow' | 'deny' | null>(null);
  const keys = $derived(data.settings.shortcuts);

  async function save(change: (s: Settings) => void) {
    const next = structuredClone($state.snapshot(data.settings)) as Settings;
    change(next);
    await saveSettings(next);
  }

  /** Satır bitti: kaydedilir, sıradaki bitmemiş satır açılır. */
  async function finish(row: SetupRow, change?: (s: Settings) => void) {
    await save(s => {
      change?.(s);
      s.island.setup = markSetup(s.island.setup, row);
    });
    open = SETUP_ROWS.find(r => r !== row && !setup.done[r]) ?? null;
  }

  onMount(() => {
    // Ada odak almaz: liste açılınca klavyeyi ister (ad kutusu, denemedeki Enter ve Esc), kapanınca geri verir.
    startTyping();
    void (async () => {
      await scan();
      // Liste açıldı: bitmeden kapanırsa hapta mor nokta kalsın. Zaten yapılmış satırlar (ad yazılı, ajan bağlı)
      // kayda da geçer: hap noktası ajan denetimi yapmadan kayda bakar.
      const already = SETUP_ROWS.filter(r => setup.done[r] && !island.setup.includes(r));
      const pending = !setup.complete && !island.setupPending;
      if (already.length || pending)
        await save(s => {
          for (const r of already) s.island.setup = markSetup(s.island.setup, r);
          if (pending) s.island.setupPending = true;
        });
    })();
    return stopTyping;
  });

  async function scan() {
    const list = (await call<Inspection[]>('connections_inspect')) ?? [];
    found = list;
    for (const i of list) picked[i.provider] = i.exists && !i.installed && i.hookReady;
    void prepare();
  }

  /** Seçilenlerin ayar dosyalarına ne yazılacağı (yalnız önizleme; yazmaz). */
  async function prepare() {
    error = null;
    previews = [];
    if (!chosen.length) return;
    busy = true;
    try {
      const next: SetupPreview[] = [];
      for (const i of chosen) {
        next.push(
          await callOrThrow<SetupPreview>('connections_prepare', {
            provider: i.provider,
            action: 'install',
            mode: 'interactive',
            removeLegacy: i.legacy > 0,
          }),
        );
      }
      previews = next;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function link() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      for (const p of previews) await callOrThrow<Inspection[]>('connections_apply', { id: p.id });
      wrote = previews.some(p => p.provider === 'codex')
        ? "Yazıldı. Codex'te /hooks ile yeni kayıtları güvenilir olarak işaretlemeyi unutma."
        : 'Yazıldı. Claude Code değişikliği kendiliğinden görür.';
      previews = [];
      found = (await call<Inspection[]>('connections_inspect')) ?? found;
      await finish('agents');
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function pick(provider: string, on: boolean) {
    picked[provider] = on;
    void prepare();
  }

  let answerTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(answerTimer));
  function practice(choice: 'allow' | 'deny') {
    if (answer) return;
    answer = choice;
    // Sonuç bir an görünür, sonra sıradaki bitmemiş satır açılır (tek seferlik).
    answerTimer = setTimeout(() => void finish('practice'), 1200);
  }

  function toggle(row: SetupRow) {
    error = null;
    open = open === row ? null : row;
  }

  function onkeydown(e: KeyboardEvent) {
    if (open === 'practice' && !answer) {
      if (e.key === 'Enter') {
        e.preventDefault();
        practice('allow');
        return;
      }
      if (e.key === 'Escape') {
        practice('deny');
        return;
      }
    }
    // Esc listeyi küçültür (Sonra bitiririm ile aynı); kalan satır hapta mor nokta olarak bekler.
    if (e.key === 'Escape' && !(e.target instanceof HTMLInputElement)) onclose();
  }

  const look = $derived.by((): { mood: ZodyMood; eye: string } => {
    if (setup.complete) return { mood: 'done', eye: 'var(--st-done)' };
    if (open === 'agents') return { mood: 'working', eye: 'var(--st-working)' };
    if (open === 'practice') return { mood: answer ? 'done' : 'attention', eye: answer ? 'var(--st-done)' : 'var(--st-approval)' };
    return { mood: 'idle', eye: 'var(--text)' };
  });

  const RING = 2 * Math.PI * 50;
  const nameNow = $derived(data.settings.appearance.name.trim());

  const sub = $derived.by((): Record<SetupRow, string> => ({
    name: nameNow || 'Selam ekranında kullanırım, boş da kalabilir',
    agents:
      found === null
        ? 'Bilgisayarına bakıyorum…'
        : linked
          ? `Bağlı: ${found.filter(i => i.installed).map(i => NAMES[i.provider]).join(', ')}`
          : seen
            ? `${seen} ajan bulundu · ${found.filter(i => i.exists).map(i => NAMES[i.provider]).join(', ')}`
            : 'Henüz ajan bulunamadı',
    practice: 'Sahte istek · hiçbir şey çalışmaz',
    reveal: `${island.reveal === 'click' ? 'Tıklayınca' : 'Üzerine gelince'} · ${layoutById(data.settings.appearance.layout).name}`,
  }));
  const TITLE: Record<SetupRow, string> = {
    name: 'Sana nasıl seslenelim?',
    agents: 'Ajanlarını bağla',
    practice: 'Bir onay dene',
    reveal: 'Ada nasıl açılsın?',
  };

  const focus = (node: HTMLElement) => node.focus();
</script>

<svelte:window {onkeydown} />

<div class="setup">
  <aside class="side">
    <div class="ring">
      <svg class="r" width="112" height="112" aria-hidden="true">
        <circle cx="56" cy="56" r="50" fill="none" stroke="var(--line-strong)" stroke-width="3" />
        {#if setup.count}<circle class="arc" cx="56" cy="56" r="50" fill="none" stroke="var(--accent)" stroke-width="3" stroke-linecap="round" stroke-dasharray="{(RING * setup.count) / SETUP_ROWS.length} {RING}" />{/if}
      </svg>
      <!-- Ajan satırı açıkken canlı değil: çalışma gözlerinin sonsuz taraması boşta dönmesin. -->
      <Mascot who="zody" mood={look.mood} size={64} alive={look.mood !== 'working'} body="var(--line-strong)" eyeColor={look.eye} />
    </div>
    <small class="kick">Kurulum · {setup.count} / {SETUP_ROWS.length}</small>
    <b class="hi">{setup.complete ? 'Hazırsın' : 'Hoş geldin'}{nameNow ? `, ${nameNow}` : ''}.</b>
    <p>{setup.complete ? 'Ajanların çalışınca, onay isteyince ya da işi bitirince sana ilk ben söylerim.' : 'Dört küçük adım. İstediğin sırayla yap; ikisi bitince ada işe yarar.'}</p>
    <div class="later">
      {#if setup.complete}
        <button class="white" onclick={onclose}>Başla</button>
      {:else}
        <small>{theme.home === 'cockpit' ? 'Yarıda bırakabilirsin: kalan adım hapta mor bir nokta olarak bekler.' : 'Yarıda bırakabilirsin: Ayarlar › Ada › "Turu yeniden göster" listeyi geri açar.'}</small>
        <button class="ghost" onclick={onclose}>Sonra bitiririm</button>
      {/if}
    </div>
  </aside>

  <div class="list">
    {#each SETUP_ROWS as row (row)}
      <div class="row" class:done={setup.done[row]} class:open={open === row}>
        <button class="hd" aria-expanded={open === row} onclick={() => toggle(row)}>
          <span class="ck" aria-hidden="true"></span>
          <span class="t"><b>{TITLE[row]}</b><small>{sub[row]}</small></span>
          <span class="st">{setup.done[row] ? 'tamam' : open === row ? '' : '›'}</span>
        </button>
        {#if open === row}
          <div class="bd">
            {#if row === 'name'}
              <div class="acts">
                <input
                  class="inp"
                  maxlength="24"
                  placeholder="Adın"
                  aria-label="Adın"
                  bind:value={name}
                  use:focus
                  onfocus={startTyping}
                  onkeydown={e => {
                    if (e.key === 'Enter') void finish('name', s => (s.appearance.name = name.trim()));
                  }}
                />
                <button class="white" onclick={() => void finish('name', s => (s.appearance.name = name.trim()))}>Kaydet</button>
              </div>
            {:else if row === 'agents'}
              {#if found === null}
                <p class="note">Bilgisayarına bakıyorum…</p>
              {:else}
                <p class="note">{agentsTitle(seen)} {seen ? 'Hangilerini izleyeyim?' : "Claude Code ya da Codex kurunca Ayarlar › Bağlantılar'dan bağlarsın."}</p>
                <div class="agents">
                  {#each found as i (i.provider)}
                    {@const on = i.exists || i.installed}
                    <label class="ag" class:off={!on || i.installed || !i.hookReady}>
                      <span class="lg">{BADGE[i.provider]}</span>
                      <span class="nm"><b>{NAMES[i.provider]}</b><small>{i.installed ? 'Zaten bağlı' : !on ? 'Kurulu görünmüyor' : !i.hookReady ? 'Köprü hazır değil; uygulamayı yeniden başlat' : i.path}</small></span>
                      <input type="checkbox" checked={i.installed || !!picked[i.provider]} disabled={!on || i.installed || !i.hookReady} onchange={e => pick(i.provider, e.currentTarget.checked)} />
                    </label>
                  {/each}
                </div>
                {#each previews as p (p.id)}
                  <div class="diff">
                    <div class="f"><span>{p.path} · yazılacak</span><span>{NAMES[p.provider]}</span></div>
                    {#each p.changes as c, k (k)}<div class="a">{c}</div>{/each}
                  </div>
                {/each}
                <div class="acts">
                  {#if previews.length}
                    <button class="white" disabled={busy} onclick={() => void link()}>Seçtiklerimi bağla</button>
                  {/if}
                  <button class="ghost" disabled={busy} onclick={() => void finish('agents')}>{linked || !seen ? 'Tamam' : 'Bağlamadan geç'}</button>
                  <small>Başka satıra dokunulmaz · Ayarlar › Bağlantılar'dan geri alınır</small>
                </div>
              {/if}
            {:else if row === 'practice'}
              <div class="practice" class:answered={answer}>
                <div class="pt">Claude komut çalıştırmak istiyor <span class="tag">DENEME</span></div>
                <code class="c">$ pnpm test</code>
                {#if answer}
                  <p class="res once">{answer === 'allow' ? 'İzin verdin. Gerçekte komut şimdi çalışırdı.' : 'Reddettin. Gerçekte ajan başka yol arardı.'}</p>
                {:else}
                  <div class="acts">
                    <button class="warn" onclick={() => practice('allow')}>İzin ver <kbd>Enter</kbd></button>
                    <button class="ghost" onclick={() => practice('deny')}>Reddet <kbd>Esc</kbd></button>
                  </div>
                {/if}
              </div>
              <p class="note">
                Gerçek istekte ada sararır ve sen karar verene kadar kapanmaz.{keys.approve ? ` ${keys.approve} izin verir` : ''}{keys.deny ? `, ${keys.deny} reddeder` : ''}{keys.approve || keys.deny ? '.' : ''}
              </p>
            {:else}
              <div class="seg" role="radiogroup" aria-label="Açılış">
                <button role="radio" aria-checked={island.reveal === 'hover'} class:on={island.reveal === 'hover'} onclick={() => void save(s => (s.island.reveal = 'hover'))}>
                  <b>Üzerine gelince</b><small>{theme.groups === 'flat' ? 'Panel açılır, tekerlek sekme değiştirir' : 'Göz atma açılır, tıklayınca tam alan'}</small>
                </button>
                <button role="radio" aria-checked={island.reveal === 'click'} class:on={island.reveal === 'click'} onclick={() => void save(s => (s.island.reveal = 'click'))}>
                  <b>Tıklayınca</b><small>Üzerine gelince yalnız Zody çıkar</small>
                </button>
              </div>
              <div class="themes" role="radiogroup" aria-label="Tema">
                <span class="lbl">Tema</span>
                {#each LAYOUTS as l (l.id)}
                  <button class="th" class:on={data.settings.appearance.layout === l.id} title={l.note} onclick={() => void save(s => (s.appearance.layout = l.id as Layout))}>
                    <b>{l.name}</b>
                  </button>
                {/each}
              </div>
              <div class="acts">
                <span class="sws">
                  {#if themeOf(data.settings.appearance.layout).tone}
                    {#each PIXEL_TONES as t (t.id)}
                      <button class="sw" class:on={pixelToneById(data.settings.appearance.pixelTone).id === t.id} style:--c={t.accent} title={t.name} aria-label={t.name} onclick={() => void save(s => (s.appearance.pixelTone = t.id))}></button>
                    {/each}
                  {:else}
                  {#each THEMES as t (t.id)}
                    <button class="sw" class:on={data.settings.appearance.theme === t.id} style:--c={t.accent} title={t.name} aria-label={t.name} onclick={() => void save(s => (s.appearance.theme = t.id))}></button>
                  {/each}
                  {/if}
                </span>
                <span class="sp"></span>
                <button class="white" onclick={() => void finish('reveal')}>Tamam</button>
              </div>
            {/if}
            {#if error}<p class="err">{error}</p>{/if}
            {#if wrote && row === 'agents'}<p class="note">{wrote}</p>{/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .setup {
    width: 100%;
    height: 100%;
    display: grid;
    grid-template-columns: 196px minmax(0, 1fr);
  }
  .side {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 22px 18px 16px 22px;
  }
  .side::after {
    content: '';
    position: absolute;
    right: 0;
    top: 22px;
    bottom: 22px;
    width: 1px;
    background: var(--line);
  }
  .ring {
    position: relative;
    width: 112px;
    height: 112px;
    display: grid;
    place-items: center;
    margin-bottom: 4px;
  }
  .ring .r {
    position: absolute;
    inset: 0;
    transform: rotate(-90deg);
  }
  .kick {
    font-size: var(--fs-11);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .hi {
    font-size: 19px;
    font-weight: 650;
    line-height: 1.2;
    letter-spacing: -0.01em;
  }
  .side p {
    margin: 0;
    font-size: var(--fs-12);
    line-height: 1.5;
    color: var(--text-2);
  }
  .later {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .later small {
    font-size: var(--fs-11);
    line-height: 1.45;
    color: var(--text-3);
  }
  .list {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 16px 18px 14px 16px;
    overflow: auto;
    scrollbar-width: thin;
  }
  .row {
    flex: none;
    border-radius: 13px;
    border: 1px solid var(--line);
    background: var(--wa-3);
  }
  .row.open {
    border-color: var(--line-strong);
    background: var(--wa-5);
  }
  .hd {
    width: 100%;
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    text-align: left;
  }
  .ck {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 1.5px solid var(--line-strong);
    display: grid;
    place-items: center;
  }
  .row.done .ck {
    background: var(--st-done);
    border-color: transparent;
  }
  .row.done .ck::after {
    content: '';
    width: 8px;
    height: 4px;
    border: 2px solid #062;
    border-top: 0;
    border-right: 0;
    transform: rotate(-45deg) translate(1px, -1px);
  }
  .t {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .t b {
    font-size: var(--fs-13);
    font-weight: 600;
  }
  .t small,
  .st {
    font-size: var(--fs-11);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bd {
    padding: 0 12px 12px 44px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .note {
    margin: 0;
    font-size: var(--fs-11-5, 11.5px);
    line-height: 1.45;
    color: var(--text-3);
  }
  .err {
    margin: 0;
    font-size: var(--fs-12);
    color: var(--st-error);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .acts small {
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .sp {
    flex: 1;
  }
  .inp {
    width: 220px;
    height: 30px;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid var(--line-strong);
    background: var(--wa-4);
    color: var(--text);
    font-size: var(--fs-13);
  }
  .inp:focus {
    outline: none;
    border-color: var(--accent);
  }
  .agents {
    display: grid;
    gap: 5px;
  }
  .ag {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 10px;
    background: var(--wa-4);
    cursor: pointer;
  }
  .ag.off {
    cursor: default;
  }
  .ag .lg {
    width: 30px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: var(--wa-7);
    font-size: 10px;
    font-weight: 700;
  }
  .ag .nm {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .ag b {
    font-size: var(--fs-12-5);
  }
  .ag small {
    font-size: var(--fs-11);
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ag input {
    accent-color: var(--accent);
  }
  .diff {
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--ka-35);
    padding: 6px 10px;
    font-size: var(--fs-11);
  }
  .diff .f {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    color: var(--text-3);
    margin-bottom: 3px;
  }
  .diff .f span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .diff .a {
    color: var(--st-done);
    font-family: var(--mono, ui-monospace, monospace);
    line-height: 1.5;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .diff .a::before {
    content: '+ ';
  }
  .practice {
    padding: 9px 12px 11px;
    border-radius: 12px;
    border: 1px solid color-mix(in srgb, var(--st-approval) 45%, transparent);
    background: color-mix(in srgb, var(--st-approval) 10%, var(--ka-40));
  }
  .pt {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--fs-12-5);
    font-weight: 600;
  }
  .tag {
    font-size: 9.5px;
    letter-spacing: 0.06em;
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--wa-10);
    color: var(--text-2);
  }
  .c {
    display: block;
    margin: 5px 0 8px;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .res {
    margin: 0;
    font-size: var(--fs-12-5);
  }
  kbd {
    margin-left: 4px;
    font-size: 10px;
    opacity: 0.7;
  }
  .seg {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .seg button,
  .th {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 7px 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--wa-3);
    text-align: left;
  }
  .seg button.on,
  .th.on {
    border-color: var(--accent);
  }
  .seg b,
  .th b {
    font-size: var(--fs-12-5);
  }
  .seg small {
    font-size: var(--fs-11);
    color: var(--text-3);
    line-height: 1.35;
  }
  .themes {
    display: grid;
    grid-template-columns: auto repeat(5, 1fr);
    align-items: center;
    gap: 6px;
  }
  .lbl {
    font-size: var(--fs-11);
    color: var(--text-3);
    padding-right: 4px;
  }
  .th {
    align-items: center;
    padding: 5px 4px;
  }
  .sws {
    display: flex;
    gap: 8px;
  }
  .sw {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--c);
    box-shadow: inset 0 0 0 1px var(--wa-15);
  }
  .sw.on {
    box-shadow:
      0 0 0 2px var(--island, #000),
      0 0 0 3.5px var(--c);
  }
  .white,
  .ghost,
  .warn {
    height: 28px;
    padding: 0 12px;
    border-radius: 9px;
    font-size: var(--fs-12);
    font-weight: 600;
    white-space: nowrap;
  }
  .white {
    background: var(--text);
    color: var(--on-bright);
  }
  .white:hover {
    opacity: 0.9;
  }
  .warn {
    background: var(--st-approval);
    color: var(--on-amber);
  }
  .ghost {
    color: var(--text-2);
  }
  .later .ghost {
    padding: 0;
  }
  .ghost:hover {
    color: var(--text);
  }
  .white:disabled,
  .ghost:disabled {
    opacity: 0.5;
  }
  @media (prefers-reduced-motion: no-preference) {
    /* Satır açılınca gövde bir kez belirir; halka renksiz değişir (yalnız transform/opacity kuralı). Boşta hiçbir şey kıpırdamaz. */
    .bd {
      animation: in var(--t-base, 220ms) var(--ease) both;
    }
    .res {
      animation: z-fade var(--t-base, 220ms) var(--ease) both;
    }
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
