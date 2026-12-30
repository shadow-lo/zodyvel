<script lang="ts">
  // Dilimli yuvarlak. Merkezi, içine konduğu kutunun (0, 0) noktasıdır; fare ve klavye olaylarını dışarısı RingState'e verir.
  //
  // Her dilim kendi <svg>'sidir: açılış hareketi (transform/opacity) ekran kartında döner, dilimler yeniden boyanmaz.
  // Menü kapalıyken de ağaç durur, böylece açılışta kurulacak bir şey kalmaz.
  import './ring.css';
  import { angle, arc, at, BOX, chevron, flat, half, ICON_R, R, SUB_HALF, subAngles, turn, wedge } from './geometry';
  import Icon from './Icon.svelte';
  import { RING_THEMES } from './themes';
  import type { RingItem, RingThemeId, RingView } from './types';
  import Zody from './Zody.svelte';

  /** `vars`: temanın CSS değişkenlerinden değişenler. */
  let { ring, theme, vars, title, idle }: { ring: RingView; theme: RingThemeId; vars?: Record<string, string>; title: string; idle: string } = $props();

  const look = $derived(RING_THEMES[theme]);
  const count = $derived(ring.items.length);
  const round = $derived(look.slice === 'round');
  const uid = $props.id();
  const mid = BOX / 2;

  const outer = $derived.by(() => {
    const parent = ring.items[ring.sub];
    const group = parent?.items;
    if (!group?.length) return null;
    const angles = subAngles(angle(ring.sub, count), group.length);
    const [a0, a1] = [angles[0]! - SUB_HALF, angles.at(-1)! + SUB_HALF];
    const pad = 5 / ICON_R.out;
    return {
      group,
      angles,
      color: parent!.color,
      plate: round ? wedge(R.out0 - 3, R.out1 + 5, a0 - pad, a1 + pad, 0, 16) : flat(R.out0, R.out1, a0, a1),
      center: (group.length - 1) / 2,
    };
  });

  /** Bakılan yön, derece; yön değişince gösterge kısa yoldan döner. */
  let last = 0;
  const pointer = $derived.by(() => {
    if (ring.sel < 0) return null;
    const a = outer && ring.subSel >= 0 ? outer.angles[ring.subSel]! : angle(ring.sel, count);
    return (last = turn(last, (a * 180) / Math.PI));
  });
  /** Seçim kalkınca gösterge yerinde solar. */
  const needle = $derived(pointer ?? last);
</script>

