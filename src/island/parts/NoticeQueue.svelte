<script lang="ts">
  // "+N sırada" listesi: kartın altında bekleyen bildirimler, her birinde "Öne al". Metinler düz yazıdır.
  import { plain } from '../../lib/notice-card';
  import type { QueueRow } from '../../lib/notice-queue';

  let { rows, onfront }: { rows: QueueRow[]; onfront: (id: string) => void } = $props();
  const TONE: Partial<Record<QueueRow['mood'], string>> = { attention: 'var(--amber)', done: 'var(--green)', error: 'var(--red)' };
</script>

<ul aria-label="Sıradaki bildirimler">
  {#each rows as r (r.id)}
    <li style:--k={TONE[r.mood] ?? 'var(--accent-soft)'}>
      <i></i>
      <span><b>{plain(r.who)}</b> {plain(r.text)}</span>
      <button onclick={() => onfront(r.id)}>Öne al</button>
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0 12px;
    display: grid;
    gap: 4px;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 34px;
    padding: 0 5px 0 11px;
    border-radius: 10px;
    background: var(--surface-2);
    font-size: 13px;
  }
  i {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--k);
  }
  span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
  }
  b {
    font-weight: 620;
    color: var(--text);
  }
  button {
    flex: none;
    height: 26px;
    padding: 0 10px;
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 650;
    background: var(--surface-3);
  }
  button:hover {
    filter: brightness(1.12);
  }
</style>
