// Kapalı adanın çentiği (Island kabuğunun parçası, DERIN 4.4): canlı haplar, ses göstergesi, Uzaktan Kontrol
// kartı, ara boy ve mini pencere. Durumu IslandShell üzerinden diğer parçalarla paylaşır.
import { untrack } from 'svelte';
import { seconds, tickSeconds } from '../../lib/seconds.svelte';
import { call } from '../../lib/ipc';
import { data } from '../../lib/store.svelte';
import { defaultSettings, type Battery, type VolumeOsd } from '../../lib/types';
import { CHARGE_H, CHARGE_HOLD_MS, CHARGE_W, chargeMoment, type ChargeView } from '../../lib/charge';
import {
  FINISH_SIZE,
  meterItems,
  MINI_SIZE,
  miniFor,
  minimalPrefs,
  miniHeight,
  NOTCH_H,
  notchShown,
  notchView,
  notchWidth,
  OSD_H,
  OSD_W,
  PEEK_H,
  type NotchTarget,
} from '../../lib/live';
import { dotStep, dotTarget, dotWake, DOTS_START, type DotMachine, type DotState } from '../../lib/dots';
import { dotLimits } from '../../lib/limits';
import { themeOf } from '../../lib/theme';
import { remote } from '../../lib/remote.svelte';
import { remoteSize, remoteView } from '../../lib/remote';
import { CARD_W, cardHeight } from '../../lib/privacy';
import { privacyUses } from '../../lib/privacy.svelte';
import type { IslandShell } from './shell.svelte';

const OSD_HOLD_MS = 1500;
/** Mikrofon/kamera kartının hapa ve adanın kenarına uzaklığı. */
export const PV_GAP = 6;
export const PV_EDGE = 8;
/** Ses göstergesi ve şarj kapsülü köşedeki nokta için bu kadar uzar: yazıya binmesin. */
export const PV_ROOM = 12;

