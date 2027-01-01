import type { ShortcutAction } from '../../lib/types';
import type { RowDef } from '../rows';

const AI = 'ai.yapay-zeka-kullan';
/** Kısayollar sayfasının satırları: eylem, ad ve (yapay zekâyla ilgiliyse) bağlı olduğu anahtar. */
export const KEYS: readonly [ShortcutAction, string, string?][] = [
  ['toggle', 'Adayı aç / küçült'],
  ['mute', 'Sesleri kapat / aç'],
  ['search', 'Arama çubuğu'],
  ['ring', 'Çember menü'],
  ['widgets', 'Widget çekmecesi'],
  ['profiles', 'Profil seç'],
  ['tabs', 'Sekmeler arası geç'],
  ['approve', 'Onayla', AI],
  ['deny', 'Reddet', AI],
  ['approval', 'Onaya git', AI],
  ['terminal', 'Terminale git', AI],
  ['write', 'Yazma sahnesi', AI],
  ['ask', "Zody'ye sor", AI],
  ['stop', 'Acil durdur', AI],
];

export const GENEL: readonly RowDef[] = [
  // Profiller
  { id: 'profil.profillerim', page: 'profil', title: 'Profillerim', text: 'Ada, widget, Dock ve Başlat görünümü birlikte değişir', words: 'profil geç değiştir görünüm düzen' },
  { id: 'profil.yeni-profil', page: 'profil', title: 'Yeni profil', text: 'Şu anki ya da hazır bir görünümden', words: 'ekle oluştur kopya' },
  { id: 'profil.ne-saklanir', page: 'profil', title: 'Profilde ne saklanır?' },
  { id: 'profil.hazir-profiller', page: 'profil', title: 'Hazır profiller', text: 'Tıklayınca eklenir ve açılır', words: 'sakin piksel şeker kokpit saat' },
  // Görünüm
  { id: 'gorunum.tema', page: 'gorunum', title: 'Tema', text: 'Adanın düzeni', words: 'düzen layout görünüm', help: 'Tema adanın düzenini (ana ekran, sayfalar), renk tonu rengini değiştirir. Durum renkleri (onay turuncu, bitti yeşil, hata kırmızı) her renkte aynı kalır.' },
  { id: 'gorunum.renk', page: 'gorunum', title: 'Renk', text: 'Düğmelerin ve seçili yerlerin rengi', was: ['Vurgu'], words: 'vurgu ton', needs: 'gorunum.tema' },
  { id: 'gorunum.piksel-rengi', page: 'gorunum', title: 'Piksel rengi', text: 'Zemin ve simgeler birlikte değişir', was: ['Renk'], help: 'Zemin, ışık ve simgeler birlikte değişir · Vurgu ve ada rengi seçimin diğer temalar için saklanır', needs: 'gorunum.tema' },
  { id: 'gorunum.ada-rengi', page: 'gorunum', title: 'Ada rengi', text: 'Adanın ve kartların zemini', needs: 'gorunum.tema' },
  { id: 'gorunum.ada-zemini', page: 'gorunum', title: 'Ada zemini', text: 'Cam arkayı buzlu gösterir', help: 'Cam: açık panelin arkası buzlu görünür, arkada bir uygulama varken ton ona uyar · Düz: tek renk', needs: 'gorunum.tema' },
  { id: 'gorunum.adin', page: 'gorunum', title: 'Adın', text: 'Kokpit seni adınla selamlar', needs: 'gorunum.tema' },
  { id: 'gorunum.dil', page: 'gorunum', title: 'Dil', text: 'Bütün pencereler hemen değişir', was: ['Arayüz dili'], words: 'language arayüz ingilizce', help: "Bütün pencereler hemen yenilenir. AI'ların yazdıkları ve proje adların olduğu gibi kalır" },
  { id: 'gorunum.animasyon', page: 'gorunum', title: 'Animasyon', text: 'Az ya da Kapalı daha sakin', words: 'hareket', help: 'Tam: yaylı açılış, kademeli belirme · Az: kısa geçişler · Kapalı: hareket yok, plak durur' },
  { id: 'gorunum.tatli-zodyler', page: 'gorunum', title: "Tatlı Zody'ler", text: 'Her AI kendi karakteriyle görünür', words: 'karakter', help: 'Her AI ve servis kendi karakteriyle görünür. Kapalıyken hepsi bildiğin Zody. Piksel temasında Zody piksel kalır' },
  // Bildirim ve ses
  { id: 'bildirim.sesler', page: 'bildirim', title: 'Sesler', text: 'Hepsini tek yerden kapat', words: 'sustur mute' },
  { id: 'bildirim.rahatsiz-etme-acikken-sustur', page: 'bildirim', title: 'Rahatsız etme açıkken sustur', text: 'Sunum yaparken de susar', was: ['"Rahatsız etme" açıkken sustur'], help: 'Windows’ta Rahatsız etme (ya da Odak yardımı) açıkken ve sunum yaparken hiç ses çalmaz.', needs: 'bildirim.sesler' },
  { id: 'bildirim.ses-seti', page: 'bildirim', title: 'Ses seti', help: 'Zody: Zodyvel’in kendi kısa sesleri. Windows: bilgisayarının ses düzenindeki sesler.', needs: 'bildirim.sesler' },
  { id: 'bildirim.onay-ya-da-soru-sesi', page: 'bildirim', title: 'Onay ya da soru sesi', text: 'Bir ajan sana sorunca', was: ['Onay ya da soru'], more: true, help: 'Kendi sesin: kısa bir WAV dosyası (en çok 2 MB). Sesler sistem ses düzeyiyle çalar. Onay istekleri ve dolan zamanlayıcı ses kapalıyken de adada görünür.', needs: 'bildirim.sesler' },
  { id: 'bildirim.bitti-sesi', page: 'bildirim', title: 'Bitti sesi', text: 'İş bitince', was: ['Bitti'], more: true, needs: 'bildirim.sesler' },
  { id: 'bildirim.hata-sesi', page: 'bildirim', title: 'Hata sesi', text: 'Bir şey ters gidince', was: ['Hata'], more: true, needs: 'bildirim.sesler' },
  { id: 'bildirim.zodymetre-ve-mod-sesi', page: 'bildirim', title: 'Zodymetre ve mod sesi', text: 'Süre dolunca', was: ['Zodymetre ve mod'], more: true, help: 'Zodymetre dolunca (kendi ses anahtarı da açıksa), mod bitince ve odak aşaması değişince.', needs: 'bildirim.sesler' },
  { id: 'bildirim.acilis-selami-sesi', page: 'bildirim', title: 'Açılış selamı sesi', text: 'Zodyvel açılınca', was: ['Açılış selamı'], more: true, needs: 'bildirim.sesler' },
  { id: 'bildirim.bitti-ve-hata-bildirimi', page: 'bildirim', title: 'Bitti ve hata bildirimi', text: 'İş bitince ya da takılınca Zody çıkar', was: ['"Bitti" ve "Hata" bildirimi'], help: 'Bir ajanın turu bitince yeşil, hata verince kırmızı Zody kısa süre görünür. Art arda gelenler sıraya girer, fare üstündeyken beklenir.', needs: 'ai.yapay-zeka-kullan' },
  { id: 'bildirim.bitti-ozeti', page: 'bildirim', title: 'Bitti özeti', text: 'Ne kadar sürdü, kaç dosya değişti', help: '“Bitti” bildiriminde turun ne kadar sürdüğü ve kaç dosyanın değiştiği yazar: “Bitti · 4 dk 12 sn”, “Claude · Demo · 3 dosya”.', needs: 'bildirim.bitti-ve-hata-bildirimi' },
  { id: 'bildirim.uzun-beklerse-hatirlat', page: 'bildirim', title: 'Uzun beklerse hatırlat', text: 'Onayın geciktiğinde bir kez', was: ['Bekleme hatırlatması'], help: "Bir onay, soru ya da senden yanıt uzun süre beklerse çentikte bir kez hatırlatır ve ses çalar: “12 dk'dır onay bekliyor”.", needs: 'ai.yapay-zeka-kullan' },
  { id: 'bildirim.kac-dakika-sonra', page: 'bildirim', title: 'Kaç dakika sonra', needs: 'bildirim.uzun-beklerse-hatirlat' },
  { id: 'bildirim.sonuc-bekler', page: 'bildirim', title: 'Sonuç bekler', text: 'Dosya değişince bildirim kaybolmaz', more: true, help: 'Dosya değiştiren bir tur bitince “Bitti” bildirimi kaybolmaz: çentikte “sonuç bekliyor” olarak kalır, üstüne gelince Uygula ya da Vazgeç. İkisi de yalnız bildirimi kapatır; Zodyvel dosyalara dokunmaz. Çentikte sırayla en çok 3 sonuç bekler, fazlası Gün sekmesinde liste olur.', needs: 'ai.yapay-zeka-kullan' },
  { id: 'bildirim.diger-oturum-goz-atmasi', page: 'bildirim', title: 'Diğer oturum göz atması', text: 'Ada açıkken öteki oturum bitince', more: true, help: 'Ada açıkken başka bir oturum bitince ya da hata verince 2 sn adı ve rengi görünür, sonra kaldığın yer kalır.', needs: 'ai.yapay-zeka-kullan' },
  { id: 'bildirim.zodynin-dili', page: 'bildirim', title: "Zody'nin dili", text: 'Sıcak, kısa cümleler', help: "Bildirimler Zody'nin kısa, sıcak cümleleriyle gelir: “Bitti! 🎉”, “Bir onayına ihtiyacım var”. Araç, proje ve süre alt satırda kalır. Kapalıyken sade başlıklar." },
  { id: 'bildirim.zodyden-durtmeler', page: 'bildirim', title: "Zody'den dürtmeler", text: 'Gün içinde küçük moral notu', help: "Gün içinde biten işlere göre küçük bir moral notu: “Bugün 3 iş bitti, akıştasın ✨”. Seçtiğin aralıktan sık gelmez; 23:00–09:00 arası, tam ekran oyun/video, sunum ve Windows'ta rahatsız etme açıkken hiç gelmez." },
  { id: 'bildirim.en-sik-aralik', page: 'bildirim', title: 'En sık aralık', needs: 'bildirim.zodyden-durtmeler' },
  // Kısayollar: satırlar shortcuts.svelte.ts'teki listeden.
  ...KEYS.map(([id, title, needs]): RowDef => ({ id: `kisayol.${id}`, page: 'kisayol', title, words: 'kısayol tuş', needs })),
  { id: 'kisayol.varsayilanlara-don', page: 'kisayol', title: 'Varsayılanlara dön', text: 'Bütün kısayollar ilk hâline gelir' },
  // Zodyvel
  { id: 'sistem.windows-ile-baslat', page: 'sistem', title: 'Windows ile başlat', text: 'Bilgisayar açılınca hazır olur', words: 'otomatik başlangıç', help: 'Ek bir arka plan hizmeti, görev zamanlayıcı ya da yönetici izni gerekmez.' },
  { id: 'sistem.guncellemeleri-denetle', page: 'sistem', title: 'Güncellemeleri denetle', words: 'sürüm update', help: "Zodyvel her açılışta bir kez, GitHub'daki yayın deposuna bakar; yeni sürüm varsa seçim ekranı açılır. İmzası tutmayan dosya kurulmaz. Arka planda sürekli denetim yapılmaz." },
  { id: 'sistem.sorun-bildir', page: 'sistem', title: 'Sorun bildir', text: 'Bilgiler panoya kopyalanır, önce görürsün', help: 'Sürüm, Windows ve ekran bilgisi, açık özellikler ve ayrıntılı kaydın son 200 satırı panoya kopyalanır; sonra istediğin yere yapıştırırsın. Kullanıcı adı, dosya adları ve yollar ayıklanır; hiçbir yere kendiliğinden gönderilmez.' },
  { id: 'sistem.tanitim-turu', page: 'sistem', title: 'Tanıtım turu', text: 'Zody baştan anlatsın', help: 'Zody ve Saat temasında üç kısa adım; Sekmeler, Piksel ve Kokpit temasında ajan bağlamayı da içeren dört satırlık kurulum listesi. Adada hemen açılır.' },
  { id: 'sistem.ayrintili-kayit', page: 'sistem', title: 'Ayrıntılı kayıt', text: 'Yalnız sorun ararken aç', words: 'log', more: true },
  { id: 'sistem.ornek-istekler', page: 'sistem', title: 'Örnek istekler', text: 'Kartları denemek için', more: true, help: 'Adada örnek bir onay, soru ya da plan kartı açar; kartın nasıl göründüğünü denemek için. Hiçbir ajana gitmez.' },
  { id: 'sistem.ozellikleri-varsayilana-dondur', page: 'sistem', title: 'Özellikleri varsayılana döndür', text: 'Widget yerleşimi, şehir ve su ayarı da ilk hâline gelir', more: true },
  { id: 'sistem.veriler', page: 'sistem', title: 'Veriler', text: 'Her şey bu bilgisayarda kalır', help: 'Ayarlar, takvim, yapılacaklar ve zamanlayıcı bu bilgisayarda bir klasörde durur; hiçbir yere gönderilmez.' },
  { id: 'sistem.nasil-calisir', page: 'sistem', title: 'Nasıl çalışır', text: 'AI köprüsü ve işlemci kullanımı', was: ['AI ajanları', 'Hafif'], more: true },
];
