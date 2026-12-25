<script lang="ts">
  // Engellenen işlemler listesi (2B, design/dogru-durum.html): kapalı adadaki "1 işlem engellendi" işaretine basınca
  // açılan kartın altı. "Yeniden denesin" izin vermez, isteği oturuma iletir; komutun tamamı görünmüyorsa yerine
  // "İncele" çıkar. Metinler düz yazıdır.
  import { deniedAct } from '../../lib/agent-hold';
  import { ARM_MS, plain } from '../../lib/notice-card';
  import type { DeniedAction } from '../../lib/types';

  interface Props {
    rows: DeniedAction[];
    /** Oturuma yazılabiliyor. */
    can: boolean;
    onretry: (id: number) => Promise<string | null>;
    onopen: () => void;
  }
  let { rows, can, onretry, onopen }: Props = $props();

  let fits = $state<Record<number, boolean>>({});
  let busy = $state(false);
  let failed = $state<{ id: number; text: string } | null>(null);
  // Satır belirdikten sonra düğme bir süre çalışmaz: o an başka yere tıklayan yanlışlıkla istemesin.
  const born = new Map<number, number>();

  function measure(el: HTMLElement, id: number) {
    born.set(id, performance.now());
    fits[id] = el.scrollWidth <= el.clientWidth + 1;
  }
  async function retry(id: number) {
    if (busy || performance.now() - (born.get(id) ?? 0) < ARM_MS) return;
    busy = true;
    const error = await onretry(id);
    failed = error ? { id, text: error } : null;
    busy = false;
  }
</script>

<ul aria-label="Engellenen işlemler">
  {#each rows as d (d.id)}
    {@const act = deniedAct(d, can, fits[d.id] ?? false)}
    <li>
      <i></i>
      <span class="tx">
        <code use:measure={d.id}>{plain(d.detail) || plain(d.action)}</code>
        <small role={failed?.id === d.id ? 'alert' : undefined}>{failed?.id === d.id ? failed.text : plain(d.reason)}</small>
      </span>
      {#if act === 'retry'}<button disabled={busy} onclick={() => retry(d.id)}>Yeniden denesin</button>
      {:else if act === 'inspect'}<button onclick={onopen}>İncele</button>
      {:else if act === 'sent'}<span class="sent">İletildi</span>{/if}
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0 12px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 38px;
    padding: 0 5px 0 11px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  i {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: 50%;
    background: var(--k);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  code,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  code {
    font: 12px/16px 'Cascadia Code', Consolas, monospace;
    color: var(--text);
  }
  small {
    font-size: 11.5px;
    line-height: 15px;
    color: var(--text-2);
  }
  button {
    flex: none;
    height: 28px;
    padding: 0 11px;
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 650;
    color: #14121c;
    background: var(--k);
  }
  button:hover {
    filter: brightness(1.08);
  }
  button:disabled {
    opacity: 0.6;
  }
  .sent {
    flex: none;
    padding: 0 10px;
    font-size: 12px;
    color: var(--text-2);
  }
</style>
