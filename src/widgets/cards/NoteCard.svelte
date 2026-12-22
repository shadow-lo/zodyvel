<script lang="ts">
  // Not widget'ı: metin kartın üstünde yazılır; Ayarlar › Saat'taki notla aynıdır. Yazma durunca ve kutudan çıkınca
  // kaydedilir. Yazarken gelen ayar olayı taslağı ezmez. Yazı kısaysa büyür, uzunsa küçülür.
  import { onDestroy } from 'svelte';
  import Frame from '../Frame.svelte';
  import { saveNote, typing, wd } from '../data.svelte';

  /** Rust settings.rs MAX_NOTE. */
  const MAX = 280;
  let draft = $state<string | null>(null);
  let focused = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const text = $derived(draft ?? wd.note);
  const lines = $derived(text.split('\n').length);
  const size = $derived(text.length > 150 || lines > 6 ? '' : text.length > 60 || lines > 3 ? 'mid' : 'big');

  async function save() {
    clearTimeout(timer);
    if (draft === null || draft.trim() === wd.note) return;
    await saveNote(draft);
  }
  function input(e: Event) {
    draft = (e.currentTarget as HTMLTextAreaElement).value;
    clearTimeout(timer);
    timer = setTimeout(() => void save(), 900);
  }
  async function blur() {
    focused = false;
    typing.onblur();
    const was = draft;
    await save();
    // Kaydederken yeniden yazılmaya başlandıysa taslak kalır.
    if (draft === was) draft = null;
  }
  onDestroy(() => void save());
</script>

<Frame id="note" bare>
  <textarea class={size} maxlength={MAX} placeholder="Bir şey yaz" aria-label="Not" value={text} oninput={input} onpointerdown={typing.onpointerdown} onfocus={() => (focused = true)} onblur={blur}></textarea>
  {#if focused && text.length > MAX - 60}<small class="left">{MAX - text.length}</small>{/if}
</Frame>

<style>
  textarea {
    --row: 19px;
    /* Tam satırlar: altta yarım satır kalmaz (32: iç boşluk). */
    height: round(down, 100cqh - 32px, var(--row));
    width: 100%;
    box-sizing: border-box;
    resize: none;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font:
      400 14px / var(--row) 'Segoe UI Variable Display',
      'Segoe UI',
      system-ui,
      sans-serif;
    letter-spacing: -0.005em;
    scrollbar-width: none;
  }
  .left {
    position: absolute;
    right: 14px;
    bottom: 8px;
    padding: 0 4px;
    background: var(--w-bg);
    font-variant-numeric: tabular-nums;
  }
  .mid {
    --row: 21px;
    font-size: 16px;
  }
  .big {
    --row: 24px;
    font-size: 18px;
  }
  @container w (min-width: 260px) {
    textarea {
      --row: 21px;
      font-size: 16px;
    }
    .mid {
      --row: 25px;
      font-size: 19px;
    }
    .big {
      --row: 30px;
      font-size: 23px;
    }
  }
  @container w (min-width: 260px) and (min-height: 250px) {
    textarea {
      --row: 28px;
      font-size: 21px;
    }
    .mid {
      --row: 34px;
      font-size: 26px;
    }
    .big {
      --row: 42px;
      font-size: 32px;
    }
  }
</style>
