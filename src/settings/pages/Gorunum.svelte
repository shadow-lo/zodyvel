<script lang="ts">
  // Görünüm: tema (adanın düzeni), renkler, dil, animasyon, karakterler. Seçim hemen adaya da uygulanır. Alanlar:
  // appearance.layout, theme, surface, glass; rengi kendinden olan temada (Piksel) onların yerine pixelTone.
  import { READY } from '../../lib/i18n';
  import { motionLevel, osReducedMotion, setMotion } from '../../lib/motion';
  import { pixelToneById } from '../../lib/pixel';
  import { data } from '../../lib/store.svelte';
  import { LAYOUTS, SURFACES, THEMES, layoutById, surfaceById, themeById, themeOf } from '../../lib/theme';
  import type { MotionLevel } from '../../lib/types';
  import Character from '../../mascot/Character.svelte';
  import { CHARACTERS, type CharacterId } from '../../mascot/characters';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const MOTIONS: { id: MotionLevel; name: string }[] = [{ id: 'full', name: 'Tam' }, { id: 'less', name: 'Az' }, { id: 'off', name: 'Kapalı' }];
  const GLASS = [{ id: true, name: 'Cam' }, { id: false, name: 'Düz' }];
  const osReduce = osReducedMotion();
  const motion = $derived(motionLevel(data.settings.island));

  const current = $derived(data.settings.appearance);
  const island = $derived(surfaceById(current.surface).island);
  const accent = $derived(themeById(current.theme));
  const layout = $derived(layoutById(current.layout));
  const def = $derived(themeOf(current.layout));
  /** Seçili Piksel rengi: kartın küçük resmi ve "Piksel rengi" satırı. */
  const pixel = $derived(pixelToneById(current.pixelTone));
  const crew = Object.entries(CHARACTERS) as [CharacterId, (typeof CHARACTERS)[CharacterId]][];
</script>

