// G8b · Aktar ekranının saf yardımcıları (sözleşme: md/telefon-g8a.md). Rust çekirdeği protokolü yürütür; burada yalnız
// metinler ve karar kuralları var (testli).
import type { InboxFile, LiveState, Rejected, XferInfo } from './types';

/** 512 → "512 B", 1536 → "1,5 KB", 4_800_000 → "4,6 MB". */
export function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 100 ? 0 : 1).replace('.', ',')} ${units[i]}`;
}

export function percent(x: Pick<XferInfo, 'size' | 'done'>): number {
  return x.size > 0 ? Math.max(0, Math.min(100, Math.floor((x.done / x.size) * 100))) : 0;
}

const WHY: Record<string, string> = {
  ext: 'çalıştırılabilir dosya engellendi',
  size: 'boyut sınırını (200 MB) aşıyor',
  empty: 'dosya boş',
  name: 'dosya adı geçersiz',
  hash: 'doğrulama tutmadı',
  chunk: 'parçalar bozuldu',
  disk: 'diske yazılamadı',
  busy: 'başka bir aktarım sürüyor',
  rate: 'çok fazla teklif',
  disabled: 'bilgisayarda aktarım kapalı',
  declined: 'reddedildi',
  denied: 'onaylanmadı',
  timeout: 'zaman aşımı',
  disconnected: 'bağlantı koptu',
  io: 'dosya okunamadı',
  cancelled: 'iptal edildi',
  path: 'geçersiz dosya yolu',
  source: 'bu kaynaktan alınamaz',
  read: 'dosya okunamadı',
  many: 'en çok 20 dosya hazırlanır',
};

export function whyText(why: string | null | undefined): string {
  return WHY[why ?? ''] ?? why ?? 'bilinmeyen hata';
}

/** Aktarım satırının alt yazısı. */
export function xferLine(x: XferInfo): string {
  const size = sizeText(x.size);
  switch (x.state) {
    case 'offered': return x.dir === 'in' ? `${size} · bilgisayar göndermek istiyor` : `${size} · bilgisayarda onay bekleniyor`;
    case 'running': return `${size} · ${x.dir === 'in' ? 'bilgisayardan geliyor' : 'bilgisayara gidiyor'} %${percent(x)}`;
    case 'done': return x.dir === 'in' ? `Geldi · ${size} · SHA-256 ✓` : `Gitti · ${size} · SHA-256 ✓`;
    case 'cancelled': return 'İptal edildi · yarım dosya silindi';
    default: return `${x.dir === 'in' && x.why === 'ext' ? 'Engellendi' : 'Başarısız'}: ${whyText(x.why)}`;
  }
}

export function active(x: Pick<XferInfo, 'state'>): boolean {
  return x.state === 'running' || x.state === 'offered';
}

/** Kullanıcı kabulü bekleyen bilgisayar teklifleri. */
export function offers(live: Pick<LiveState, 'xfers'> | null): XferInfo[] {
  return (live?.xfers ?? []).filter((x) => x.dir === 'in' && x.state === 'offered');
}

/** Gönderme kuralı: bağlı olmalı ve donanım korumalı olmalı (korumasız telefonda aktarım kapalı). Neden metni ya da null. */
export function sendBlock(live: Pick<LiveState, 'link' | 'hw'> | null): string | null {
  if (!live || live.link !== 'connected') return 'Bilgisayara bağlı değilsin.';
  if (live.hw === false) return 'Bu telefon donanım korumalı değil; dosya aktarımı kapalı.';
  return null;
}

/** Hazırlama sonucu notu: "2 dosya hazır · 1 reddedildi (virus.exe: çalıştırılabilir dosya engellendi)". */
export function stageNote(staged: number, rejected: Rejected[]): string {
  const parts: string[] = [];
  if (staged > 0) parts.push(`${staged} dosya hazır`);
  if (rejected.length) parts.push(`${rejected.length} reddedildi (${rejected.slice(0, 2).map((r) => `${r.name}: ${whyText(r.why)}`).join('; ')}${rejected.length > 2 ? '…' : ''})`);
  return parts.join(' · ') || 'Dosya seçilmedi.';
}

export function inboxTag(f: InboxFile): string {
  const d = new Date(f.modified * 1000);
  return `${sizeText(f.size)} · ${d.getDate()}.${d.getMonth() + 1}.${d.getFullYear()}`;
}

/** Dosya türü etiketi: "IMG_4021.jpg" → "JPG". */
export function kind(name: string): string {
  const i = name.lastIndexOf('.');
  return i <= 0 || i === name.length - 1 ? 'DOSYA' : name.slice(i + 1, i + 5).toUpperCase();
}
