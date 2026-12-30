<script lang="ts">
  // Arama sonuçları: solda satırlar, sağda seçilinin kartı ve yapılabilecekler. Klavyeyi Start.svelte dinler.
  import Zody from '../mascot/Zody.svelte';
  import { usePixel } from '../lib/pixel-look';
  import { ledText } from './pixel-start';
  import AppIcon from './AppIcon.svelte';
  import StartIcon from './StartIcon.svelte';
  import { fileIcon, type Project, type RecentFile, type Row, type StartApp } from './model';

  interface Props {
    look: 'island' | 'band';
    rows: readonly Row[];
    sel: number;
    pinned: readonly string[];
    onsel: (i: number) => void;
    onrun: (row: Row) => void;
    onadmin: (app: StartApp) => void;
    onpin: (app: StartApp) => void;
    onmenu: (e: MouseEvent, row: Row) => void;
    onreveal: (file: RecentFile) => void;
    onfolder: (project: Project) => void;
    onchoose: (project: Project) => void;
  }
  let { look, rows, sel, pinned, onsel, onrun, onadmin, onpin, onmenu, onreveal, onfolder, onchoose }: Props = $props();

  const px = usePixel();
  const row = $derived(rows[sel] ?? rows[0]);
  const VERB = { calc: 'Kopyala', url: 'Aç', app: 'Aç', file: 'Aç', setting: 'Aç', winset: 'Aç', web: 'Ara', zody: 'Sor' } as const;
  const verb = (r: Row) => (r.kind !== 'project' ? VERB[r.kind] : r.project?.apps.length ? 'Hepsini aç' : 'Uygulama seç');
  const ICON = { calc: 'equals', url: 'web', web: 'web', setting: 'settings', winset: 'settings' } as const;
</script>

{#snippet pic(r: Row, size: number)}
  {#if r.kind === 'app'}<AppIcon id={r.id} name={r.title} {size} />
  {:else if r.kind === 'project'}<Zody {size} mood={r.project?.mood} />
  {:else if r.kind === 'file'}<StartIcon name={fileIcon(r.title)} size={size > 40 ? 44 : 20} />
  {:else if r.kind === 'zody'}<Zody {size} />
  {:else}<StartIcon name={ICON[r.kind]} size={size > 40 ? 44 : 20} />{/if}
{/snippet}

<div class="two {look}">
  <div class="s-card rows" role="listbox" aria-label="Sonuçlar" id="start-rows">
    {#each rows as r, i (r.key)}
      <!-- Fare durduğu yerde beklerken seçim kaçmasın: yalnız fare oynayınca seçilir. -->
      <button class="row" class:on={i === sel} role="option" aria-selected={i === sel} id="start-row-{i}" tabindex="-1" onpointermove={() => i !== sel && onsel(i)} onclick={() => onrun(r)} oncontextmenu={e => onmenu(e, r)}>
        <span class="ic">{@render pic(r, 30)}</span><b class="s-cut">{r.title}</b><em>{r.hint}</em>
      </button>
    {/each}
  </div>
  {#if row}
    <div class="s-card view">
      {#if row.kind === 'calc'}
        <div class="num s-cut" {...ledText(!!px?.on, row.title)}>{row.title}</div>
      {:else}
        {@render pic(row, look === 'band' ? 60 : 76)}
        <h2>{row.title}</h2>
        <span class="s-sub">{row.project?.text ?? row.hint}</span>
      {/if}
      <div class="acts">
        <button class="s-btn main" tabindex="-1" onclick={() => onrun(row)}>{verb(row)}</button>
        {#if row.app && look === 'island'}
          {@const app = row.app}
          {#if app.admin}<button class="s-btn" tabindex="-1" onclick={() => onadmin(app)}>Yönetici olarak aç</button>{/if}
          <button class="s-btn" tabindex="-1" onclick={() => onpin(app)}>{pinned.includes(app.id) ? 'Başlattan kaldır' : 'Başlata sabitle'}</button>
        {:else if row.file}
          {@const file = row.file}
          <button class="s-btn" tabindex="-1" onclick={() => onreveal(file)}>Klasörde göster</button>
        {:else if row.project && look === 'island'}
          {@const project = row.project}
          {#if project.live}<button class="s-btn" tabindex="-1" onclick={() => onfolder(project)}>Klasörü aç</button>{/if}
          {#if project.apps.length}<button class="s-btn" tabindex="-1" onclick={() => onchoose(project)}>Uygulamaları değiştir</button>{/if}
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .two {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 276px;
    gap: 10px;
  }
  .rows {
    padding: 8px;
    overflow: hidden;
  }
  .row {
    width: 100%;
    height: 46px;
    padding: 0 12px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    color: var(--text);
  }
  .band .row {
    height: 41px;
  }
  .row.on {
    background: var(--surface-2);
  }
  .ic {
    flex: none;
    width: 30px;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  .row b {
    flex: 1;
    min-width: 0;
    font-size: 14px;
    font-weight: 550;
  }
  .row em {
    flex: none;
    color: var(--text-3);
    font-size: 12.5px;
    font-style: normal;
  }
  .view {
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--text-2);
    overflow: hidden;
  }
  h2 {
    max-width: 100%;
    margin: 12px 0 2px;
    font-size: 18px;
    font-weight: 620;
    line-height: 1.25;
    color: var(--text);
    overflow: hidden;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .num {
    max-width: 100%;
    font-size: 46px;
    font-weight: 600;
    letter-spacing: -0.03em;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .acts {
    width: 100%;
    margin-top: 18px;
    display: grid;
    gap: 7px;
  }
  @media (max-width: 720px) {
    .two {
      grid-template-columns: minmax(0, 1fr) 210px;
    }
  }
</style>
