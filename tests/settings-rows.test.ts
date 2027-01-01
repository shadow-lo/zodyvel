import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PAGES, resolvePage, topOf, type Page } from '../src/settings/pages';
import { findRow, ROWS } from '../src/settings/rows';
import { build } from '../src/settings/searchIndex';
import { search } from '../src/lib/search';

/** 0.13.5'teki ayar adları (adsız denetimlerde yeni ad) ve bugünkü sayfaları: hiçbiri kaybolmasın. */
const OLD: Partial<Record<Page, string[]>> = {
  gorunum: ['Tema', 'Vurgu', 'Renk', 'Piksel rengi', 'Ada rengi', 'Ada zemini', 'Adın', 'Arayüz dili', 'Animasyon', "Tatlı Zody'ler"],
  ai: ['AI kullanmıyorum', 'AI Yöneticisi', 'Claude Code', 'Codex', 'Plan onayı adada', 'AI çalışırken bilgisayar uyumasın', 'Pildeyken de', 'Ajana not', 'Yazma sahnesi', 'Yeni görev ve devam', 'Kartı sonraya katla', 'Onaya ve terminale git kısayolları', 'Model ve bağlam doluluğu', 'Döngü uyarısı', 'Dünden kalanı hatırla'],
  limit: ['Claude limit kartları', 'Durum satırı bağlantısı', '1. kart adı', '2. kart adı', '2. hesabın klasörü', 'Limit yenilenince devam', 'Kullanım ve maliyet özeti', 'Kullanım ve limit', 'Pazartesi haftalık özet'],
  zody: ['Zody ile konuş', "Zody'ye sor", 'Claude aboneliği (bu bilgisayardaki Claude Code)', 'Zody asistanı', 'Claude Code', 'Giriş', 'Model', 'Erişim', 'Uzaktan Kontrol', 'Uygulama açarken onay iste', 'İzinli klasörler', 'Son eylemler'],
  isler: ['Ne yapsın?', 'İzin', 'Klasör', 'GitHub verisi', 'Model', 'İşi başlat', 'Kayıtlı işlerim', 'Sıradaki adım', "Zody GitHub'ı okuyabilsin", 'Bağlantıyı dene', "Zody GitHub'ı kendiliğinden kontrol etsin", 'Yeni fork bulunca', 'Neye baksın', 'Yedek: salt okuma token'],
  mesaj: ['Aramalar', 'Discord aramaları', 'Mesajlar', 'Discord mesajları', 'WhatsApp aramaları', 'WhatsApp mesajları', 'Metni gizle', 'Seçtiğim uygulamaların bildirimleri adada çıksın', 'Uygulamalar', 'Windows izni gerekiyor'],
  mail: ['Mail', 'Adada göster', 'Hesap ekle', 'Bağlı hesaplar'],
  github: ['GitHub', 'Adada göster', 'GitHub hesabı', 'Bilgisayarımdaki depolar', 'Bilgisayarımdaki depolar (yerel commit)', 'Depo klasörleri', 'Kaynaklar', 'Kaynaklar düzeni'],
  gunluk: ['Müzik ve kontroller', 'Kapaktan renk', 'Bugün ve yapılacaklar', 'Sabah notu', 'Ajanda', 'Modlar', 'Odak modu', 'Su ve mola', 'Günlük hedef', 'Su saatleri', 'En sık', 'Hava durumu', 'Hava kartı'],
  pc: ['Bilgisayar', 'Arama çubuğu', 'Bilgisayar ekranında pil', 'Pil bildirimleri', 'Şarj anı', 'Dosya rafı', "Raftan Claude'a sor", 'Dosyayı çentiğe bırak', 'Site izle', 'İzlenen adresler'],
  bildirim: ['Sesler', '"Rahatsız etme" açıkken sustur', 'Ses seti', 'Onay ya da soru', 'Bitti', 'Hata', 'Zodymetre ve mod', 'Açılış selamı', '"Bitti" ve "Hata" bildirimi', 'Bitti özeti', 'Bekleme hatırlatması', 'Kaç dakika sonra', 'Sonuç bekler', 'Diğer oturum göz atması', "Zody'nin dili", "Zody'den dürtmeler", 'En sık aralık'],
  kisayol: ['Adayı aç / küçült', 'Sesleri kapat / aç', 'Arama çubuğu', 'Çember menü', 'Widget çekmecesi', 'Sekmeler arası geç', 'Onayla', 'Reddet', 'Onaya git', 'Terminale git', 'Yazma sahnesi', "Zody'ye sor", 'Acil durdur', 'Varsayılanlara dön'],
  sistem: ['Windows ile başlat', 'Güncellemeleri denetle', 'Sorun bildir', 'Tanıtım turu', 'Ayrıntılı kayıt', 'Örnek istekler', 'Özellikleri varsayılana döndür', 'Veriler', 'AI ajanları', 'Hafif'],
  ada: ['Açılış', 'Üzerine gelince', 'Açılış ekranı', 'Açılma gecikmesi', 'Üst çubuğun boş yerine tıklayınca ayrıntı', 'En son hareketli bölümde aç', 'Karşılamada mini menü', 'Üzerine gelince önce selam', 'Açılışta selam', 'Boyut', 'Hangi ekranda', 'Ekran', 'Minimal mod', 'Her zaman açık ada', 'Fare çentiğe gelince', 'Mini AI', 'Mini Oynatıcı', 'Mini Kronometre', 'Zodymetre', 'Mod', 'AI çalışıyor', 'Müzik', 'Mikrofon ve kamera noktası', 'Ses tuşlarında Zody göstergesi', 'Ses çubukları oynasın', 'Üst çubuktaki uygulamalar'],
  sekmeler: ['Sekme sırası'],
  centik: ['Kenar çentiği', 'Çentikte ne açılsın', 'AI görünümü', 'Bilgisayar görünümü', 'Çekmeceyi düzenle', 'Çentik biçimi', 'Kenar', 'Çentiğin yüksekliği', 'Çentik nerede görünsün', 'Yerleşimi sıfırla'],
  widget: ["Widget'ları kullan", "Masaüstü widget'ları", "Widget'ların yeri", 'Widget görünümü', 'Masaüstünü düzenle', 'Boyut', 'Ekran', 'Yerine sabitle', 'Göstergeler', 'Göstergelerin ortası', 'Yerleşimi sıfırla'],
  dock: ["Dock'u kullan", 'Dock (deneme)', 'Görünüm', 'Boy', "Dock'u düzenle", "Zody'yi Dock'ta aç", 'Ekranlar', 'Tema', 'Widget panelleri', 'Arama tuşu', "Windows'tan içe aktar", 'Windows görev çubuğunu gizleme', 'Sağ tıkta "Görevi sonlandır"', 'Windows görev çubuğunu geri getir'],
  baslat: ["Windows tuşu Zodyvel'i açsın", 'Menünün görünümü'],
  cember: ['Çember menü', 'Menüyü açan kısayol', 'İçindekiler', 'Tema'],
};

