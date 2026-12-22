// Dock saati: saf biçimlendirme (testli) ve bir sonraki dakika başına kalan süre. Saniyelik zamanlayıcı yok:
// dakikada bir uyanılır.

export function clockText(now: Date): { time: string; date: string } {
  const two = (n: number) => String(n).padStart(2, '0');
  return {
    time: `${two(now.getHours())}:${two(now.getMinutes())}`,
    date: `${two(now.getDate())}.${two(now.getMonth() + 1)}.${now.getFullYear()}`,
  };
}

/** Bir sonraki dakikanın başına kalan ms (en az 250 ms; saat geri alınsa da sıfır ya da eksi olmaz). */
export function msToNextMinute(now: Date): number {
  const ms = 60_000 - (now.getSeconds() * 1000 + now.getMilliseconds());
  return Math.max(250, ms);
}
