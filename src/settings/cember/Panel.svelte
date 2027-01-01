<script lang="ts">
  // Halkanın yanındaki bölme: öğe ekleme listeleri ya da seçili öğenin adı, yeri, simgesi ve rengi.
  import { onDestroy } from 'svelte';
  import { fold } from '../../lib/search';
  import { MAX_ITEMS } from '../../ring/geometry';
  import Chip from './Chip.svelte';
  import type { RingEditor, Tab } from './draft.svelte';
  import { KINDS } from './kinds';
  import { COLORS, fitsInside, icons, type Source } from './model';

  let { ed, press }: { ed: RingEditor; press: (e: PointerEvent, source: Source) => void } = $props();

  const TABS: { id: Tab; name: string }[] = [
    { id: 'own', name: 'Zodyvel' },
    { id: 'app', name: 'Uygulama' },
    { id: 'file', name: 'Dosya' },
    { id: 'web', name: 'Web' },
  ];
  let query = $state('');
  let address = $state('');

  const editing = $derived(ed.adding ? null : ed.found);
  const node = $derived(editing?.node);
  const groups = $derived(ed.list.filter(n => n.kind === 'group'));
  const target = $derived(ed.target?.kind === 'group' ? ed.target : null);
  const rows = $derived.by(() => {
    // Hazır Dosyalar kategorisi Zodyvel'in öğelerinin yanında durur, klasörler kendi sekmesinde.
    const all = ed.tab === 'own' ? [...ed.own, ...ed.folders.filter(s => s.items)] : ed.tab === 'file' ? ed.folders : ed.tab === 'app' ? (ed.apps ?? []) : [];
    const want = ed.tab === 'app' ? fold(query) : '';
    return want ? all.filter(s => fold(s.name).includes(want)) : all;
  });

  /** Ad kutusu: yazılan metin burada durur, boş bırakılınca öğe ilk adına döner ama kutu dolmaz. */
  let name = $state('');
  $effect.pre(() => {
    void ed.epoch;
    void ed.sel;
    name = ed.nameNow();
  });

  function open(tab: Tab) {
    ed.tab = tab;
    if (tab === 'app') void ed.loadApps();
  }

  async function addWeb(e: SubmitEvent) {
    e.preventDefault();
    if (address.trim() && (await ed.web(address))) address = '';
  }

  // Görünmeyen satırın simgesi istenmez.
  const wanted = new WeakMap<Element, Source>();
  const eye = new IntersectionObserver(list => {
    for (const e of list) {
      if (!e.isIntersecting) continue;
      eye.unobserve(e.target);
      ed.needIcon(wanted.get(e.target)!);
    }
  });
  function lazy(el: Element, source: Source) {
    if (source.kind !== 'app') return;
    wanted.set(el, source);
    eye.observe(el);
    return { destroy: () => eye.unobserve(el) };
  }
  onDestroy(() => eye.disconnect());
</script>

