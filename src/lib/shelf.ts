// Dosya rafı (Özellikler → "Dosya rafı"): saf yardımcılar. Sürükle-bırak işini Rust yapar (src-tauri/src/shelf.rs).

import { fixed } from './format';
import type { AgentSession, PhoneXfer, ShelfItem, ShelfSent } from './types';

/** Raftan dışarı sürükleme bu kadar piksel kımıldayınca başlar (tıklama sürükleme sayılmaz). */
export const DRAG_PX = 4;

/** Raf bölümü simge çubuğunda görünür mü: özellik açık ve rafta dosya var ya da şu an dosya sürükleniyor. */
export function shelfVisible(on: boolean, items: number, dragging: boolean): boolean {
  return on && (items > 0 || dragging);
}

/** Dosya kartındaki kısa tür etiketi ("rapor.final.pdf" → "PDF", klasör → "Klasör"). */
export function kindLabel(item: Pick<ShelfItem, 'name' | 'dir'>): string {
  if (item.dir) return 'Klasör';
  const dot = item.name.lastIndexOf('.');
  if (dot <= 0 || dot === item.name.length - 1) return 'Dosya';
  return item.name.slice(dot + 1, dot + 6).toUpperCase();
}

/** Yolun bulunduğu klasör, kısaltılmış ("C:\Users\a\Belgeler\x.pdf" → "…\a\Belgeler"). */
export function folderLabel(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  parts.pop();
  if (parts.length <= 2) return parts.join('\\') || path;
  return `…\\${parts.slice(-2).join('\\')}`;
}

/** Bırakma notu: "3 dosya rafa eklendi" / "Zaten rafta". */
export function dropText(count: number): string {
  return count > 0 ? `${count} dosya rafa eklendi` : 'Zaten rafta';
}

/** Pointer hareketi sürükleme eşiğini geçti mi. */
export function pastThreshold(dx: number, dy: number): boolean {
  return Math.hypot(dx, dy) >= DRAG_PX;
}

// ---------- Raf → AI (Faz 6, K5) ----------

/** "Oturuma gönder" listesindeki satırın alt yazısı: Zodyvel görevi mi, hangi araç/pencere. */
export function sessionSub(a: Pick<AgentSession, 'tool' | 'taskNo' | 'app' | 'attach'>): string {
  if (a.attach) return a.taskNo ? `Zodyvel görevi #${a.taskNo}` : 'Zodyvel görevi';
  const exe = (a.app ?? '').toLowerCase();
  if (exe === 'claude.exe') return 'Claude masaüstü';
  if (exe === 'code.exe' || exe === 'code - insiders.exe') return a.tool === 'codex' ? 'Codex · VS Code' : 'Claude Code · VS Code';
  return a.tool === 'codex' ? 'Codex' : 'Claude Code';
}

/** Satırın sağındaki kısa çip: ne olacağı; imleç üstündeyken "Bırak → …". */
export function sendChip(attach: boolean, hot: boolean): string {
  if (hot) return attach ? 'Bırak → eklenir' : 'Bırak → kopyala';
  return attach ? 'dosya eklenir' : 'yolu kopyala';
}

/** Gönderim notu: "rapor.pdf → Demo · göreve eklendi". */
export function sentText(sent: Pick<ShelfSent, 'how' | 'focused' | 'count' | 'name' | 'error'>, target: string): string {
  if (sent.error) return `${target}: ${sent.error}`;
  const what = sent.count > 1 ? `${sent.count} dosya` : sent.name;
  const how = sent.how === 'attached' ? 'göreve eklendi' : sent.focused ? 'yol kopyalandı, pencere öne geldi' : 'yol kopyalandı';
  return `${what} → ${target} · ${how}`;
}

/** Nokta dikdörtgenin (payla genişletilmiş) dışında mı: raftaki kart adadan çıkınca Windows sürüklemesine geçer. */
export function outside(x: number, y: number, r: { left: number; top: number; right: number; bottom: number }, pad = 6): boolean {
  return x < r.left - pad || x > r.right + pad || y < r.top - pad || y > r.bottom + pad;
}

// ---------- Telefon dosya aktarımı (G8a) ----------

/** 1536 → "1,5 KB", 2 MB → "2,0 MB". */
export function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let value = bytes / 1024;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${fixed(value, value >= 100 ? 0 : 1)} ${units[i]}`;
}

/** 0–100; boyut bilinmiyorsa 0. */
export function xferPercent(x: Pick<PhoneXfer, 'size' | 'done'>): number {
  return x.size > 0 ? Math.max(0, Math.min(100, Math.floor((x.done / x.size) * 100))) : 0;
}

const WHY: Record<string, string> = {
  ext: 'çalıştırılabilir dosya engellendi',
  size: 'boyut sınırını aşıyor',
  empty: 'dosya boş',
  name: 'dosya adı geçersiz',
  hash: 'doğrulama tutmadı',
  chunk: 'parçalar bozuldu',
  disk: 'diske yazılamadı',
  busy: 'başka bir aktarım sürüyor',
  rate: 'çok fazla teklif',
  disabled: 'bu telefon için aktarım kapalı',
  declined: 'telefonda reddedildi',
  denied: 'telefonda onaylanmadı',
  timeout: 'zaman aşımı',
  disconnected: 'bağlantı koptu',
  io: 'dosya okunamadı',
  cancelled: 'iptal edildi',
};

/** Aktarım satırının alt yazısı: "telefona gidiyor %62" / "Telefondan geldi · 4,8 MB" / "Engellendi: …". */
export function xferText(x: PhoneXfer): string {
  const size = sizeText(x.size);
  if (x.state === 'failed') return `${x.dir === 'in' && x.why === 'ext' ? 'Engellendi' : 'Başarısız'}: ${WHY[x.why ?? ''] ?? x.why ?? 'bilinmeyen hata'}`;
  if (x.state === 'cancelled') return 'İptal edildi, yarım dosya silindi';
  if (x.state === 'done') return x.dir === 'in' ? `Telefondan geldi · ${size} · SHA-256 ✓` : `Telefona gitti · ${size} · SHA-256 ✓`;
  if (x.state === 'offered') return `${size} · telefonda onay bekleniyor`;
  return `${size} · ${x.dir === 'in' ? 'telefondan geliyor' : 'telefona gidiyor'} %${xferPercent(x)}`;
}

/** Süren aktarım mı (İptal düğmesi görünür). */
export function xferActive(x: Pick<PhoneXfer, 'state'>): boolean {
  return x.state === 'offered' || x.state === 'running';
}

const KEEP = 6;

/** Olayı listeye işler (aynı kimlik güncellenir, yeni olan başa), en çok `KEEP` satır tutulur; bitmişler en önce düşer. */
export function upsertXfer(list: PhoneXfer[], event: PhoneXfer): PhoneXfer[] {
  const rest = list.filter(x => x.id !== event.id);
  const next = [event, ...rest];
  while (next.length > KEEP) {
    let at = -1;
    for (let i = next.length - 1; i >= 0; i--) {
      if (!xferActive(next[i]!)) {
        at = i;
        break;
      }
    }
    next.splice(at === -1 ? next.length - 1 : at, 1);
  }
  return next;
}
