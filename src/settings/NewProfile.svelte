<script lang="ts">
  // "Yeni profil" penceresi: ad ve başlangıç görünümü. `<dialog>` odağı içeride tutar, Esc kapatır.
  import { onMount } from 'svelte';
  import { MAX_NAME, PRESETS, withPreset, type Look, type PresetId } from '../profiles/model';
  import Screen from '../profiles/Screen.svelte';
  import { add } from './profiles.svelte';

  let { live, name, onclose }: { live: Look; name: string; onclose: () => void } = $props();

  let box: HTMLDialogElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();
  // Ad yalnız açılışta önerilir; sonrası yazanındır.
  // svelte-ignore state_referenced_locally
  let text = $state(name);
  let from = $state<PresetId | 'now'>('now');
  const options = $derived<{ id: PresetId | 'now'; name: string; look: Look }[]>([
    { id: 'now', name: 'Şu anki görünüm', look: live },
    ...PRESETS.map(p => ({ ...p, look: withPreset(live, p.id) })),
  ]);

  onMount(() => {
    box?.showModal();
    field?.select();
  });

  function create(e: SubmitEvent): void {
    e.preventDefault();
    box?.close();
    void add(text, from === 'now' ? {} : { preset: from });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={box} aria-labelledby="new-profile" {onclose} onclick={e => e.target === box && box?.close()}>
  <form onsubmit={create}>
    <h2 id="new-profile">Yeni profil</h2>
    <label for="new-profile-name">Adı</label>
    <input class="tf" id="new-profile-name" maxlength={MAX_NAME} autocomplete="off" spellcheck="false" bind:this={field} bind:value={text} />
    <h3 id="new-profile-from">Neyle başlasın?</h3>
    <div class="cards" role="radiogroup" aria-labelledby="new-profile-from">
      {#each options as o (o.id)}
        <label class="card">
          <input type="radio" name="from" value={o.id} bind:group={from} />
          <Screen look={o.look} />
          <span>{o.name}</span>
        </label>
      {/each}
    </div>
    <p>Hazır görünümler Dock'u ve Windows tuşunu kendiliğinden açmaz ya da kapatmaz.</p>
    <div class="end">
      <button type="button" class="btn" onclick={() => box?.close()}>Vazgeç</button>
      <button type="submit" class="btn primary">Oluştur ve geç</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    margin: auto;
    padding: 0;
    overflow: auto;
    border: 1px solid var(--line-strong);
    border-radius: 16px;
    background: var(--pop-bg);
    color: var(--text);
    animation: rise 0.2s var(--ease);
  }
  dialog::backdrop {
    background: var(--scrim);
    animation: rise 0.16s;
  }
  form {
    padding: 20px 22px;
  }
  h2 {
    margin: 0 0 14px;
    font-size: 19px;
    font-weight: 650;
  }
  form > label {
    display: block;
    margin-bottom: 6px;
    font-weight: 600;
  }
  h3 {
    margin: 18px 0 8px;
    font-size: var(--fs-14);
    font-weight: 600;
  }
  input.tf {
    width: 100%;
    max-width: none;
    height: 38px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .card {
    position: relative;
    display: block;
    padding: 6px 6px 9px;
    border-radius: 13px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    cursor: pointer;
  }
  .card:hover {
    background: var(--surface-2);
  }
  .card:has(:checked) {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .card:has(:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .card input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .card span {
    display: block;
    margin: 8px 5px 0;
    overflow: hidden;
    font-size: var(--fs-13);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin: 12px 0 0;
    color: var(--text-2);
    font-size: var(--fs-12-5);
  }
  .end {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  @keyframes rise {
    from {
      opacity: 0;
    }
  }
  @media (max-width: 560px) {
    .cards {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  @media (prefers-reduced-motion: reduce) {
    dialog,
    dialog::backdrop {
      animation: none;
    }
  }
</style>