{#snippet slice(it: RingItem, r0: number, r1: number, a: number, w: number, color: string, order: number, on: boolean, key: string)}
  {@const d = round ? wedge(r0, r1, a - w, a + w) : flat(r0, r1, a - w, a + w)}
  {@const fill = `${uid}-${key}`}
  <svg class="box wa" viewBox="0 0 {BOX} {BOX}" aria-hidden="true" style:--i={order}>
    <g class="wg {it.mark ?? ''}" class:sel={on} style:--c={color} style:--ox="{(Math.cos(a) * 5).toFixed(2)}px" style:--oy="{(Math.sin(a) * 5).toFixed(2)}px">
      <path class="wd" class:far={r0 > R.in} {d} />
      {#if round}
        <radialGradient id={fill} gradientUnits="userSpaceOnUse" cx={mid} cy={mid} r={r1}>
          <stop class="s0" offset={r0 / r1} /><stop class="s1" offset=".86" /><stop class="s2" offset="1" />
        </radialGradient>
        <path class="wo" {d} fill="url(#{fill})" />
      {:else}
        <path class="wo" {d} />
      {/if}
      {#if it.items?.length || it.more}
        {#if round}<path class="chev" d="M-2 -4.5L2.5 0L-2 4.5z" transform={chevron(a)} />{:else}<path class="tick" d={arc(r1 - 7, a, 0.09)} />{/if}
      {/if}
    </g>
  </svg>
{/snippet}

{#snippet cell(it: RingItem, r: number, a: number, color: string, order: number, on: boolean, where: 'in' | 'out')}
  <div
    class="it {where} {it.mark ?? ''}"
    class:sel={on}
    style:--x="{(Math.cos(a) * r).toFixed(1)}px"
    style:--y="{(Math.sin(a) * r).toFixed(1)}px"
    style:--ux={Math.cos(a).toFixed(3)}
    style:--uy={Math.sin(a).toFixed(3)}
    style:--c={color}
    style:--tint={it.tile ?? null}
    style:--i={order}
  >
    <div class="b">
      <div class="g">
        <Icon name={it.icon} tile={it.tile} image={it.image} kind={look.icons} />
        {#if it.status}<span class="st {it.status}" class:n={!!it.badge}>{it.badge || ''}</span>{/if}
      </div>
      <span class="lb">{it.name}</span>
    </div>
  </div>
{/snippet}

<div class="ring t-{theme}" class:open={ring.open} class:ready={ring.ready} class:sub-open={!!outer} class:has={ring.sel >= 0} style={Object.entries(vars ?? {}).map(([name, value]) => `${name}:${value}`).join(';')}>
  <svg width="0" height="0" class="defs" aria-hidden="true">
    <defs>
      <radialGradient id="ring-kara" gradientUnits="userSpaceOnUse" cx={mid} cy={mid} r="190">
        <stop offset=".4" stop-color="#0d0d13" /><stop offset=".8" stop-color="#191922" /><stop offset="1" stop-color="#262632" />
      </radialGradient>
      <radialGradient id="ring-kara-far" gradientUnits="userSpaceOnUse" cx={mid} cy={mid} r="288">
        <stop offset=".69" stop-color="#121219" /><stop offset="1" stop-color="#252531" />
      </radialGradient>
      <pattern id="ring-dots" width="5" height="5" patternUnits="userSpaceOnUse">
        <rect width="5" height="5" fill="var(--dot-bg)" /><rect x="1.5" y="1.5" width="1.7" height="1.7" fill="var(--dot)" />
      </pattern>
    </defs>
  </svg>

  {#key ring.items[ring.sub]?.id}
    {#if outer}
      <div class="far-ring">
        <svg class="box wa plate" viewBox="0 0 {BOX} {BOX}" aria-hidden="true" style:--i={0}><path d={outer.plate} /></svg>
        {#each outer.group as it, j (it.id)}
          {@render slice(it, R.out0, R.out1, outer.angles[j]!, SUB_HALF, outer.color, Math.abs(j - outer.center), j === ring.subSel, `o${j}`)}
        {/each}
        {#each outer.group as it, j (it.id)}
          {@render cell(it, ICON_R.out, outer.angles[j]!, outer.color, Math.abs(j - outer.center), j === ring.subSel, 'out')}
        {/each}
      </div>
    {/if}
  {/key}

  <div class="near-ring">
    <div class="disc"></div>
    {#each ring.items as it, i (it.id)}
      {@render slice(it, R.hub, R.in, angle(i, count), half(count), it.color, i, i === ring.sel, `i${i}`)}
    {/each}
    <svg class="box" viewBox="0 0 {BOX} {BOX}" aria-hidden="true">
      <circle class="core" cx={mid} cy={mid} r={round ? R.hub - 7 : R.hub - 5} />
      <path
        class="ptr"
        d="M{at(R.hub - 1.5, -0.2).join(' ')}A{R.hub} {R.hub} 0 0 1 {at(R.hub - 1.5, 0.2).join(' ')}"
        style:transform="rotate({needle}deg)"
        style:--pc={ring.items[ring.sel]?.color ?? null}
      />
    </svg>
    {#each ring.items as it, i (it.id)}
      {@render cell(it, ICON_R.in, angle(i, count), it.color, i, i === ring.sel, 'in')}
    {/each}
    <div class="hub">
      <Zody kind={look.icons} look={pointer} />
      <div class="nm">{ring.current?.name ?? title}</div>
      <div class="nt" class:msg={!!ring.message} role="status">{ring.message ?? ring.current?.note ?? idle}</div>
    </div>
  </div>
</div>