<Group>
  <Row id="gorunum.tema" wide>
    <div class="layouts" role="radiogroup" aria-label="Tema" style:--a={accent.accent} style:--a2={accent.accent2} style:--isl={island}>
      {#each LAYOUTS as l (l.id)}
        <button class="layout" title={l.note} class:on={layout.id === l.id} role="radio" aria-checked={layout.id === l.id} onclick={() => update(n => (n.appearance.layout = l.id))}>
          <span class="pv {l.id}" class:flat={themeOf(l.id).groups === 'flat'} style:--pa={pixel.accent} style:--psky={pixel.sky[1]} style:--pdot="rgb({pixel.dot} / 0.16)" style:--pglow="rgb({pixel.glow} / 0.5)" aria-hidden="true">
            <span class="isl">
              {#if l.id === 'zody'}
                <i class="eye"></i><i class="card"></i>
              {:else if l.id === 'clock'}
                <i class="big"></i><i class="c1"></i><i class="c2"></i>
              {:else if l.id === 'sade'}
                <i class="t0"></i><i class="t1"></i><i class="t2"></i><i class="t3"></i><i class="t4"></i><i class="l1"></i><i class="l2"></i>
              {:else if l.id === 'tabs' || l.id === 'pixel'}
                <i class="t0"></i><i class="t1"></i><i class="t2"></i><i class="t3"></i><i class="t4"></i><i class="t5"></i><i class="pa"></i><i class="pb"></i>
              {:else}
                <i class="tabs"></i><i class="s1"></i><i class="s2"></i><i class="s3"></i><i class="det"></i>
              {/if}
            </span>
          </span>
          <span class="name">{l.name}{#if l.fresh}<em class="new">YENİ</em>{/if}</span>
        </button>
      {/each}
    </div>
  </Row>
  {#if def.tone}
    <Row id="gorunum.piksel-rengi">
      <span class="seg" role="radiogroup" aria-label="Piksel rengi">
        {#each def.tone as t (t.id)}
          <button class="px-tone" class:on={pixel.id === t.id} role="radio" aria-checked={pixel.id === t.id} title={t.note} style:--c={t.accent} onclick={() => update(n => (n.appearance.pixelTone = t.id))}><i aria-hidden="true"></i>{t.name}</button>
        {/each}
      </span>
    </Row>
  {:else}
    <Row id="gorunum.renk">
      <span class="sws" role="radiogroup" aria-label="Vurgu rengi">
        {#each THEMES as t (t.id)}
          <button class:on={current.theme === t.id} role="radio" aria-checked={current.theme === t.id} aria-label={t.name} title="{t.name} · {t.note}" style:--c={t.accent} onclick={() => update(n => (n.appearance.theme = t.id))}></button>
        {/each}
      </span>
    </Row>
    <Row id="gorunum.ada-rengi">
      <Seg label="Ada rengi" options={SURFACES} value={current.surface} onpick={v => update(n => (n.appearance.surface = v))} />
    </Row>
    {#if def.glass}
      <Row id="gorunum.ada-zemini">
        <Seg label="Ada zemini" options={GLASS} value={current.glass !== false} onpick={v => update(n => (n.appearance.glass = v))} />
      </Row>
    {/if}
  {/if}
  {#if current.layout === 'cockpit'}
    <Row id="gorunum.adin" help={`Kokpit selamında: "İyi akşamlar, ${current.name.trim() || 'adın'}". Boş bırakabilirsin.`}>
      <input class="tf" type="text" maxlength="24" placeholder="Ad" aria-label="Selamdaki adın" value={current.name} onchange={e => update(n => (n.appearance.name = e.currentTarget.value.trim()))} />
    </Row>
  {/if}
</Group>

<Group>
  <Row id="gorunum.dil">
    <select class="pick" aria-label="Arayüz dili" value={data.settings.language ?? 'tr'} onchange={e => update(n => (n.language = e.currentTarget.value))}>
      <option value="auto">Windows ile aynı</option>
      {#each READY as l (l.id)}<option value={l.id} lang={l.id}>{l.name}</option>{/each}
    </select>
  </Row>
  <Row id="gorunum.animasyon">
    <Seg label="Animasyon" options={MOTIONS} value={motion} onpick={v => update(s => setMotion(s.island, v))} />
    {#snippet below()}{#if osReduce && motion === 'full'}<span class="warn">Windows animasyonları kapalı: Az uygulanıyor</span>{/if}{/snippet}
  </Row>
  <Row id="gorunum.tatli-zodyler" checked={!!current.cuteZody} onchange={v => update(n => (n.appearance.cuteZody = v))} />
  {#if current.cuteZody}
    <!-- Kimin kim olduğu: durağan çizim, hareket yok. -->
    <div class="sub crew">
      {#each crew as [id, c] (id)}<span><Character {id} size={44} /><small>{c.name}</small></span>{/each}
    </div>
  {/if}
</Group>

<style>
  .crew {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(70px, 1fr));
    gap: 6px;
  }
  .crew span {
    display: grid;
    justify-items: center;
    gap: 5px;
    min-width: 0;
  }
  .crew small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  /* Tema kartı: düzenin küçük resmi (masaüstünün üstünden sarkan ada). Renkler seçili renk tonundan (--a vurgu,
     --isl ada zemini); durum renkleri sabit. Yalnız seçimde transform/renk geçişi, boşta hareket yok. */
  .layouts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
    width: 100%;
  }
  .layout {
    border-radius: 12px;
    background: var(--surface-2);
    padding: 9px 9px 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    text-align: left;
  }
  .layout:hover {
    background: var(--surface-3);
  }
  .layout.on {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .pv {
    height: 78px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--a) 9%, #1c1e27);
    box-shadow: inset 0 0 0 1px var(--wa-5);
    display: flex;
    justify-content: center;
    overflow: hidden;
  }
  .isl {
    position: relative;
    width: 82%;
    height: 66px;
    border-radius: 0 0 13px 13px;
    background: var(--isl);
    box-shadow: 0 6px 14px var(--ka-35);
  }
  .isl i {
    position: absolute;
    display: block;
    border-radius: 4px;
    background: var(--wa-10);
  }
  /* Zody: küçük hap ve altında mini AI kartı. */
  .zody .eye {
    left: 42%;
    top: 5px;
    width: 16%;
    height: 9px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--a);
    background: transparent;
  }
  .zody .card {
    left: 10%;
    top: 20px;
    width: 80%;
    height: 36px;
    border-radius: 7px;
    background: #14161d;
    border-left: 3px solid var(--a);
  }
  /* Sekmeler (T2): üstte tek sıra küçük kare simgeler (ilki vurgulu), altında iki panel. */
  .pv.flat .t0,
  .pv.flat .t1,
  .pv.flat .t2,
  .pv.flat .t3,
  .pv.flat .t4,
  .pv.flat .t5 {
    top: 5px;
    width: 7%;
    height: 8px;
    border-radius: 2.5px;
  }
  .pv.flat .t0 {
    left: 26%;
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--a);
  }
  .pv.flat .t1 { left: 34.5%; }
  .pv.flat .t2 { left: 43%; }
  .pv.flat .t3 { left: 51.5%; }
  .pv.flat .t4 { left: 60%; }
  .pv.flat .t5 { left: 68.5%; }
  .pv.flat .pa,
  .pv.flat .pb {
    top: 20px;
    height: 36px;
    border-radius: 6px;
    background: #14161d;
  }
  .pv.flat .pa {
    left: 8%;
    width: 48%;
  }
  .pv.flat .pb {
    left: 60%;
    width: 32%;
  }
  /* Piksel: aynı düzen, küçük kareli koyu zeminde; seçili sekme ışıklı. */
  .pv.pixel .isl {
    background:
      conic-gradient(from 270deg at 2px 2px, var(--pdot) 90deg, transparent 0) 0 0 / 5px 5px,
      var(--psky);
  }
  .pv.pixel .isl i {
    border-radius: 1.5px;
  }
  .pv.pixel .t0 {
    background: color-mix(in srgb, var(--pa) 45%, transparent);
    box-shadow:
      inset 0 0 0 1px var(--pa),
      0 0 7px var(--pglow);
  }
  .pv.pixel .pa,
  .pv.pixel .pb {
    background: color-mix(in srgb, var(--pa) 10%, var(--psky));
  }
  /* Sade: aynı çubuk, küçük ada, kart yerine iki satır. */
  .pv.sade .isl {
    width: 58%;
    height: 42px;
  }
  .pv.sade .l1,
  .pv.sade .l2 {
    left: 12%;
    top: 20px;
    width: 76%;
    height: 5px;
    border-radius: 2.5px;
  }
  .pv.sade .l2 {
    top: 29px;
    width: 52%;
  }
  .px-tone {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .px-tone i {
    width: 8px;
    height: 8px;
    border-radius: 1.5px;
    background: var(--c);
  }
  /* Saat: solda büyük saat, sağda iki kart. */
  .clock .big {
    left: 8%;
    top: 10px;
    width: 38%;
    height: 46px;
    background: color-mix(in srgb, var(--a) 22%, #24262f);
  }
  .clock .c1,
  .clock .c2 {
    left: 52%;
    width: 40%;
    height: 20px;
  }
  .clock .c1 {
    top: 10px;
  }
  .clock .c2 {
    top: 36px;
  }
  /* Kokpit: üstte sayfa satırı, solda oturumlar (durum renkleriyle), sağda seçili oturum. */
  .cockpit .tabs {
    left: 6%;
    top: 5px;
    width: 88%;
    height: 6px;
    background: var(--wa-14);
  }
  .cockpit .s1,
  .cockpit .s2,
  .cockpit .s3 {
    left: 6%;
    width: 30%;
    height: 10px;
  }
  .cockpit .s1 {
    top: 17px;
    background: color-mix(in srgb, var(--st-approval) 70%, transparent);
  }
  .cockpit .s2 {
    top: 31px;
    background: color-mix(in srgb, var(--a) 70%, transparent);
  }
  .cockpit .s3 {
    top: 45px;
  }
  .cockpit .det {
    left: 40%;
    top: 17px;
    width: 54%;
    height: 38px;
    background: #14161d;
  }
  .name {
    text-align: center;
    font-weight: 600;
    font-size: var(--fs-13);
  }
  .new {
    font-style: normal;
    font-size: 9.5px;
    font-weight: 650;
    color: var(--on-accent);
    background: var(--accent);
    padding: 2px 5px;
    border-radius: 5px;
    margin-left: 6px;
    vertical-align: 1px;
  }
  .sws {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .sws button {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--c);
  }
  .sws .on {
    box-shadow:
      0 0 0 2px var(--bg),
      0 0 0 4px var(--c);
  }
</style>
