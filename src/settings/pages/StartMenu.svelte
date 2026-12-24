<script lang="ts">
  // Başlat menüsü: açma anahtarı ve iki görünüm (design/baslat-menusu/baslat-menusu-2.html). Seçilen görünüm menünün
  // bir sonraki açılışında gelir.
  import { data } from '../../lib/store.svelte';
  import { defaultSettings, type Settings } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import { update } from '../state.svelte';

  const LOOKS = [
    { id: 'island', name: 'Alttan ada', note: 'Ortada açılır, ekranın çoğu açık kalır' },
    { id: 'band', name: 'Bant', note: 'Ekranın altını boydan boya kaplar' },
  ] as const;
  const APPS = ['#48a8ff', '#ffc24d', '#ff6ea8', '#8b7cff', '#4be0c0', '#c5ccd9'];

  const startPrefs = (s: Settings) => s.start ?? defaultSettings.start!;
  const start = $derived(startPrefs(data.settings));
  const set = (patch: Partial<typeof start>) => update(s => (s.start = { ...startPrefs(s), ...patch }));

  function onkeydown(e: KeyboardEvent) {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
    e.preventDefault();
    const next = start.look === 'band' ? 'island' : 'band';
    void set({ look: next });
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-look="${next}"]`)?.focus();
  }
</script>

<header class="page-head">
  <h1>Başlat menüsü</h1>
  <p>Windows tuşuna basınca Windows'un menüsü yerine Zodyvel'inki açılır.</p>
</header>

<section class="group">
  <label class="row">
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Windows tuşu Zodyvel'i açsın</b>
      <small>Kapalıyken Windows'un kendi menüsü açılır. Yalnız Windows tuşuna bakılır, yazdıkların okunmaz.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={start.enabled} onchange={e => set({ enabled: e.currentTarget.checked })} />
  </label>
  <div class="row" class:off={!start.enabled}>
    <span class="ic"><Icon name="palette" /></span>
    <span class="tx">
      <b>Menünün görünümü</b>
      <small>İstediğin zaman değiştirebilirsin, sekmeler ikisinde de aynı.</small>
    </span>
  </div>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="looks" class:off={!start.enabled} role="radiogroup" aria-label="Menünün görünümü" {onkeydown}>
    {#each LOOKS as l (l.id)}
      {@const on = start.look === l.id}
      <button role="radio" aria-checked={on} data-look={l.id} tabindex={on ? 0 : -1} disabled={!start.enabled} onclick={() => set({ look: l.id })}>
        <svg viewBox="0 0 160 90" aria-hidden="true">
          <rect width="160" height="90" fill="#33407a" />
          <path d="M0 70C50 30 90 80 160 28V90H0z" fill="#8a6fc0" opacity=".55" />
          {#if l.id === 'island'}
            <rect x="36" y="22" width="88" height="68" rx="7" fill="#1a1b26" opacity=".94" />
            <rect x="42" y="28" width="46" height="3" rx="1.5" fill="#777d92" />
            {#each [37, 47] as y (y)}{#each APPS as c, i (c)}<rect x={44 + i * 14} {y} width="6" height="6" rx="2" fill={c} />{/each}{/each}
            <rect x="42" y="58" width="76" height="16" rx="4" fill="#fff" opacity=".12" />
            <rect x="70" y="77" width="20" height="5" rx="2.5" fill="#fff" opacity=".35" />
          {:else}
            <rect y="42" width="160" height="48" fill="#1a1b26" opacity=".94" />
            <rect x="7" y="48" width="24" height="8" rx="2" fill="#eee" />
            <rect x="7" y="61" width="26" height="3" rx="1.5" fill="#777d92" />
            <rect x="46" y="48" width="40" height="3" rx="1.5" fill="#777d92" />
            {#each [56, 66] as y (y)}{#each APPS.slice(0, 5) as c, i (c)}<rect x={46 + i * 14} {y} width="6" height="6" rx="2" fill={c} />{/each}{/each}
            <rect x="126" y="48" width="12" height="12" rx="3" fill="#ff9a6b" />
            <rect x="126" y="65" width="28" height="3" rx="1.5" fill="#777d92" />
          {/if}
          <rect y="84" width="160" height="6" fill="#14161e" />
        </svg>
        <strong>{l.name}</strong>
        {l.note}
      </button>
    {/each}
  </div>
</section>

<section class="group">
  <p class="note">
    Win+E ve Win+L gibi birleşimler ile tam ekran uygulamalar Windows'ta kalır. Windows'un kendi menüsü görev çubuğundaki
    düğmede ve Ctrl+Esc'te durur.
  </p>
</section>

<style>
  .looks {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    padding: 0 18px 18px;
  }
  .looks button {
    padding: 10px 10px 12px;
    border-radius: 14px;
    background: var(--surface-2);
    box-shadow: inset 0 0 0 1px var(--line);
    color: var(--text-2);
    font-size: var(--fs-12);
    text-align: left;
  }
  .looks button:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .looks [aria-checked='true'] {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .looks svg {
    display: block;
    width: 100%;
    margin-bottom: 10px;
    border-radius: 8px;
  }
  .looks strong {
    display: block;
    color: var(--text);
    font-size: var(--fs-13-5);
    font-weight: 600;
  }
  .off {
    opacity: 0.45;
  }
  .note {
    margin: 0;
    padding: 14px 18px;
    color: var(--text-2);
    font-size: var(--fs-12);
    line-height: 1.5;
  }
</style>