const dir = new URL('../src/settings/pages/', import.meta.url);
const sources = readdirSync(dir, { recursive: true }).filter(f => f.endsWith('.svelte')).map(f => readFileSync(new URL(f.replaceAll('\\', '/'), dir), 'utf8')).join('\n');
const index = build(true);

describe('ayar satırları', () => {
  it('kimlikler tek, biçimi doğru ve sayfasıyla uyumlu', () => {
    expect(new Set(ROWS.map(r => r.id)).size).toBe(ROWS.length);
    for (const r of ROWS) {
      expect(r.id).toMatch(/^[a-z]+\.[a-z0-9-]+$/);
      expect(r.id.split('.')[0]).toBe(r.page);
      expect(PAGES.some(p => p.id === r.page), r.id).toBe(true);
    }
  });

  it('bağlı olduğu satır var ve zincir döngüye girmiyor', () => {
    for (const r of ROWS) {
      const seen = new Set<string>();
      for (let at = r; at.needs !== undefined; ) {
        expect(seen.has(at.id), r.id).toBe(false);
        seen.add(at.id);
        const next = findRow(at.needs);
        expect(next, `${at.id} → ${at.needs}`).toBeDefined();
        at = next!;
      }
    }
  });

  it('her satır bir sayfada çizilir, sayfadaki her kimlik listede vardır', () => {
    const used = new Set([...sources.matchAll(/["'`]([a-z]+\.[a-z0-9-]+)["'`]/g)].map(m => m[1]!).filter(id => PAGES.some(p => id.startsWith(`${p.id}.`))));
    // Listeden kurulan satırların kimliği kaynakta parça hâlinde durur ("kisayol.{id}").
    const built = [...sources.matchAll(/(?:id|data-row)=(?:"|\{`)([a-z]+\.)\$?\{/g)].map(m => m[1]!);
    for (const r of ROWS) expect(used.has(r.id) || built.some(b => r.id.startsWith(b)), r.id).toBe(true);
    for (const m of sources.matchAll(/(?:id|data-row)="([a-z]+\.[a-z0-9-]+)"/g)) expect(findRow(m[1]!), m[1]).toBeDefined();
  });
});

describe('eski yerler', () => {
  it('eski addaki her ayar aramada kendi yeni sayfasıyla bulunur', () => {
    const lost: string[] = [];
    for (const [page, names] of Object.entries(OLD))
      for (const name of names) if (!search(index, name, 60).some(h => h.kind === 'row' && h.page === page)) lost.push(`${page}: ${name}`);
    expect(lost).toEqual([]);
  });

  it('eski sayfa kimlikleri yeni sayfaya çevrilir; tanınmayan kimlik yok sayılır', () => {
    for (const id of ['genel', 'gorunum', 'ada', 'moduller', 'ozellikler', 'kaynaklar', 'bildirim', 'baglanti', 'kisayol', 'widget', 'dock', 'baslat', 'cember', 'baslangic', 'hakkinda', 'zody', 'isler'])
      expect(resolvePage(id), id).not.toBeNull();
    expect(resolvePage('baglanti')).toBe('ai');
    expect(resolvePage('constructor')).toBeNull();
    expect(resolvePage('')).toBeNull();
  });

  it('kimlikler Rust süzgecinden geçer; alt sayfa üst sayfasına çıkar', () => {
    for (const p of PAGES) expect(p.id).toMatch(/^[a-z]{1,16}$/);
    expect(topOf('sekmeler')).toBe('ekran');
    expect(topOf('limit')).toBe('ai');
  });
});
