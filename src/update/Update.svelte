<script lang="ts">
  // Güncelleme ekranı (Faz 11): kullanıcı seçene kadar açık kalır. Animasyon yok; ilerleme çubuğu yalnız genişlik değil transform ile.
  import { onMount } from 'svelte';
  import Zody from '../mascot/Zody.svelte';
  import { call, callOrThrow, on } from '../lib/ipc';

  type Info = { version: string; current: string; notes: string; phase: 'offer' | 'downloading' | 'ready' };

  let info = $state<Info | null>(null);
  let phase = $state<Info['phase']>('offer');
  let ratio = $state(0);
  let error = $state('');
  let busy = $state(false);

  onMount(() => {
    void call<Info>('update_state').then(value => {
      if (value) {
        info = value;
        phase = value.phase;
      }
    });
    return on<{ done: number; total: number | null }>('update-progress', p => {
      ratio = p.total ? Math.min(1, p.done / p.total) : 0;
    });
  });

  async function download(): Promise<void> {
    error = '';
    phase = 'downloading';
    ratio = 0;
    try {
      await callOrThrow('update_download');
      phase = 'ready';
    } catch (e) {
      phase = 'offer';
      error = String(e);
    }
  }

  async function install(): Promise<void> {
    busy = true;
    error = '';
    try {
      await callOrThrow('update_install');
    } catch (e) {
      busy = false;
      error = String(e);
    }
  }

  const dismiss = (): void => void call('update_dismiss');

  // Not düz metin gelir (eski sürümler de okuyabilsin): "- " ile başlayan satır madde, diğer satır bölüm başlığı.
  // İlk satır "Zodyvel x.y.z" ise atlanır (başlıkta zaten yazıyor).
  type Section = { title: string; items: string[] };
  const sections = $derived.by<Section[]>(() => {
    const out: Section[] = [];
    const lines = (info?.notes ?? '').split(/\r?\n/).map(l => l.trim()).filter(Boolean);
    if (/^zodyvel\s+v?\d/i.test(lines[0] ?? '')) lines.shift();
    for (const line of lines) {
      const item = /^[-•*]\s+(.*)$/.exec(line);
      if (item) {
        if (!out.length) out.push({ title: '', items: [] });
        out[out.length - 1]?.items.push(item[1] ?? '');
      } else {
        out.push({ title: line, items: [] });
      }
    }
    return out;
  });
</script>

<main>
  <header>
    <Zody mood={phase === 'ready' ? 'done' : 'idle'} size={56} />
    <div>
      <h1>Yeni sürüm hazır</h1>
      {#if info}<p>Zodyvel {info.current} → <b>{info.version}</b></p>{/if}
    </div>
  </header>

  {#if sections.length}
    <section class="notes" aria-label="Yenilikler">
      {#each sections as s, i (i)}
        <div class="group">
          {#if s.title}<h2>{s.title}</h2>{/if}
          {#if s.items.length}
            <ul>
              {#each s.items as item, j (j)}<li>{item}</li>{/each}
            </ul>
          {/if}
        </div>
      {/each}
    </section>
  {:else}
    <section class="notes empty">Bu sürümün notu yok.</section>
  {/if}

  {#if phase === 'downloading'}
    <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(ratio * 100)}>
      <i style:transform={`scaleX(${ratio})`}></i>
    </div>
    <p class="hint">İndiriliyor… %{Math.round(ratio * 100)}</p>
  {:else if phase === 'ready'}
    <p class="hint">İndirildi ve imzası doğrulandı. Kurulum için Zodyvel yeniden başlayacak.</p>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}

  <footer>
    {#if phase === 'offer'}
      <button class="ghost" onclick={dismiss}>Reddet</button>
      <button class="primary" onclick={download}>Güncellemeyi indir</button>
    {:else if phase === 'downloading'}
      <button class="primary" disabled>İndiriliyor…</button>
    {:else}
      <button class="ghost" onclick={dismiss} disabled={busy}>Sonra</button>
      <button class="primary" onclick={install} disabled={busy}>Yeniden başlat ve kur</button>
    {/if}
  </footer>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100vh;
    padding: 22px 24px 18px;
    box-sizing: border-box;
    color: var(--text, #e8e9f2);
    background: var(--bg);
  }
  header {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  h1 {
    margin: 0;
    font-size: 18px;
  }
  p {
    margin: 2px 0 0;
    color: var(--text-2, #a8abc2);
    font-size: 13px;
  }
  .notes {
    flex: 1;
    overflow: auto;
    font-size: 13px;
    line-height: 1.5;
    padding: 4px 16px 14px;
    border: 1px solid var(--line, #2a2c3d);
    border-radius: 10px;
    background: var(--wa-3);
  }
  .group + .group {
    border-top: 1px solid var(--line, #2a2c3d);
  }
  h2 {
    margin: 12px 0 4px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--green);
  }
  ul {
    margin: 0 0 10px;
    padding: 0;
    list-style: none;
  }
  li {
    position: relative;
    padding: 3px 0 3px 16px;
  }
  li::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 0.85em;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--text-2, #a8abc2);
  }
  .empty {
    color: var(--text-2, #a8abc2);
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    overflow: hidden;
    background: var(--wa-8);
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--green);
    transform-origin: left;
  }
  .hint {
    margin: 0;
  }
  .err {
    margin: 0;
    color: var(--red);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
  button {
    font: inherit;
    font-size: 13px;
    padding: 8px 16px;
    border-radius: 9px;
    border: 1px solid var(--line, #2a2c3d);
    color: inherit;
    background: transparent;
    cursor: pointer;
  }
  button.primary {
    background: var(--green);
    border-color: var(--green);
    color: var(--on-green);
    font-weight: 600;
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
