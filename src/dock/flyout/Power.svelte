<script lang="ts">
  // Güç paneli: büyük düğmeler. Açık işi kapatan üçü (oturumu kapat, yeniden başlat, kapat) ikinci basışta çalışır;
  // ilk basış düğmeyi hazırlar, başka düğmeye basınca ya da panel kapanınca geri döner.
  import { call } from '../../lib/ipc';

  type Choice = 'lock' | 'sleep' | 'signout' | 'restart' | 'shutdown' | 'taskbar';
  const ITEMS: { id: Choice; name: string; path: string; ask: boolean }[] = [
    { id: 'lock', name: 'Kilitle', path: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v9H5z', ask: false },
    { id: 'sleep', name: 'Uyku', path: 'M20.5 14.2A8.7 8.7 0 1 1 9.8 3.5a8.4 8.4 0 0 0 10.7 10.7z', ask: false },
    { id: 'signout', name: 'Oturumu kapat', path: 'M14 4H5v16h9M10 12h11M17 8l4 4-4 4', ask: true },
    { id: 'restart', name: 'Yeniden başlat', path: 'M20 12a8 8 0 1 1-2.600-5.900M20 4v5h-5', ask: true },
    { id: 'shutdown', name: 'Kapat', path: 'M12 3.500v8M7.200 6.600a7 7 0 1 0 9.600 0', ask: true },
  ];
  let armed = $state<Choice | null>(null);

  function press(item: { id: Choice; ask: boolean }) {
    if (item.ask && armed !== item.id) {
      armed = item.id;
      return;
    }
    void call('dock_power', { choice: item.id });
  }
</script>

<div class="grid">
  {#each ITEMS as item (item.id)}
    <button type="button" class={item.id} class:armed={armed === item.id} onclick={() => press(item)}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.path} class:solid={item.id === 'sleep'} /></svg>
      <span>{armed === item.id ? 'Yine bas' : item.name}</span>
    </button>
  {/each}
</div>
<button type="button" class="back" onclick={() => press({ id: 'taskbar', ask: false })}>
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12a8 8 0 1 0 2.600-5.900M4 4v5h5" /></svg>
  <span><b>Windows görev çubuğunu geri getir</b><small>Dock kapanır, Ayarlar'dan yeniden açılır.</small></span>
</button>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  button {
    border: 0;
    font: inherit;
    color: var(--text);
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .grid button {
    height: 74px;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 7px;
    border-radius: 14px;
    background: var(--surface-2);
    font-size: 12.5px;
    font-weight: 600;
    transition: transform 120ms ease-out;
  }
  .grid button:active {
    transform: scale(0.96);
  }
  .grid button:hover {
    background: var(--surface-3);
  }
  .grid .shutdown {
    grid-column: span 2;
  }
  .grid .armed,
  .grid .armed:hover {
    background: var(--red);
    color: var(--on-red);
  }
  svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  /* Ay dolgun çizilir; yalnız çizgiyle zayıf duruyordu. */
  .solid {
    fill: currentColor;
  }
  .back {
    margin-top: 6px;
    padding: 9px 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    border-radius: 14px;
    background: var(--surface);
    text-align: left;
  }
  .back:hover {
    background: var(--surface-3);
  }
  .back svg {
    flex: none;
    width: 20px;
    height: 20px;
  }
  .back span {
    display: grid;
    gap: 1px;
  }
  .back b {
    font-size: 12.5px;
    font-weight: 600;
  }
  .back small {
    font-size: 11.5px;
    color: var(--text-2);
  }
  @media (prefers-reduced-motion: reduce) {
    .grid button {
      transition: none;
    }
  }
</style>
