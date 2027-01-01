import { MODULES, type ModuleId, type ModuleRow } from '../../lib/modules';
import type { RowDef } from '../rows';

const mod = (id: ModuleId): ModuleRow => MODULES.find(m => m.id === id)!;

/** Adadaki sekmeyi açıp kapatan anahtarın adı: yalnız adayı kastettiği belli olsun. Sekmesi olmayan modül kendi adını taşır. */
export function onIsland(id: ModuleId): string {
  const m = mod(id);
  return m.tabs.length || id === 'pins' ? `${m.title} · adada göster` : m.title;
}

/** Günlük sayfasında kendi kümesi olan modüller; kalanı "Günün" kümesinde listeden çizilir. */
const PLACED: readonly ModuleId[] = ['music', 'modes', 'water', 'weather'];
export const DAILY: readonly ModuleRow[] = MODULES.filter(m => (m.group === 'gunluk' && !PLACED.includes(m.id)) || m.id === 'pins');
const dailyRow = (id: ModuleId): string => `gunluk.${id.toLowerCase()}`;
const DAILY_WORDS: Partial<Record<ModuleId, string>> = { todos: 'todo görev', meters: 'sayaç zamanlayıcı timer', pins: 'kısayol sabit', agenda: 'takvim' };

const CALLS_HELP =
  "Discord ya da WhatsApp araması sürerken adanın yanında küçük bir hap çıkar: mikrofonu aç ya da kapat, süreyi gör, uygulamayı öne getir. Discord'da sağırlaştırma ve ayrılma da var. Zodyvel sesi dinlemez, ekrandaki mesajları okumaz, kimle konuştuğunu kaydetmez. Discord düğmeleri şimdilik yalnız Discord Türkçeyken çalışır.";
const MESSAGES_HELP =
  "Discord ya da WhatsApp'tan mesaj gelince adada kısa bir kart çıkar; basınca uygulama açılır. Yazılar kaydedilmez, dışarı gitmez. Rahatsız etme açıkken ve tam ekranda çıkmaz. Uygulamanın Windows bildirimleri açık olmalı.";

