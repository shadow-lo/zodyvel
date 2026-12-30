// Mikrofon ve kamera noktasının canlı hâli: Rust'ın bildirdiği kullanımlar ve sönme gecikmesi. Tek zamanlayıcı yalnız
// bir kullanım biterken kurulur; boşta hiçbir şey çalışmaz.
import { withoutCalls } from './calls';
import { liveCalls } from './calls.svelte';
import { call, on } from './ipc';
import { privacyState, step, sweep, sweepAt, type HeldUse, type PrivacyState, type PrivacyUse } from './privacy';
import { data } from './store.svelte';

let held = $state.raw<HeldUse[]>([]);
let timer: ReturnType<typeof setTimeout> | undefined;
/** Noktanın yandığı an: yalnız yeni yanan nokta belirme animasyonu oynatır. */
let litAt = 0;

/** Ayar kapatılınca nokta gecikmesiz söner. Yan hapta görünen Discord ve WhatsApp araması için ayrıca yanmaz. */
export const privacyUses = (): readonly HeldUse[] => (data.settings.island.privacyDot === false ? [] : withoutCalls(held, liveCalls()));
export const privacyTone = (): PrivacyState | null => privacyState(privacyUses());
export const privacyLitAt = () => litAt;

function put(next: HeldUse[]) {
  if (!held.length && next.length) litAt = Date.now();
  held = next;
  clearTimeout(timer);
  const at = sweepAt(next);
  if (at !== null) timer = setTimeout(() => put(sweep(held, Date.now())), Math.max(0, at - Date.now()));
}

export const showPrivacy = (uses: readonly PrivacyUse[]) => put(step(held, uses, Date.now()));

export function watchPrivacy(): () => void {
  let told = false;
  const stop = on<PrivacyUse[]>('privacy://changed', uses => {
    told = true;
    showPrivacy(uses);
  });
  // Sorulurken olay gelirse olay geçerlidir.
  void call<PrivacyUse[]>('privacy_now').then(uses => {
    if (!told && uses) showPrivacy(uses);
  });
  return () => {
    stop();
    clearTimeout(timer);
    held = [];
  };
}