export class NotchState {
  #s: IslandShell;
  // Canlı çentik (Faz 4, lib/live.ts): olay yoksa süren etkinlik (Zodymetre, AI çalışıyor, müzik) çentikte
  // kalır (Ayarlar › Bildirimler › Çentik). Saniyelik saat yalnız Zodymetre çalışırken ve ada kapalıyken
  // ilerler; başka her durumda dakikalık sayaç (data.minute) yeter.
  prefs = $derived(data.settings.notch ?? defaultSettings.notch);
  // Minimal mod (Bildirimler, 4.12.2026): çentik yalnız Zody; her etkinlik gösterilir, saniyelik sayaç yok.
  minimal = $derived(this.prefs.minimal === true);
  /** Yazısız ya da tek kısa yazılı çentik (Minimal mod, Sade): ara boy, mini pencere ve saniyelik sayaç yok. */
  plain = $derived.by(() => this.minimal || this.#s.compact);
  viewPrefs = $derived(this.minimal ? minimalPrefs(this.prefs) : this.prefs);
  timerTicks = $derived.by(() =>
    !this.plain &&
      !this.#s.dock &&
      this.prefs.live &&
      ((this.prefs.timer && this.#s.ctx.meters.some(m => m.endsAt !== null)) || (this.prefs.mode && this.#s.ctx.modeRun?.endsAt != null)),
  );
  liveNow = $derived(seconds.now);
  // Ara boy ya da mini pencerede açık hapın anahtarı (Cursor.notchHover).
  peekKey = $state<string | null>(null);
  view = $derived.by(() => {
    const view = notchView({
      notice: this.#s.notices.notchNotice,
      prefs: this.viewPrefs,
      agents: this.#s.ctx.agents,
      meters: this.#s.ctx.meters,
      mode: this.#s.ctx.modeRun ? { run: this.#s.ctx.modeRun, def: this.#s.ctx.modeDef } : null,
      music: this.#s.ctx.music,
      now: Math.max(this.liveNow, data.minute),
      hold: this.peekKey,
      pausedMeters: data.pausedMeters,
      pausedAt: data.musicPausedAt,
      aiFirst: this.#s.flat && !this.plain,
      // Arama sürerken boştaki ada gizlenmez: yan hap tek başına kalmasın.
      privacy: this.#s.privacy !== null || this.#s.calls.list.length > 0 || this.#s.calls.ringing.length > 0,
    });
    // Ada Dock'ta: süren etkinlik ve boştaki Zody çizilmez (Dock'taki Zody gösterir); bekleyen olay, "n sırada" ve
    // mikrofon/kamera noktası kalır.
    return this.#s.dock ? { ...view, lead: null, bubbles: [], idle: !view.notice && (this.#s.privacy !== null || (view.idle && this.#s.notices.parked > 0)) } : view;
  });
  // Ses göstergesi (Faz 10): ses tuşuna basılınca çentik kapsülü 1,5 sn ses çubuğuna döner; yalnız ada kapalıyken.
  osd = $state<VolumeOsd | null>(null);
  #osdTimer: ReturnType<typeof setTimeout> | undefined;
  osdOn = $derived.by(() => this.osd !== null && this.#s.island.level === 0);
  // Uzaktan Kontrol (Faz 14b): görev sürerken (ya da bitiş kartı açıkken) çentik kendi kartıdır. Sayaçlar yalnız
  // görev sürerken saniyede bir güncellenir; görev yokken hiçbir zamanlayıcı yoktur.
  remoteNow = $derived(seconds.now);
  remoteTicks = $derived(remote.state?.active === true && remote.state.state !== 'ended');
  remoteV = $derived(remoteView(remote.state, remote.endShown, this.remoteNow, remote.at));
  #remotePaused = false;
  remoteOn = $derived.by(() => this.remoteV !== null && this.#s.island.level === 0);
  // Şarj anı (Özellikler → Pil → Şarj anı; yalnız dizüstü): kablo takılınca/çıkınca ya da dolunca çentik kısa
  // bir an kapsül olur. Yalnız ada kapalıyken; zamanlayıcı yalnız gösterim sürerken var. Uzaktan Kontrol kartı
  // ve ses göstergesi önce gelir.
  charge = $state<ChargeView | null>(null);
  #chargeTimer: ReturnType<typeof setTimeout> | undefined;
  #fullShown = false;
  chargeOn = $derived.by(() => this.charge !== null && this.#s.island.level === 0 && !this.osdOn && !this.remoteOn);
  on = $derived(notchShown(this.view) || this.osdOn || this.remoteOn || this.chargeOn);
  // Ara boy: fare bir hapa gelince o hap genişler (Ayarlar: "Fare gelince ara boy"). Genişlik baloncuklarla
  // birlikte içerikten ölçülür; Bitiş bildirimi kendi boyundadır.
  width = $state(0);
  // Mini pencere (Faz 9, Ayarlar › Bildirimler › Çentik › "Mini pencere"): açık hap o türün mini penceresine
  // büyür; ayarda kapalı olan tür ve mod ara boyda kalır. Tek seferde tek mini pencere (peekKey tektir).
  peekTarget = $derived.by<NotchTarget | null>(() => {
    if (!this.peekKey) return null;
    if (this.peekKey === 'notice') return this.view.notice ? 'notice' : null;
    return [...this.view.bubbles, ...(this.view.lead ? [this.view.lead] : [])].find(i => i.key === this.peekKey) ?? null;
  });
  miniKind = $derived(this.peekTarget ? miniFor(this.peekTarget, this.prefs, this.view.notice) : null);
  miniTimers = $derived.by(() => this.miniKind === 'timer' ? Math.min(3, meterItems(this.#s.ctx.meters, Math.max(this.liveNow, data.minute)).length) : 0);
  /** Çentiğin kendisi; nokta kartı açıkken ada (`size`) bundan büyüktür. */
  base = $derived.by(() => {
    if (!this.on) return null;
    const room = this.#s.privacy ? PV_ROOM : 0;
    if (this.osdOn) return { w: OSD_W + room, h: OSD_H };
    if (this.chargeOn && this.charge) return { w: CHARGE_W[this.charge.kind] + room, h: CHARGE_H };
    if (this.remoteV) return remoteSize(this.remoteV);
    if (this.view.notice?.finish) return FINISH_SIZE;
    if (this.miniKind) return { w: notchWidth(Math.max(this.width, MINI_SIZE[this.miniKind].w)), h: miniHeight(this.miniKind, this.miniTimers) };
    return { w: notchWidth(this.width || 120), h: this.peekKey ? PEEK_H : NOTCH_H };
  });
  // Mikrofon/kamera kartı: fare hapın içindeki noktaya gelince hapın altında (Dock'ta üstünde) açılır; ada kartı da kapsar.
  privacyOpen = $state(false);
  privacyCard = $derived.by(() => this.privacyOpen && this.#s.privacyAt === 'pill');
  size = $derived.by(() => {
    const b = this.base;
    if (!b || !this.privacyCard) return b;
    return { w: Math.max(b.w, CARD_W + 2 * PV_EDGE), h: b.h + PV_GAP + cardHeight(privacyUses().length) + PV_EDGE };
  });
  // Gerçek bildirim (onay/bitti/not, OSD, uzaktan kontrol): uyanışı yalnız bunlar böler; boş hap ve müzik bölmez.
  urgentOn = $derived.by(() => this.#s.notices.large !== null || this.#s.stage.on || this.view.notice !== null || this.osdOn || this.remoteOn || this.chargeOn);
  // Zody Dots (Z2, lib/dots.ts): temada yeri varsa hapta Zody'nin yanında. Kokpit hapı kendi oturum
  // noktalarını çizdiği için orada gösterilmez. Durum makinesi yalnız girdiler değişince adım atar; tek
  // zamanlayıcı "bitti" gülümsemesinin bitişi içindir (bir kez). Limitler Z7'den (iki hesap, `dotsLimits`).
  dotsSlot = $derived.by(() => (this.#s.cockpitPill ? null : themeOf(this.#s.layout).dots));
  // Z7: hesap başına kalan limit (iki hesap = iki sıra); özellik kapalıysa ya da veri yoksa boş. Dakika tikinde
  // yenilenen pencere %100'e döner (yeni zamanlayıcı yok).
  dotsLimits = $derived.by<readonly (number | null)[]>(() => {
    if (!this.dotsSlot || !data.settings.features.planLimit) return [];
    void data.minute;
    return dotLimits(data.limits, Date.now());
  });
  #dotsTarget = $derived.by<DotState>(() => {
    if (!this.dotsSlot) return 'bekliyor';
    const agents = this.#s.ctx.agents;
    const running = agents.filter(a => a.status === 'running' && !a.holding);
    const { notice, fresh } = this.#s.notices;
    return dotTarget({
      approvals: this.#s.ctx.approvals.length,
      errors: agents.some(a => a.status === 'error'),
      working: running.length,
      busy: running.filter(a => a.steps.at(-1)?.state === 'now').length,
      holding: agents.filter(a => a.status === 'running' && a.holding).length,
      done: agents.some(a => a.status === 'done'),
      notice: notice && fresh ? notice.mood : null,
      asleep: data.asleep,
      limits: this.dotsLimits,
      jobs: { running: this.#s.jobs.filter(j => j.dot === 'calisiyor').length, ready: this.#s.jobs.filter(j => j.ready).length },
    });
  });
  dots = $state.raw<DotMachine>(DOTS_START);

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      if (!this.timerTicks || s.island.level > 0) return;
      return tickSeconds();
    });
    $effect(() => {
      if (!this.remoteTicks) return;
      return tickSeconds();
    });
    // Duraklama kartı geldiğinde ses (onay sesi) bir kez çalar.
    $effect(() => {
      const v = this.remoteV;
      const paused = v !== null && v.kind !== 'running' && v.kind !== 'ended';
      untrack(() => {
        if (paused && !this.#remotePaused) {
          void call('sound_play', { kind: 'attention' });
          // Duraklama kartının düğmeleri çentikte: ada açıksa (fare üstünde, sohbet) kart görünmez, 30 sn sonra görev biterdi.
          if (s.island.level > 0) s.send({ type: 'leave' });
        }
        this.#remotePaused = paused;
      });
    });
    $effect(() => {
      if (s.island.level > 0 && untrack(() => this.peekKey)) this.peekKey = null;
    });
    // Nokta söndü ya da hapın yerini başka bir şey aldı: "çıktı" olayı gelmez, kart kendisi kapanır.
    $effect(() => {
      if (s.privacyAt !== 'pill') untrack(() => (this.privacyOpen = false));
    });
    // Zody Dots: hedef değişince bir adım; "bitti" süresi dolunca bir adım daha (tek zamanlayıcı).
    $effect(() => {
      const target = this.#dotsTarget;
      untrack(() => (this.dots = dotStep(this.dots, target, Date.now())));
    });
    $effect(() => {
      const at = dotWake(this.dots);
      if (at === null) return;
      const id = setTimeout(() => (this.dots = dotStep(this.dots, untrack(() => this.#dotsTarget), Date.now())), Math.max(0, at - Date.now()));
      return () => clearTimeout(id);
    });
    // Açık hap çentikten kalktı (tur bitti, şarkı değişti, Zodymetre bitti): ara boy/mini pencere de kapanır.
    $effect(() => {
      if (this.peekKey && !this.peekTarget) untrack(() => (this.peekKey = null));
    });
  }

  volumeOsd = (next: VolumeOsd) => {
    if (!data.settings.island.volumeOsd) return;
    this.osd = next;
    clearTimeout(this.#osdTimer);
    this.#osdTimer = setTimeout(() => (this.osd = null), OSD_HOLD_MS);
  };

  /** Pil değişti (Rust güç olayı; yoklama yok). An gösterildiyse `true` döner: takma/çıkarma kısa notu
   *  ikinci kez çıkmasın. Özellik kapalıyken hiçbir şey tutulmaz. */
  chargeChanged = (before: Battery | null, after: Battery | null): boolean => {
    if (after && !after.plugged) this.#fullShown = false;
    if (!data.settings.features.chargeMoment || this.#s.onlyAi) return false;
    const next = chargeMoment(before, after, Date.now(), this.#fullShown);
    if (!next) return false;
    if (next.kind === 'full') this.#fullShown = true;
    if (this.#s.island.level > 0) return true;
    this.charge = next;
    clearTimeout(this.#chargeTimer);
    this.#chargeTimer = setTimeout(() => (this.charge = null), CHARGE_HOLD_MS[next.kind]);
    return true;
  };
}
