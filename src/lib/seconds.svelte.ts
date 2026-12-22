// Ortak saniye saati (derin analiz 4-O3): geri sayım ve süre gösteren her bileşen kendi setInterval'ını kurmak yerine
// tek bir saate abone olur. Abone yoksa saat durur (boşta zamanlayıcı yok).
let now = $state(Date.now());
let users = 0;
let id: ReturnType<typeof setInterval> | undefined;

export const seconds = {
  get now() {
    return now;
  },
};

/** Saati çalıştırır; dönen fonksiyon aboneliği bırakır (`$effect` dönüşü olarak kullanılır). */
export function tickSeconds(): () => void {
  if (users++ === 0) {
    now = Date.now();
    id = setInterval(() => (now = Date.now()), 1000);
  }
  let done = false;
  return () => {
    if (done) return;
    done = true;
    if (--users === 0) {
      clearInterval(id);
      id = undefined;
    }
  };
}
