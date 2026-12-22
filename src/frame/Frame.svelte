<script lang="ts">
  // Uzaktan Kontrol ekran çerçevesi (Faz 14b): tıklama geçirgen, tam ekran ayrı pencere; yalnız görev sürerken
  // vardır. Mor = çalışıyor, sarı = duraklamış (kullanıcıya soruluyor). Desen sabit: animasyon ve zamanlayıcı yok.
  import { onMount } from 'svelte';
  import { call, on } from '../lib/ipc';
  import type { RemoteState } from '../lib/remote';

  let paused = $state(false);
  onMount(() => {
    void call<RemoteState>('remote_state').then(s => (paused = s?.state === 'paused'));
    return on<RemoteState>('remote://state', s => (paused = s.state === 'paused'));
  });
</script>

<div class="frame" class:paused></div>

<style>
  :global(html, body) {
    margin: 0;
    height: 100%;
    background: transparent;
    overflow: hidden;
    pointer-events: none;
  }
  .frame {
    position: fixed;
    inset: 0;
    border: 4px solid #8b7cff;
    box-shadow: inset 0 0 18px 2px rgb(139 124 255 / 0.55);
    pointer-events: none;
  }
  .frame.paused {
    border-color: #ffc857;
    box-shadow: inset 0 0 18px 2px rgb(255 200 87 / 0.55);
  }
</style>
