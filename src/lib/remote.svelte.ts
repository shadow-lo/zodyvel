// Uzaktan Kontrol arayüz durumu (Faz 14b). Rust'tan gelen durum ve bilgi; bitiş kartı END_HOLD_MS sonra kalkar
// (fare üstündeyken kalkmaz). Dinleyiciler yalnız ada penceresinde kurulur; Uzaktan Kontrol kapalıyken olay gelmez.
import { call, inTauri, on } from './ipc';
import { END_HOLD_MS, type RemoteInfo, type RemoteState } from './remote';

export const remote = $state({
  info: null as RemoteInfo | null,
  state: null as RemoteState | null,
  /** Durumun geldiği an (sayaçlar buradan sayar). */
  at: 0,
  /** Bitiş kartı çentikte mi. */
  endShown: false,
  /** Fare bitiş kartının üstünde. */
  holding: false,
});

let endTimer: ReturnType<typeof setTimeout> | undefined;

function scheduleEnd() {
  clearTimeout(endTimer);
  endTimer = setTimeout(async () => {
    // Fare "çıktı" olayı bazen ulaşmaz: üstünde sanılan imlecin gerçek yeri sorulur, kart süresiz kalmasın.
    if (remote.holding && (!inTauri || (await call<boolean>('island_pointer_inside')))) {
      if (inTauri && remote.endShown) scheduleEnd();
      return;
    }
    dismissEnd();
  }, END_HOLD_MS);
}

function apply(next: RemoteState) {
  const wasEnded = remote.state?.state === 'ended';
  remote.state = next;
  remote.at = Date.now();
  if (next.state === 'ended' && !wasEnded) {
    remote.endShown = true;
    scheduleEnd();
  } else if (next.state !== 'ended') {
    dismissEnd();
  }
}

/** Fare bitiş kartına girdi/çıktı: çıkınca kısa bir süre sonra kapanır. */
export function holdEnd(hold: boolean) {
  remote.holding = hold;
  if (!hold && remote.endShown) scheduleEnd();
}

/** Bitiş kartını hemen kapatır ("Tamam"). Kart fare altındayken kalkınca "çıktı" olayı gelmez: tutma da bırakılır. */
export function dismissEnd() {
  clearTimeout(endTimer);
  remote.holding = false;
  remote.endShown = false;
}

export async function loadRemoteInfo() {
  remote.info = (await call<RemoteInfo>('remote_info')) ?? null;
}

/** Ada penceresi: durum ve bilgi olaylarını dinler, ilk bilgiyi ve (açık bir görev varsa) durumu okur. */
export function watchRemote(): () => void {
  void loadRemoteInfo();
  void call<RemoteState>('remote_state').then(s => {
    if (s?.active) apply(s);
  });
  const stops = [
    on<RemoteState>('remote://state', apply),
    on<RemoteInfo>('remote://info', info => (remote.info = info)),
    on('access://changed', () => void loadRemoteInfo()),
    on('settings://changed', () => void loadRemoteInfo()),
  ];
  return () => {
    clearTimeout(endTimer);
    stops.forEach(stop => stop());
  };
}

export const remoteStop = () => call('remote_stop');
export const remoteResume = () => call('remote_resume');
export const remoteAllowApp = () => call('remote_allow_app');
export const remoteConfirmCard = () => call('remote_confirm_card');
