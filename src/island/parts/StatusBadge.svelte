<script lang="ts">
  import type { AgentStatus } from '../../lib/types';

  const labels: Record<AgentStatus, string> = {
    running: 'Çalışıyor',
    waiting_input: 'Yanıt bekliyor',
    waiting_approval: 'Onay bekliyor',
    done: 'Tamamlandı',
    error: 'Hata',
  };

  // Durum çipi (Faz 1 §2.3): renkli zemin %13, parlayan nokta (durağan gölge, animasyon yok).
  // suffix: durumun yanındaki süre ("Çalışıyor · 4 dk").
  // label: durumun olağan adı yerine ("Arka planda çalışıyor").
  let { status, suffix = null, label = null }: { status: AgentStatus; suffix?: string | null; label?: string | null } = $props();
</script>

<span class="badge {status}"><span class="dot"></span>{label ?? labels[status]}{#if suffix}{` · ${suffix}`}{/if}</span>

<style>
  .badge {
    --c: var(--text-2);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px 2px 6px;
    border-radius: 999px;
    font-size: var(--fs-11);
    white-space: nowrap;
    color: var(--text-2);
    background: var(--wa-6);
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--c);
  }
  .running {
    --c: var(--teal);
  }
  .waiting_input {
    --c: var(--accent-soft);
  }
  .waiting_approval {
    --c: var(--amber);
  }
  .done {
    --c: var(--green);
  }
  .error {
    --c: var(--red);
  }
</style>
