<script lang="ts">
  // Dosyalar sekmesi: Windows'un son açılanlar listesi ve dört klasör. Liste menü açılınca okunur, kapanınca silinir.
  import { needFiles, openFile, openFolder, sd } from './data.svelte';
  import { fileHint, fileIcon, FOLDERS, type FolderId, type RecentFile } from './model';
  import StartIcon from './StartIcon.svelte';

  interface Props {
    look: 'island' | 'band';
    onmenu: (e: MouseEvent, file: RecentFile) => void;
    onfolder: (e: MouseEvent, folder: { id: FolderId; name: string }) => void;
  }
  let { look, onmenu, onfolder }: Props = $props();
  $effect(() => void needFiles());
</script>

<div class="two {look}">
  <section class="s-card" aria-label="Son açılanlar">
    {#if look === 'island'}<h3>Son açılanlar</h3>{/if}
    {#if sd.files?.length}
      <div class="rows">
        {#each sd.files as f (f.id)}
          <button class="row" data-nav title={f.name} onclick={() => void openFile(f.id)} oncontextmenu={e => onmenu(e, f)}>
            <span class="ic"><StartIcon name={fileIcon(f.name)} /></span><b class="s-cut">{f.name}</b><em class="s-cut">{fileHint(f, sd.now)}</em>
          </button>
        {/each}
      </div>
    {:else if sd.files}
      <p>Son açılan dosya yok. Windows’ta son kullanılanlar kapalıysa liste boş kalır.</p>
    {/if}
  </section>
  <section class="s-card" aria-label="Klasörler">
    {#if look === 'island'}<h3>Klasörler</h3>{/if}
    <div class="rows">
      {#each FOLDERS as f (f.id)}
        <button class="row" data-nav onclick={() => void openFolder(f.id)} oncontextmenu={e => onfolder(e, f)}><span class="ic"><StartIcon name={f.icon} /></span><b class="s-cut">{f.name}</b></button>
      {/each}
    </div>
  </section>
</div>

<style>
  .two {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 276px;
    gap: 10px;
  }
  section {
    padding: 8px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  h3 {
    margin: 0;
    padding: 6px 10px 8px;
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .rows {
    min-height: 0;
    overflow: hidden auto;
  }
  .rows::-webkit-scrollbar {
    width: 6px;
  }
  .rows::-webkit-scrollbar-thumb {
    border-radius: 3px;
    background: var(--wa-20);
  }
  .row {
    width: 100%;
    height: 46px;
    padding: 0 13px 0 9px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 13px;
    text-align: left;
    color: var(--text);
  }
  .band .row {
    height: 41px;
  }
  .row:hover,
  .row:focus-visible {
    background: var(--surface-2);
  }
  .ic {
    flex: none;
    width: 30px;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  b {
    flex: 1;
    min-width: 0;
    font-size: 14px;
    font-weight: 550;
  }
  em {
    flex: none;
    max-width: 46%;
    color: var(--text-3);
    font-size: 12.5px;
    font-style: normal;
  }
  p {
    margin: auto;
    max-width: 300px;
    color: var(--text-2);
    font-size: 14px;
    text-align: center;
  }
  @media (max-width: 720px) {
    .two {
      grid-template-columns: minmax(0, 1fr) 190px;
    }
  }
</style>
