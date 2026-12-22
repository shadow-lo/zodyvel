<script lang="ts">
  // Karttan yazma: biten ya da bekleyen oturuma tek satır. Ada odak almadığından kutu yazma kipini açar, kapanınca
  // odak önceki pencereye döner. Unutulan kutu kartı ekranda tutmasın diye dokunulmazsa kendiliğinden kapanır.
  import { onMount } from 'svelte';
  import { startTyping, stopTyping } from '../../lib/store.svelte';

  interface Props {
    project: string;
    /** Hata metni döner; gönderilince kart kapanır. */
    onsend: (text: string) => Promise<string | null>;
    onclose: () => void;
  }
  let { project, onsend, onclose }: Props = $props();

  const EMPTY_MS = 30_000;
  const DRAFT_MS = 5 * 60_000;
  let text = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  let input = $state<HTMLInputElement>();

  onMount(() => {
    input?.focus({ preventScroll: true });
    return stopTyping;
  });
  $effect(() => {
    const timer = setTimeout(() => onclose(), text.trim() ? DRAFT_MS : EMPTY_MS);
    return () => clearTimeout(timer);
  });

  async function send(e: SubmitEvent) {
    e.preventDefault();
    if (busy || !text.trim()) return;
    busy = true;
    error = await onsend(text);
    busy = false;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.stopPropagation();
    onclose();
  }
</script>

<form onsubmit={send}>
  <input bind:this={input} bind:value={text} onfocus={startTyping} {onkeydown} maxlength="2000" placeholder="{project} oturumuna yaz" aria-label="{project} oturumuna yaz" />
  {#if error}<span role="alert" title={error}>{error}</span>{/if}
  <button disabled={busy || !text.trim()}>Gönder</button>
</form>

<style>
  form {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 11px;
    border: 0;
    border-radius: 10px;
    font-size: 13px;
    color: var(--text);
    background: var(--surface-2);
  }
  span {
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--red);
  }
  button {
    flex: none;
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 650;
    color: #14121c;
    background: var(--k);
  }
  button:disabled {
    opacity: 0.55;
  }
</style>
