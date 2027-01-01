<script lang="ts">
  // Profiller: ada, widget, çentik, Dock, Başlat ve çember görünümü birlikte saklanır; karta basınca geçilir. Üstte açık
  // profilin büyük önizlemesi, altta kartlar ve hazır profiller. Çizimler durağandır (profiles/Screen.svelte).
  import { onDestroy, onMount, tick } from 'svelte';
  import { call, on } from '../../lib/ipc';
  import { data } from '../../lib/store.svelte';
  import { copyName, freshName, MAX_NAME, MAX_PROFILES, PRESETS, uniqueName, withPreset, type Look, type Profile } from '../../profiles/model';
  import Screen from '../../profiles/Screen.svelte';
  import Icon from '../Icon.svelte';
  import NewProfile from '../NewProfile.svelte';
  import { add, forget, here, list, problem, remove, removed, rename, restore, use } from '../profiles.svelte';
  import { go } from '../state.svelte';

  type DockState = { prefs: Look['dock'] };
  /** Dock'un canlı kaydı; gelene kadar profilin kopyası çizilir. */
  let dock = $state.raw<Look['dock']>(null);
  onMount(() => {
    void call<DockState>('dock_get').then(s => s && (dock = s.prefs));
    return on<DockState>('dock://state', s => (dock = s.prefs));
  });
  onDestroy(forget);

  const open = $derived(here());
  /** Açık profil canlı ayardan çizilir: başka sayfada ya da masaüstünde yapılan değişiklik hemen görünür. */
  const live = $derived<Look>({ settings: data.settings, dock: dock ?? open?.dock });
  const lookOf = (p: Profile): Look => (p.id === open?.id ? live : p);
  const full = $derived(list().length >= MAX_PROFILES);

  let creating = $state(false);
  let what = $state(false);
  let menu = $state<number | null>(null);
  let naming = $state<number | null>(null);
  let draft = $state('');
  let root: HTMLElement | undefined = $state();

  async function startNaming(p: Profile): Promise<void> {
    menu = null;
    naming = p.id;
    draft = p.name;
    await tick();
    root?.querySelector<HTMLInputElement>('input.name')?.select();
  }
  function saveName(): void {
    const id = naming;
    naming = null;
    if (id !== null && draft.trim()) void rename(id, draft);
  }
  function copy(p: Profile): void {
    menu = null;
    void add(copyName(p.name, list()), { copy: p.id });
  }
  function erase(p: Profile): void {
    menu = null;
    void remove(p);
  }

  async function toggleMenu(id: number): Promise<void> {
    menu = menu === id ? null : id;
    await tick();
    root?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }
  function menuKeys(e: KeyboardEvent & { currentTarget: HTMLElement }, id: number): void {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (e.key === 'Escape') {
      menu = null;
      root?.querySelector<HTMLElement>(`[data-more="${id}"]`)?.focus();
    } else if (step) {
      e.preventDefault();
      const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
      all[(all.indexOf(document.activeElement as HTMLButtonElement) + step + all.length) % all.length]?.focus();
    }
  }
</script>

<svelte:window onclick={e => menu !== null && !(e.target as Element).closest('[data-more], .menu') && (menu = null)} />

