<script lang="ts">
  // Not: Ayarlar'daki ve masaüstündeki notla aynı metin. Yazma durunca, kutudan çıkınca ve menü kapanınca kaydedilir.
  // Yazarken gelen ayar olayı taslağı ezmez. Metin hiçbir yere günlüklenmez.
  import { onDestroy } from 'svelte';
  import { saveNote, sd } from './data.svelte';

  /** Rust settings.rs MAX_NOTE. */
  const MAX = 280;
  const SAVE_MS = 900;
  let draft = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const text = $derived(draft ?? sd.memo);

  async function save() {
    clearTimeout(timer);
    if (draft === null || draft.trim() === sd.memo) return;
    await saveNote(draft);
  }
  function input(e: Event) {
    draft = (e.currentTarget as HTMLTextAreaElement).value;
    clearTimeout(timer);
    timer = setTimeout(() => void save(), SAVE_MS);
  }
  async function blur() {
    const was = draft;
    await save();
    // Kaydederken yeniden yazılmaya başlandıysa taslak kalır.
    if (draft === was) draft = null;
  }
  onDestroy(() => void save());
</script>

<textarea data-note maxlength={MAX} spellcheck="false" placeholder="Aklındakini yaz" aria-label="Not" value={text} oninput={input} onblur={blur}></textarea>

<style>
  textarea {
    flex: 1;
    width: 100%;
    min-height: 0;
    padding: 0;
    border: 0;
    outline: none;
    resize: none;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 14px;
    line-height: 1.45;
    user-select: text;
    scrollbar-width: none;
  }
  textarea::placeholder {
    color: var(--text-3);
  }
</style>
