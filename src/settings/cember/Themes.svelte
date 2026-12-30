<script lang="ts">
  // Menünün teması: küçük önizlemeli üç seçenek. Halkanın kendisi de seçilen temaya hemen geçer.
  import { ringLook } from '../../cember/look';
  import { data } from '../../lib/store.svelte';
  import type { RingThemeChoice } from '../../lib/types';
  import { angle, flat, half, R, wedge } from '../../ring/geometry';
  import { update } from '../state.svelte';

  const THEMES: { id: RingThemeChoice; name: string; note: string }[] = [
    { id: 'same', name: 'Zodyvel ile aynı', note: 'Piksel temasında Piksel, diğerlerinde Kara' },
    { id: 'kara', name: 'Kara', note: 'Siyah zemin, renkli seçim' },
    { id: 'piksel', name: 'Piksel', note: 'Noktalı zemin, kare simgeler' },
  ];
  const COUNT = 8;
  const slices = (cut: typeof wedge | typeof flat) => Array.from({ length: COUNT }, (_, i) => cut(R.hub, R.in, angle(i, COUNT) - half(COUNT), angle(i, COUNT) + half(COUNT)));
  const SHAPES = { kara: slices(wedge), piksel: slices(flat) };

  const chosen = $derived(data.settings.appearance.ringTheme ?? 'same');
  const set = (id: RingThemeChoice) => update(s => (s.appearance.ringTheme = id));

  function onkeydown(e: KeyboardEvent) {
    const by = ['ArrowRight', 'ArrowDown'].includes(e.key) ? 1 : ['ArrowLeft', 'ArrowUp'].includes(e.key) ? -1 : 0;
    if (!by) return;
    e.preventDefault();
    const next = THEMES[(THEMES.findIndex(t => t.id === chosen) + by + THEMES.length) % THEMES.length]!.id;
    void set(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-theme-id="${next}"]`)?.focus();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="themes" role="radiogroup" aria-label="Çember menünün teması" {onkeydown}>
  {#each THEMES as t (t.id)}
    {@const look = ringLook({ ...data.settings.appearance, ringTheme: t.id })}
    {@const on = chosen === t.id}
    <button role="radio" aria-checked={on} data-theme-id={t.id} tabindex={on ? 0 : -1} onclick={() => set(t.id)}>
      <svg class={look.theme} viewBox="98 98 404 404" aria-hidden="true" style={Object.entries(look.vars).map(([name, value]) => `${name}:${value}`).join(';')}>
        <circle class="disc" cx="300" cy="300" r="195" />
        {#each SHAPES[look.theme] as d, i (i)}<path {d} class:on={i === 1} />{/each}
        <circle class="core" cx="300" cy="300" r="71" />
      </svg>
      <strong>{t.name}</strong>
      <small>{t.note}</small>
    </button>
  {/each}
</div>

<style>
  .themes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    padding: 12px 18px 18px;
  }
  button {
    padding: 12px 10px;
    border-radius: 14px;
    background: var(--surface-2);
    box-shadow: inset 0 0 0 1px var(--line);
    color: var(--text-2);
    text-align: center;
  }
  button:hover {
    background: var(--surface-3);
  }
  [aria-checked='true'] {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  strong,
  small {
    display: block;
  }
  strong {
    color: var(--text);
    font-size: var(--fs-13-5);
    font-weight: 600;
  }
  small {
    font-size: var(--fs-11);
  }
  svg {
    display: block;
    width: 92px;
    height: 92px;
    margin: 0 auto 8px;
  }
  .kara .disc {
    fill: #050508;
    stroke: rgb(255 255 255 / 0.13);
  }
  .kara path {
    fill: #1f1f29;
  }
  .kara .on {
    fill: #ffb65c;
  }
  .kara .core {
    fill: #000;
    stroke: rgb(255 255 255 / 0.16);
  }
  .piksel .disc,
  .piksel .core {
    fill: var(--dot-bg, #11152a);
  }
  .piksel path {
    fill: var(--dot, #2b335c);
    stroke: var(--rim, rgb(150 172 255 / 0.32));
    stroke-width: 2;
  }
  .piksel .on {
    fill: var(--pick, #4f62ad);
    stroke: #dfe6ff;
    stroke-width: 5;
  }
</style>