export const KONU: readonly RowDef[] = [
  // Mesaj ve mail
  { id: 'mesaj.discord-aramalari', page: 'mesaj', title: 'Discord aramaları', text: 'Aramada mikrofon ve süre adanın yanında; ses dinlenmez', help: CALLS_HELP, was: ['Aramalar'], words: 'arama call ses mikrofon' },
  { id: 'mesaj.discord-mesajlari', page: 'mesaj', title: 'Discord mesajları', text: 'Mesaj gelince kısa bir kart; yazılar kaydedilmez', help: MESSAGES_HELP, was: ['Mesajlar'] },
  { id: 'mesaj.whatsapp-aramalari', page: 'mesaj', title: 'WhatsApp aramaları', text: 'Aramada mikrofon ve süre adanın yanında; ses dinlenmez', help: CALLS_HELP, was: ['Aramalar'], words: 'arama call' },
  { id: 'mesaj.whatsapp-mesajlari', page: 'mesaj', title: 'WhatsApp mesajları', text: 'Mesaj gelince kısa bir kart; yazılar kaydedilmez', help: MESSAGES_HELP, was: ['Mesajlar'] },
  { id: 'mesaj.windows-izni', page: 'mesaj', title: 'Windows izni', text: 'Bildirimleri okumak için gerekli', was: ['Windows izni gerekiyor'], needs: 'mesaj.diger-uygulamalarin-bildirimleri' },
  { id: 'mesaj.mesaj-metnini-gizle', page: 'mesaj', title: 'Mesaj metnini gizle', text: 'Kartta yalnız gönderenin adı yazar', was: ['Metni gizle'], words: 'gizlilik', needs: 'mesaj.discord-mesajlari' },
  { id: 'mesaj.diger-uygulamalarin-bildirimleri', page: 'mesaj', title: 'Diğer uygulamaların bildirimleri', text: 'Seçtiklerin adada da görünür; yazılar kaydedilmez', help: "Yalnız aşağıda seçtiklerin görünür; yazılar kaydedilmez, dışarı gitmez. Windows'un kendi bildirimi de çıkmaya devam eder.", was: ['Seçtiğim uygulamaların bildirimleri adada çıksın', 'Windows bildirimleri'], words: 'windows bildirimleri' },
  { id: 'mesaj.uygulamalar', page: 'mesaj', title: 'Uygulamalar', text: 'Hangileri görünsün', needs: 'mesaj.diger-uygulamalarin-bildirimleri' },
  { id: 'mesaj.mail', page: 'mesaj', title: 'Mail', text: 'Okunmamış postalar adada' },
  { id: 'mesaj.github', page: 'mesaj', title: 'GitHub', text: "Derlemeler, PR'lar ve depoların" },
  // Mail
  { id: 'mail.maili-adada-goster', page: 'mail', title: "Mail'i adada göster", text: 'Kapalıyken internete hiç çıkmaz', help: 'Kapalıyken bu kaynak internete hiç çıkmaz; kayıtlı bağlantı bilgisi durur.', was: ['Mail', 'Adada göster'], words: 'gmail posta eposta' },
  { id: 'mail.bagli-hesaplar', page: 'mail', title: 'Bağlı hesaplar', text: 'Şifren Windows’ta şifreli durur', needs: 'mail.maili-adada-goster' },
  { id: 'mail.hesap-ekle', page: 'mail', title: 'Hesap ekle', text: 'Gmail adresi ve uygulama şifresi' },
  // GitHub
  { id: 'github.githubi-adada-goster', page: 'github', title: "GitHub'ı adada göster", text: 'Kapalıyken bu kaynak internete çıkmaz', help: "Kapalıyken bu kaynak internete hiç çıkmaz; kayıtlı bağlantı bilgisi durur. Zody'nin GitHub'ı okuması ayrı bir izin: Yapay zekâ › Zody'nin işleri.", was: ['GitHub', 'Adada göster'] },
  { id: 'github.github-hesabi', page: 'github', title: 'GitHub hesabı', text: 'Token ile bağlanır', words: 'token' },
  { id: 'github.bilgisayarimdaki-depolar', page: 'github', title: 'Bilgisayarımdaki depolar', text: 'Commit ve Push adadan, onayınla', help: 'Adada GitHub › “Depolarım”: commitlenmemiş değişiklikler, onaylı Commit, Push, Pull ve Geri al. Push, Fetch ve Pull Zodyvel’e bağlı GitHub tokenını kullanır (yalnız github.com’a gider); yoksa bilgisayarındaki git girişini.', was: ['Bilgisayarımdaki depolar (yerel commit)', 'Yerel Git'], words: 'commit push yerel' },
  { id: 'github.depo-klasorleri', page: 'github', title: 'Depo klasörleri', text: 'Yalnız Depolarım açılınca ve yenileyince bakılır', needs: 'github.bilgisayarimdaki-depolar' },
  { id: 'github.hepsini-tek-sekmede-topla', page: 'github', title: 'Hepsini tek sekmede topla', text: 'AI sekmesinde mail ve GitHub da durur. Kapatınca ikisi de adadan kalkar.', help: 'AI sekmesi “Kaynaklar” olur: solda o an seni en çok ilgilendiren (onay bekleyen ajan, kırık CI, okunmamış mail), sağda ızgara: Mail ve GitHub en başta, altında çalışan her Claude oturumu ayrı; ızgarada en çok 6 kutucuk olur. Müzik ve Bugün kendi sekmelerinde kalır. Kapalıyken hiçbir kaynak internete çıkmaz.', was: ['Kaynaklar', 'Kaynaklar düzeni'], words: 'kaynaklar düzeni', more: true },
  // Günlük
  { id: 'gunluk.muzik-ve-kontroller', page: 'gunluk', title: onIsland('music'), text: mod('music').text, was: [mod('music').title], words: 'spotify' },
  { id: 'gunluk.kapaktan-renk', page: 'gunluk', title: 'Kapaktan renk', text: 'Kart şarkının kapak rengini alır', help: 'Müzik kartı ve oynat düğmesi çalan parçanın kapak rengini alır. Renk kapak değişince bir kez bulunur; sürekli iş yapılmaz.', needs: 'gunluk.muzik-ve-kontroller' },
  ...DAILY.map((m): RowDef => ({ id: dailyRow(m.id), page: 'gunluk', title: onIsland(m.id), text: m.text, was: m.id === 'today' || m.id === 'todos' ? [m.title, 'Bugün ve yapılacaklar'] : [m.title], words: DAILY_WORDS[m.id] })),
  { id: 'gunluk.sabah-notu', page: 'gunluk', title: 'Sabah notu', text: 'Sabah tek kartta günün özeti', help: '06:00–11:00 arasında Gün sekmesinin üstünde tek kart: bugünkü ilk iş, açık görevler, okunmamış posta, dizüstüyse pil ve dün biten AI görevleri. Yapay zekâ yok, hazır şablondan yazılır; verisi olmayan satır çıkmaz. O gün kapatınca geri gelmez.', needs: dailyRow('today') },
  { id: 'gunluk.modlar', page: 'gunluk', title: onIsland('modes'), text: mod('modes').text, was: [mod('modes').title] },
  { id: 'gunluk.odak-modu', page: 'gunluk', title: 'Odak modu', text: '25 dakika odak, 5 dakika mola', help: 'Modlarda “25/5 odak döngüsü” seçeneği: 25 dk odak, 5 dk mola; dört odaktan sonra 15 dk uzun mola, mod sürdükçe baştan. Her geçişte çentikte kısa not ve zil.', words: 'pomodoro', needs: 'gunluk.modlar' },
  { id: 'gunluk.su-ve-mola', page: 'gunluk', title: onIsland('water'), text: 'Geride kalınca Zody hatırlatır', help: 'Hedefin su saatlerine eşit yayılır; Zody yalnız geride kalınca hatırlatır, hedef dolunca susar. Çentikteki bardağa ya da “İçtim”e dokununca sayılır. Sayaç yalnız bu bilgisayarda, şifreli durur. Tam ekran, sunum ve rahatsız etme açıkken gelmez.', words: 'bardak' },
  { id: 'gunluk.gunluk-hedef', page: 'gunluk', title: 'Günlük hedef', text: 'Günde kaç bardak', words: 'su', needs: 'gunluk.su-ve-mola' },
  { id: 'gunluk.su-saatleri', page: 'gunluk', title: 'Su saatleri', text: 'Bu saatler dışında susar', needs: 'gunluk.su-ve-mola' },
  { id: 'gunluk.en-sik', page: 'gunluk', title: 'En sık', text: 'En sık bu aralıkla hatırlatır', words: 'su', needs: 'gunluk.su-ve-mola' },
  { id: 'gunluk.hava-durumu', page: 'gunluk', title: onIsland('weather'), text: 'İnternetten (Open-Meteo) alınır; konum izni istenmez', help: "Ana ekrandaki hava kartı, masaüstü widget'ı ve Dock'un takvim paneli için. Open-Meteo'dan (anahtarsız) hava alınır. Konum izni istenmez; şehri sen yazarsın ve yalnız yuvarlanmış koordinatı gider. En çok 30 dakikada bir, yalnız kartlardan biri görünürken. Bu anahtar adadaki kartı kapatır; widget'ı altında çıkan bağlantıyla kapanır. İkisi de kapalıyken hiç istek yok.", was: ['Hava kartı'] },
  { id: 'gunluk.sehir', page: 'gunluk', title: 'Şehir', text: 'Ada, widget ve Dock aynı şehri kullanır', needs: 'gunluk.hava-durumu' },
  // Bilgisayar
  { id: 'pc.islemci-ekran-karti-ve-bellek', page: 'pc', title: onIsland('system'), text: 'İşlemci, ekran kartı ve bellek; yalnız ekrandayken ölçülür', was: [mod('system').title], words: 'cpu gpu ram sıcaklık derece' },
  { id: 'pc.bilgisayar-ekraninda-pil', page: 'pc', title: 'Bilgisayar ekranında pil', text: 'Yüzde ve kalan süre', help: "Bilgisayar bölümünde dördüncü gösterge: pil yüzdesi, şarj durumu ve Windows'un tahmini kalan süresi.", needs: 'pc.islemci-ekran-karti-ve-bellek' },
  { id: 'pc.arama-cubugu', page: 'pc', title: 'Arama çubuğu', text: 'Kısayolla uygulama, hesap ve ayar ara' },
  { id: 'pc.pil-bildirimleri', page: 'pc', title: 'Pil bildirimleri', text: "Şarjda, %20'de ve %10'da kısa not", help: "Şarja takınca ya da çıkarınca, pil %20 ve %10'a inince çentikte kısa not. Windows değişikliği bildirir; sürekli ölçüm yapılmaz." },
  { id: 'pc.sarj-ani', page: 'pc', title: 'Şarj anı', text: 'Kabloyu takınca küçük animasyon', help: 'Kablo takılınca çentik 2 saniye yeşil yıldırım, pil yüzdesi ve saat gösterir; çıkarınca daha sade hâli, %100\'e varınca bir kez "Doldu". Ada kapalıyken çıkar.' },
  { id: 'pc.dosya-rafi', page: 'pc', title: onIsland('shelf'), text: mod('shelf').text, help: 'Bir dosyayı ekranın üstündeki adaya sürükle, rafta dursun; sonra raftan tutup başka bir uygulamaya bırak. Dosyalar kopyalanmaz ya da taşınmaz, raf yalnız yerlerini hatırlar. Sürükleme yokken hiçbir iş yapılmaz.', was: [mod('shelf').title] },
  { id: 'pc.raftan-claudea-sor', page: 'pc', title: "Raftan Claude'a sor", text: 'Dosyayı ekleyip soru yaz', help: 'Raftaki bir dosyanın üstüne gelince "Sor": yazma sahnesi o dosya ekli açılır, sorunu açık bir oturuma ya da yeni göreve gönderirsin. Dosyanın kendisi gönderilmez, Claude yolunu alıp kendisi okur.', needs: 'pc.dosya-rafi' },
  { id: 'pc.dosyayi-oturuma-birak', page: 'pc', title: 'Dosyayı oturuma bırak', text: 'Dosyayı açık bir Claude oturumuna ver', help: "Dosyayı adaya sürükleyip açık bir oturumun adına bırakınca yazma sahnesi o oturum seçili açılır ve dosyanın yalnız yolu eklenir. İçeriği okunmaz, panoya kopyalanmaz, Enter'a basılmaz; gönderen sensin.", was: ['Dosyayı çentiğe bırak'], needs: 'pc.dosya-rafi' },
  { id: 'pc.site-izle', page: 'pc', title: 'Site izle', text: 'Siten kapanırsa haber verir; 5 dakikada bir istek gider', help: 'En çok 5 adrese 5 dakikada bir hafif istek (yalnız başlık, sayfa okunmaz; yapay zekâ yok). Site yanıt vermezse renk alanı kısa bir süre kırmızıya döner ve çentikte “yanıt vermiyor” notu çıkar; site yeniden açılıp tekrar düşmedikçe ikinci uyarı yok. Kapalıyken hiçbir istek gitmez.', was: ['Site izleme'] },
  { id: 'pc.izlenen-adresler', page: 'pc', title: 'İzlenen adresler', text: 'En çok 5 adres', needs: 'pc.site-izle' },
];
