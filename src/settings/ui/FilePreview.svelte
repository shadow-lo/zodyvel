<script lang="ts">
  // Bir ayar dosyası değişmeden önceki önizleme: ne değişecek, dosyanın yeni hâli, Vazgeç / Uygula.
  import type { SetupPreview } from '../../lib/types';

  interface Props {
    preview: SetupPreview;
    title: string;
    busy: boolean;
    onapply: () => void;
    oncancel: () => void;
  }
  let { preview, title, busy, onapply, oncancel }: Props = $props();
</script>

<div class="preview">
  <p>{title}</p>
  <ul>
    {#each preview.changes as change, i (i)}<li>{change}</li>{/each}
  </ul>
  <details>
    <summary>Dosyanın yeni hâlini göster</summary>
    <pre class="mono">{preview.content}</pre>
  </details>
  <div class="acts">
    <button class="btn" disabled={busy} onclick={oncancel}>Vazgeç</button>
    <button class="btn primary" disabled={busy} onclick={onapply}>Uygula</button>
  </div>
</div>

<style>
  .preview {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  p {
    margin: 0;
    font-weight: 600;
    font-size: var(--fs-13);
    overflow-wrap: anywhere;
  }
  ul {
    display: grid;
    gap: 3px;
    margin: 0;
    padding-left: 18px;
    overflow-wrap: anywhere;
  }
  ul,
  details {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  summary {
    cursor: pointer;
  }
  pre {
    max-height: 220px;
    overflow: auto;
    margin: 6px 0 0;
    padding: 8px;
    border-radius: 8px;
    background: var(--island);
    color: var(--text);
    font-size: var(--fs-11);
    user-select: text;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