<div class="pan">
  {#if node && editing}
    {@const app = node.kind === 'app'}
    <button class="link" onclick={() => (ed.adding = true)}>‹ {node.kind === 'group' ? 'İçine öğe ekle' : 'Öğe ekle'}</button>
    <div class="who">
      <Chip icon={node.icon} color={node.color} image={node.drawn ? null : ed.icons[node.same]} size={38} />
      <div>
        <strong>{node.name}</strong>
        <small>{node.kind === 'group' ? `${node.items!.length} öğe` : KINDS[node.kind]}</small>
      </div>
    </div>
    <label>
      Ad
      <input class="fld" maxlength="40" spellcheck="false" bind:value={name} oninput={() => ed.rename(node.id, name)} onchange={() => ed.hurry()} />
    </label>
    {#if fitsInside(node) && groups.length}
      <label>
        Yeri
        <select class="fld" value={editing.parent?.id ?? ''} onchange={e => {
          ed.place(node.id, e.currentTarget.value || null);
          e.currentTarget.value = ed.found?.parent?.id ?? '';
        }}>
          <option value="">İlk halka</option>
          {#each groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
        </select>
      </label>
    {/if}
    <div class="lab" role="group" aria-label="Simge">
      Simge
      <div class="grid">
        {#if app}
          <button aria-pressed={!node.drawn} aria-label="Uygulamanın kendi simgesi" title="Uygulamanın kendi simgesi" onclick={() => ed.dress(node.id, { drawn: false })}>
            <Chip icon="box" image={ed.icons[node.same]} size={26} />
          </button>
        {/if}
        {#each icons(node.icon, app ? 13 : 14) as icon, i (icon)}
          <button aria-pressed={node.icon === icon && (!app || node.drawn)} aria-label="Simge {i + 1}" onclick={() => ed.dress(node.id, { icon, drawn: app })}><Chip {icon} size={26} /></button>
        {/each}
      </div>
    </div>
    {#if !editing.parent}
      <div class="lab" role="group" aria-label="Renk">
        Renk
        <div class="grid colors">
          {#each COLORS as color, i (color)}
            <button style:--k={color} aria-pressed={node.color === color} aria-label="Renk {i + 1}" onclick={() => ed.dress(node.id, { color })}></button>
          {/each}
        </div>
      </div>
    {/if}
    <div class="two">
      <button class="btn" onclick={() => ed.shift(node.id, -1)}>‹ Taşı</button>
      <button class="btn" onclick={() => ed.shift(node.id, 1)}>Taşı ›</button>
      <button class="btn del" onclick={() => ed.remove(node.id)}>Çıkar</button>
      <button class="btn ok" onclick={() => (ed.hurry(), ed.choose(null))}>Tamam</button>
    </div>
  {:else}
    <p class="to">
      Eklenecek yer: <strong>{target?.name ?? 'İlk halka'}</strong>
      {#if target}<button class="link" onclick={() => ed.choose(null)}>değiştir</button>{/if}
    </p>
    <div class="tabs" role="group" aria-label="Tür">
      {#each TABS as t (t.id)}<button aria-pressed={ed.tab === t.id} onclick={() => open(t.id)}>{t.name}</button>{/each}
    </div>
    {#if ed.tab === 'app'}
      <input class="fld" type="search" placeholder="Uygulama ara" aria-label="Uygulama ara" spellcheck="false" bind:value={query} />
    {:else if ed.tab === 'file'}
      <div class="two">
        <button class="btn" onclick={() => ed.pick(true)}>Klasör seç…</button>
        <button class="btn" onclick={() => ed.pick(false)}>Dosya seç…</button>
      </div>
    {:else if ed.tab === 'web'}
      <form onsubmit={addWeb}>
        <input class="fld" placeholder="ornek.com" aria-label="Web adresi" autocomplete="off" spellcheck="false" bind:value={address} />
        <button class="btn">Web adresi ekle</button>
      </form>
    {/if}
    {#if ed.tab !== 'web'}
      <div class="list">
        {#each rows as s (s.key)}
          {@const has = ed.has(s)}
          <button class:has={has || s.closed} use:lazy={s} onpointerdown={e => press(e, s)} onclick={() => ed.add(s)}>
            <Chip icon={s.icon} color={s.color} image={ed.icons[s.same]} />
            <span>
              <strong>{s.name}</strong>
              {#if s.items}<small>{s.items.length} öğe</small>
              {:else if s.closed || s.note || s.kind === 'auto'}<small>{s.closed ? 'Kapalı' : s.note || KINDS.auto}</small>{/if}
            </span>
            <em aria-hidden="true">{has ? '✓' : s.closed ? '' : '+'}</em>
          </button>
        {:else}
          {#if ed.tab === 'app'}<p class="to">{ed.apps ? 'Böyle bir uygulama yok.' : 'Uygulamalar okunuyor…'}</p>{/if}
        {/each}
        {#if ed.tab === 'own'}
          <button onclick={() => ed.pick(true)}>
            <Chip icon="folder" color="#ffd160" />
            <span><strong>Kendi klasörünü ekle</strong><small>Bilgisayarından seç</small></span>
            <em aria-hidden="true">…</em>
          </button>
        {/if}
      </div>
    {/if}
    {#if !target}<button class="btn end" disabled={ed.list.length >= MAX_ITEMS} onclick={() => ed.addGroup()}>+ Yeni kategori</button>{/if}
  {/if}
</div>

<style>
  .pan {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    height: 476px;
    padding: 12px;
    border-left: 1px solid var(--line);
  }
  strong {
    display: block;
    font-weight: 600;
    font-size: var(--fs-13);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    display: block;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .link {
    text-align: left;
  }
  .to {
    margin: 0;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .to strong {
    display: inline;
    color: var(--text);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who div {
    min-width: 0;
  }
  label,
  .lab {
    display: grid;
    gap: 5px;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .fld {
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-12-5);
  }
  .fld::placeholder {
    color: var(--text-3);
  }
  select option {
    background: var(--island);
    color: var(--text);
  }
  form {
    display: grid;
    gap: 8px;
  }
  .tabs {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  .tabs button {
    flex: 1 1 auto;
    height: 26px;
    padding: 0 4px;
    border-radius: 8px;
    color: var(--text-2);
    font-size: var(--fs-11);
  }
  .tabs button:hover {
    color: var(--text);
  }
  .tabs [aria-pressed='true'] {
    background: var(--surface-3);
    color: var(--text);
  }
  .list {
    flex: 1 1 0;
    min-height: 0;
    display: grid;
    gap: 2px;
    align-content: start;
    margin: 0 -4px;
    overflow: auto;
    scrollbar-width: thin;
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    padding: 5px 7px;
    border-radius: 9px;
    text-align: left;
  }
  .list button:hover {
    background: var(--surface-2);
  }
  .list span {
    flex: 1;
    min-width: 0;
  }
  .list em {
    width: 16px;
    color: var(--text-3);
    font-style: normal;
    font-size: var(--fs-15);
    text-align: center;
  }
  .list .has {
    opacity: 0.5;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 4px;
  }
  .grid button {
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .grid button :global(.chip) {
    background: none;
  }
  .grid [aria-pressed='true'] {
    box-shadow: inset 0 0 0 2px var(--accent);
    color: var(--text);
  }
  .colors button {
    border-radius: 50%;
    background: var(--k);
    transform: scale(0.82);
  }
  .colors [aria-pressed='true'] {
    box-shadow:
      0 0 0 2px var(--bg),
      0 0 0 4px var(--accent);
  }
  .two {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .two .btn {
    flex: 1 1 auto;
    padding: 0 6px;
  }
  .two:last-child,
  .end {
    margin-top: auto;
  }
  .del {
    color: var(--red);
  }
  .two .ok {
    flex-basis: 100%;
  }
</style>