<div bind:this={root}>
  {#if open}
    <section class="group hero">
      <Screen look={live} />
      <div class="about">
        <h2>{open.name}</h2>
        <p>Şu an açık. Değişikliklerin buraya kaydedilir.</p>
        <div class="btns">
          <button type="button" class="btn" onclick={() => go('ekran')}>Düzenle</button>
          <button type="button" class="btn" disabled={full} onclick={() => copy(open)}>Kopyasını oluştur</button>
        </div>
      </div>
    </section>
  {/if}
  {#if problem()}<p class="err" role="alert">{problem()}</p>{/if}

  <section class="part" data-row="profil.profillerim">
    <h2 class="group-h">Profillerim</h2>
    <div class="cards">
      {#each list() as p (p.id)}
        {@const on = p.id === open?.id}
        <div class="card" class:on class:raised={menu === p.id}>
          {#if naming === p.id}
            <div class="in">
              <Screen look={lookOf(p)} />
              <input
                class="name"
                maxlength={MAX_NAME}
                aria-label="Profil adı"
                bind:value={draft}
                onblur={saveName}
                onkeydown={e => {
                  if (e.key === 'Enter') saveName();
                  else if (e.key === 'Escape') naming = null;
                }}
              />
            </div>
          {:else}
            <button type="button" class="in" aria-pressed={on} onclick={() => !on && use(p.id)}>
              <Screen look={lookOf(p)} />
              <span class="nm">{#if on}<Icon name="check" size={15} />{/if}<span>{p.name}</span></span>
            </button>
            <button type="button" class="more" data-more={p.id} aria-label="{p.name}: seçenekler" aria-haspopup="menu" aria-expanded={menu === p.id} onclick={() => toggleMenu(p.id)}><Icon name="more" size={18} /></button>
          {/if}
          {#if menu === p.id}
            <div class="menu" role="menu" tabindex="-1" aria-label={p.name} onkeydown={e => menuKeys(e, p.id)}>
              <button type="button" role="menuitem" onclick={() => startNaming(p)}>Adını değiştir</button>
              <button type="button" role="menuitem" disabled={full} onclick={() => copy(p)}>Kopyasını oluştur</button>
              <button type="button" role="menuitem" class="del" disabled={list().length < 2} onclick={() => erase(p)}>Sil</button>
            </div>
          {/if}
        </div>
      {/each}
      {#if !full}
        <div class="card new" data-row="profil.yeni-profil">
          <button type="button" class="in" onclick={() => (creating = true)}><Icon name="plus" size={20} />Yeni profil</button>
        </div>
      {/if}
    </div>
    {#if full}<p class="note">En çok {MAX_PROFILES} profil olabilir.</p>{/if}
  </section>

  <div class="part" data-row="profil.ne-saklanir">
    <button type="button" class="link" aria-expanded={what} onclick={() => (what = !what)}>Profilde ne saklanır?</button>
    {#if what}
      <div class="group what">
        <div>
          <b>Her profilde ayrı</b>
          <ul>
            <li>Tema, renk ve sekme sırası</li>
            <li>Widget'lar, yerleri ve boyları</li>
            <li>Yan çentik</li>
            <li>Dock'un biçimi, boyu ve widget'ları</li>
            <li>Başlat menüsünün görünümü ve widget'ları</li>
            <li>Çember menünün teması</li>
          </ul>
        </div>
        <div>
          <b>Hepsinde aynı</b>
          <ul>
            <li>Hesaplar ve bağlantılar</li>
            <li>Yapay zekâ izinleri</li>
            <li>Bildirimler ve sesler</li>
            <li>Kısayollar ve dil</li>
            <li>Sabitlenen uygulamalar</li>
            <li>Yapılacaklar ve notlar</li>
          </ul>
        </div>
        <p>Görünümde yaptığın her değişiklik, o an açık olan profile kendiliğinden kaydedilir.</p>
      </div>
    {/if}
  </div>

  <section class="part" data-row="profil.hazir-profiller">
    <h2 class="group-h">Hazır profiller</h2>
    <div class="cards">
      {#each PRESETS as h (h.id)}
        <div class="card">
          <button type="button" class="in" disabled={full} onclick={() => add(uniqueName(h.name, list()), { preset: h.id })}>
            <Screen look={withPreset(live, h.id)} />
            <span class="nm"><span>{h.name}</span></span>
          </button>
        </div>
      {/each}
    </div>
    <p class="note">Tıklayınca profillerine eklenir ve açılır. Dock'u ve Windows tuşunu kendiliğinden açmaz ya da kapatmaz.</p>
  </section>
</div>

{#if creating}<NewProfile {live} name={freshName(list())} onclose={() => (creating = false)} />{/if}
{#if removed()}
  <div class="toast" role="status">"{removed()}" silindi<button type="button" class="btn" onclick={restore}>Geri al</button></div>
{/if}

<style>
  .hero {
    display: grid;
    grid-template-columns: 1.35fr 1fr;
    align-items: center;
    gap: 20px;
    margin-bottom: 22px;
    padding: 14px;
  }
  .hero h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  .hero p {
    margin: 4px 0 14px;
    color: var(--text-2);
    font-size: var(--fs-13);
  }
  .about {
    min-width: 0;
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .part {
    position: relative;
    margin-bottom: 14px;
    border-radius: 14px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .card {
    position: relative;
    border-radius: 13px;
    background: var(--surface);
    transition: transform 0.18s var(--ease);
  }
  .card:hover:not(.raised) {
    transform: translateY(-2px);
  }
  .raised {
    z-index: 4;
  }
  .in {
    display: block;
    width: 100%;
    padding: 6px 6px 9px;
    border-radius: 13px;
    box-shadow: inset 0 0 0 1px var(--line);
    text-align: left;
  }
  .in:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .on > .in {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .nm {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 20px;
    margin: 8px 30px 0 5px;
    font-size: var(--fs-13);
    font-weight: 600;
  }
  .nm > :global(svg) {
    color: var(--accent);
  }
  .nm span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    width: 100%;
    height: 27px;
    margin-top: 5px;
    padding: 0 7px;
    border: 1px solid var(--accent);
    border-radius: 7px;
    outline: 0;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-13);
    font-weight: 600;
  }
  .more {
    position: absolute;
    right: 6px;
    bottom: 5px;
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
  }
  .more:hover,
  .more[aria-expanded='true'] {
    background: var(--surface-3);
    color: var(--text);
  }
  .new > .in {
    height: 100%;
    min-height: 112px;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 7px;
    color: var(--text-2);
    font-size: var(--fs-13);
    font-weight: 600;
    text-align: center;
  }
  .new > .in:hover {
    color: var(--text);
  }
  .menu {
    position: absolute;
    right: 4px;
    top: calc(100% + 2px);
    min-width: 176px;
    padding: 5px;
    border-radius: 11px;
    background: var(--pop-bg);
    box-shadow:
      0 0 0 1px var(--line-strong),
      var(--pop-shadow);
    animation: pop 0.14s var(--ease);
  }
  .menu button {
    display: block;
    width: 100%;
    padding: 8px 11px;
    border-radius: 7px;
    text-align: left;
  }
  .menu button:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .menu button:disabled {
    color: var(--text-3);
    cursor: default;
  }
  .menu .del:not(:disabled) {
    color: var(--red);
  }
  .note {
    margin: 9px 5px 0;
    color: var(--text-3);
    font-size: var(--fs-12-5);
  }
  .link {
    padding: 4px 5px;
    font-size: var(--fs-13);
  }
  .what {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 26px;
    margin: 8px 0 0;
    padding: 15px 18px;
    color: var(--text-2);
    font-size: var(--fs-13);
  }
  .what b {
    color: var(--text);
    font-weight: 600;
  }
  .what ul {
    margin: 5px 0 0;
    padding: 0;
    list-style: none;
  }
  .what p {
    grid-column: span 2;
    margin: 9px 0 0;
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: 18px;
    z-index: 15;
    display: flex;
    align-items: center;
    gap: 14px;
    max-width: 92vw;
    padding: 9px 10px 9px 16px;
    border-radius: 11px;
    background: var(--pop-bg);
    box-shadow:
      0 0 0 1px var(--line-strong),
      var(--pop-shadow);
    transform: translateX(-50%);
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  @media (max-width: 720px) {
    .cards {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .hero,
    .what {
      grid-template-columns: 1fr;
    }
    .what p {
      grid-column: auto;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .card {
      transition: none;
    }
    .menu {
      animation: none;
    }
  }
</style>
