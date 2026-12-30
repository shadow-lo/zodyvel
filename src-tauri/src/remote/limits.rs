//! Faz 14a: Uzaktan Kontrol görev nesnesi ve sınırları (saf: Tauri da Windows da yok; yalnız `cargo test` ile sınanır).
//! Karar kaynağı: `md/faz14-notlar.md` K3–K5. Zaman dışarıdan (ms) verilir; bu modül saat okumaz, iş parçacığı açmaz.
//!
//! Üst sınırlar (10 dk / 50 adım) hiçbir yoldan aşılamaz: istek üstünü isterse üst sınıra çekilir, alt sınırın
//! altı da alta çekilir. İzinli uygulama listesine yalnız onaylı kartla eklenir; engelli uygulama hiç eklenemez.

use crate::lang::{tr, trf};

/// Süre sınırı (dakika): kullanıcı yalnız aşağı çekebilir.
pub const SURE_EN_AZ_DK: u64 = 2;
pub const SURE_EN_COK_DK: u64 = 10;
/// Adım sınırı: her araç çağrısı bir adımdır.
pub const ADIM_EN_AZ: u32 = 10;
pub const ADIM_EN_COK: u32 = 50;
/// Kullanıcı girdisiyle duraklayan görev bu kadar cevapsız kalırsa biter (K3).
pub const DURAKLAMA_ZAMAN_ASIMI_MS: u64 = 30_000;
/// "Devam"dan sonra araçlar bu kadar bekler; fare yine oynarsa yeniden duraklar (K3).
pub const GERI_SAYIM_MS: u64 = 3_000;

/// Ön plandaki (ya da imlecin altındaki) pencere hakkında bilinenler. Başlık dış içeriktir: yalnız eşleştirmede okunur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pencere {
    /// Küçük harf, ".exe" yok ("chrome"). Bulunamadıysa boş.
    pub exe: String,
    pub baslik: String,
    /// Yükseltilmiş (yönetici) süreç. Bilgi alınamadıysa güvenli taraf: `true`.
    pub yukseltilmis: bool,
}

/// Yoldan ya da ad'dan karşılaştırma adı: "C:\x\Chrome.EXE" → "chrome".
pub fn exe_adi(yol: &str) -> String {
    let son = yol.rsplit(['\\', '/']).next().unwrap_or(yol).trim().to_lowercase();
    son.strip_suffix(".exe").map(str::to_owned).unwrap_or(son)
}

/// Hassas ekran onayı anahtarı: "exe|kelime|başlık" (başlık küçük harf). Onay yalnız o başlık için geçerlidir.
fn kart_anahtari(exe: &str, kelime: &str, baslik: &str) -> String {
    format!("{exe}|{kelime}|{}", baslik.to_lowercase())
}

/// Pencere engeli: `Engelli` görevi bitirir ve hiçbir kartla aşılmaz; `Kart` görevi duraklatıp kullanıcıya sorar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engel {
    Engelli(String),
    Kart(String),
}

/// Şifre yöneticileri, güvenlik/kimlik bilgisi ekranları, Windows Ayarları (sayfa başlıktan ayırt edilemez: tümü), Zodyvel'in kendisi.
const ENGELLI_EXE: &[&str] = &[
    "keepass", "keepassxc", "1password", "bitwarden", "lastpass", "dashlane", "nordpass", "enpass", "roboform", "keeper", "protonpass",
    "sechealthui", "securityhealthsystray", "windowsdefender", "mpcmdrun", "consent", "credentialuibroker", "logonui", "lockapp",
    "systemsettings", "zodyvel", "zodyvel-hook",
    // Terminal / kabuk / sistem yönetim araçları: komut çalıştırma yolu olamaz.
    "cmd", "powershell", "powershell_ise", "pwsh", "windowsterminal", "wt", "conhost", "openconsole", "wezterm-gui", "alacritty", "mintty",
    "regedit", "mmc", "taskmgr", "msconfig", "wscript", "cscript", "mshta",
    // W3 (DERIN 3.4): entegre terminali ya da betik çalıştırıcısı olan uygulamalar ve Başlat/arama kabuğu.
    "code", "cursor", "devenv", "idea64", "pycharm64", "wsl", "wslhost", "bash", "sh", "git-bash", "ubuntu", "python", "pythonw", "py",
    "node", "rundll32", "control", "msiexec", "searchhost", "searchapp", "startmenuexperiencehost", "shellexperiencehost",
];

/// W3 (DERIN 3.4): masaüstü ve Dosya Gezgini `explorer.exe`'dir; adres çubuğuna yazılan `powershell -c …` komut
/// çalıştırır. Bu uygulamalarda yazı yazılmaz ve karakter tuşu basılmaz (tıklama, gezinme tuşları ve Ctrl kısayolları serbest).
pub fn yazi_yasak(exe: &str) -> bool {
    exe == "explorer"
}

// Sayfanın dili Zodyvel'in diline bağlı değildir: listeler her zaman bütün dillerle (lang::LANGS) aranır.
// Yeni dil eklenince üç listeye de satır eklenir; `her_dilde_*` testleri denetler.

/// Başlıkta geçmesi bankacılık / şifre yöneticisi / Windows Güvenliği sayfası demektir (tarayıcı sekmesi başlığı).
/// Kelime içinde de aranır ("bank" → "Bankası", "Onlinebanking"). Sezgiseldir.
const ENGELLI_BASLIK: &[&str] = &[
    "bank", "iban", "paypal", "alipay", "支付宝", "bitwarden", "lastpass", "1password", "dashlane",
    // tr, en
    "internet şube", "internet sube", "mobil şube", "mobil sube", "şifre yöneticisi", "sifre yoneticisi", "parola yöneticisi",
    "password manager", "windows güvenliği", "windows guvenligi", "windows security",
    // de
    "sparkasse", "passwort-manager", "passwortmanager", "kennwort-manager", "kennwortmanager", "windows-sicherheit",
    // fr, es, pt, it
    "banque", "gestionnaire de mots de passe", "sécurité windows",
    "banco", "banca", "gestor de contraseñas", "administrador de contraseñas", "seguridad de windows",
    "bancári", "gerenciador de senhas", "segurança do windows",
    "gestore delle password", "gestione password", "gestore password", "sicurezza di windows",
    // pl, ru
    "menedżer haseł", "menedżera haseł", "zabezpieczenia windows",
    "банк", "менеджер паролей", "диспетчер паролей", "безопасность windows",
    // ja, ko, zh
    "銀行", "バンキング", "パスワードマネージャー", "パスワード マネージャー", "windows セキュリティ",
    "은행", "뱅킹", "비밀번호 관리자", "암호 관리자", "windows 보안",
    "银行", "网银", "密码管理", "windows 安全",
];

/// "Veri tabanı" ve "görsel bankası" anlamına gelen, banka olmayan sözler; başlığın geri kalanı yine aranır.
const BANKA_DEGIL: &[&str] = &[
    "datenbank", "banque de données", "banques de données", "banque d'images", "banco de datos", "bancos de datos", "banco de dados",
    "bancos de dados", "banca dati", "banche dati", "bank danych", "банк данных",
];

/// Başlıkta geçerse "dur ve kart aç": ödeme, şifre, silme, kurma, gönderme ekranları. Tam kelime (ya da söz) aranır;
/// sondaki `*` "böyle başlayan kelime" demektir (çekimli diller). Japonca, Korece ve Çincede kelime arası boşluk
/// olmadığından bu dillerin sözleri metnin her yerinde aranır.
const KART_KELIMELERI: &[&str] = &[
    // tr
    "ödeme", "odeme", "satın", "havale", "eft", "şifre", "sifre", "parola", "sil", "kur", "gönder", "gonder",
    // en
    "payment", "checkout", "purchase", "money transfer", "password", "delete", "remove", "uninstall", "install", "setup", "send",
    // de
    "zahlung*", "bezahl*", "kasse", "kaufen", "überweis*", "passwort*", "kennwort*", "lösch*", "entfernen", "deinstall*", "installier*",
    "einrichten", "senden", "absenden", "abschicken",
    // fr
    "paiement*", "payer", "payez", "achat*", "acheter", "achetez", "virement*", "mot de passe", "mots de passe", "supprim*",
    "suppression", "effacer", "retirer", "désinstall*", "installer", "installez", "installation", "envoyer", "envoyez", "envoi",
    // es
    "pago*", "pagar", "compra*", "tramitar pedido", "transferencia*", "contraseña*", "eliminar", "elimina", "borrar", "quitar",
    "desinstal*", "instalar", "instalación", "enviar", "envío",
    // pt
    "pagamento*", "transferência*", "senha*", "excluir", "exclusão", "apagar", "remover", "instalação", "instalador", "envio",
    // it
    "pagament*", "paga", "pagare", "acquist*", "bonifico", "eliminare", "cancella", "cancellare", "rimuov*", "disinstall*", "installa",
    "installare", "installazione", "invia", "inviare", "invio",
    // pl
    "płatnoś*", "zapłać", "zapłac*", "opłać", "kup", "kupić", "kupuj*", "przelew*", "hasło", "hasła", "haseł", "usuń", "usuw*", "usun*",
    "skasuj", "odinstal*", "zainstal*", "instaluj*", "instalacj*", "instalator*", "wyślij", "wysłać", "wysyłan*",
    // ru
    "оплат*", "платеж*", "платёж*", "заплатить", "купить", "покупк*", "оформить заказ", "перевод денег", "перевести деньги", "парол*",
    "удалить", "удалите", "удаление", "удаления", "стереть", "деинсталл*", "установить", "установк*", "отправ*",
    // ja
    "支払", "決済", "お会計", "購入", "注文", "振込", "送金", "パスワード", "暗証番号", "削除", "消去", "アンインストール",
    "インストール", "セットアップ", "送信",
    // ko
    "결제", "지불", "구매", "주문", "이체", "송금", "비밀번호", "암호", "삭제", "제거", "설치", "보내기", "전송",
    // zh
    "支付", "付款", "结账", "结算", "购买", "下单", "转账", "汇款", "密码", "口令", "删除", "移除", "卸载", "清空", "安装", "发送",
];

/// Yalnız sayfa içi düğme adlarında aranan ek kelimeler (14c-2): yayınla, paylaş, öde/al.
const OGE_EK_KELIMELERI: &[&str] = &[
    "yayınla", "yayinla", "paylaş", "paylas", "öde", "publish", "share", "pay", "buy",
    "veröffentlich*", "teilen", "zahlen", "kauf", "bestellen", "commander", "publier", "publiez", "partager", "partagez", "publicar", "publica",
    "compartir", "comparte", "compartilhar", "comprar", "pubblica", "pubblicare", "condividi", "condividere", "compra", "opublikuj",
    "publikuj", "udostępnij", "zamawiam", "опубликовать", "поделиться", "заказать",
    "公開", "投稿", "共有", "게시", "공유", "发布", "发表", "分享", "共享",
];

/// Kelime aralarında boşluk bırakılmayan yazılar: kana, hanzi/kanji, hangul.
fn bitisik_yazi(k: &str) -> bool {
    k.chars().next().is_some_and(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}'))
}

/// `metin`: `kelimeler` çıktısı. Bulunan kelime `*` olmadan döner (kartta görünür).
fn kelime_bul(metin: &str, liste: &[&'static str]) -> Option<&'static str> {
    liste.iter().find_map(|k| {
        let kok = k.strip_suffix('*');
        let yalin = kok.unwrap_or(k);
        let var = metin.match_indices(yalin).any(|(i, _)| {
            bitisik_yazi(yalin) || metin[..i].ends_with(' ') && (kok.is_some() || metin[i + yalin.len()..].starts_with(' '))
        });
        var.then_some(yalin)
    })
}

/// Düğme/menü öğesi adında hassas kelime. Ad dış içeriktir: yalnız eşleştirmede okunur.
pub fn oge_kelimesi(ad: &str) -> Option<&'static str> {
    let metin = kelimeler(ad);
    kelime_bul(&metin, KART_KELIMELERI).or_else(|| kelime_bul(&metin, OGE_EK_KELIMELERI))
}

/// Küçük harf. "İ".to_lowercase() birleşik nokta üretip kelimeyi böler: önce düz "i".
fn kucult(metin: &str) -> String {
    metin.replace('İ', "i").to_lowercase()
}

/// Küçük harfli kelimeler, her birinin iki yanında tek boşluk: " dosyayı sil ".
fn kelimeler(baslik: &str) -> String {
    let mut cikis = String::from(" ");
    for k in kucult(baslik).split(|c: char| !c.is_alphanumeric()).filter(|k| !k.is_empty()) {
        cikis.push_str(k);
        cikis.push(' ');
    }
    cikis
}

/// Bu pencereye dokunulabilir mi? `None` = engel yok.
pub fn engel(p: &Pencere) -> Option<Engel> {
    if p.yukseltilmis {
        return Some(Engel::Engelli(tr("yönetici olarak çalışan pencere").into()));
    }
    if ENGELLI_EXE.contains(&p.exe.as_str()) {
        return Some(Engel::Engelli(trf!("engelli uygulama: {0}", p.exe)));
    }
    // Boşluk türleri (bölünmez, tam genişlik) düz boşluk sayılır.
    let mut kucuk = kucult(&p.baslik).split_whitespace().collect::<Vec<_>>().join(" ").replace('’', "'");
    for k in BANKA_DEGIL {
        kucuk = kucuk.replace(k, " ");
    }
    if let Some(k) = ENGELLI_BASLIK.iter().find(|k| kucuk.contains(**k)) {
        return Some(Engel::Engelli(trf!("engelli sayfa ({0})", k)));
    }
    kelime_bul(&kelimeler(&p.baslik), KART_KELIMELERI).map(|k| Engel::Kart(k.to_owned()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DurNeden {
    /// Gerçek fare/klavye girdisi.
    Girdi,
    /// İzinli listede olmayan uygulama (exe adı).
    ListeDisi(String),
    /// Ödeme/silme/kurma/şifre ekranı (tetikleyen kelime).
    Kart(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Son {
    Tamam,
    Kullanici,
    Sure,
    Adim,
    Engelli(String),
    ZamanAsimi,
    /// Ctrl+Alt+Z, Esc 1 sn, acil durdurma ya da seviye/Deneysel kapandı.
    Acil,
    /// Zody'nin isteği hata verdi (kısa neden).
    Hata(String),
}

impl Son {
    pub fn kod(&self) -> &'static str {
        match self {
            Son::Tamam => "done",
            Son::Kullanici => "user",
            Son::Sure => "time",
            Son::Adim => "steps",
            Son::Engelli(_) => "blocked",
            Son::ZamanAsimi => "timeout",
            Son::Acil => "emergency",
            Son::Hata(_) => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Durum {
    Calisiyor,
    Duraklatildi { baslangic_ms: u64, neden: DurNeden },
    Bitti(Son),
}

/// Bir araç çağrısının reddedilme nedeni. Metin Zody'ye gider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ret {
    Duraklatildi(DurNeden),
    GeriSayim(u64),
    Bitti(Son),
}

impl Ret {
    pub fn ileti(&self) -> String {
        match self {
            Ret::Duraklatildi(DurNeden::Girdi) => "Kullanıcı fareyi/klavyeyi kullandı; görev duraklatıldı. Kullanıcıdan cevap bekle, hiçbir şey yapma.".into(),
            Ret::Duraklatildi(DurNeden::ListeDisi(a)) => format!("'{a}' izinli uygulamalarda yok; görev duraklatıldı, kullanıcıdan yeni izin istendi. Bekle."),
            Ret::Duraklatildi(DurNeden::Kart(k)) => format!("Hassas bir ekran ('{k}'); görev duraklatıldı, kullanıcıya soruldu. Bekle."),
            Ret::GeriSayim(ms) => format!("Kullanıcı devam dedi; {} sn sonra devam edilebilir.", ms.div_ceil(1000)),
            Ret::Bitti(s) => format!("Görev bitti ({}); başka araç çağırma.", s.kod()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gorev {
    pub metin: String,
    izinli: Vec<String>,
    sure_ms: u64,
    adim_siniri: u32,
    baslangic_ms: u64,
    adim: u32,
    durum: Durum,
    geri_sayim_bitis: u64,
    /// Kullanıcının kartla onayladığı hassas ekran anahtarları ("exe|kelime|başlık"; yeni sayfa/başlık yeniden sorar).
    onayli_kartlar: Vec<String>,
    /// Düğme adı yüzünden bekleyen kartın anahtarı ve onaylanmış tek basışlık düğme anahtarı (14c-2).
    bekleyen_oge: Option<String>,
    onayli_oge: Option<String>,
}

fn temiz_liste(liste: Vec<String>) -> Vec<String> {
    let mut cikis: Vec<String> = Vec::new();
    for e in liste.iter().map(|e| exe_adi(e)).filter(|e| !e.is_empty()) {
        if !cikis.contains(&e) {
            cikis.push(e);
        }
    }
    cikis
}

impl Gorev {
    /// Yeni görev. `izinli` boş olamaz; engelli uygulamalar listeden atılır (kalmazsa hata).
    /// Süre/adım istenmezse üst sınır; istenirse alt/üst sınıra çekilir.
    pub fn yeni(metin: &str, izinli: Vec<String>, sure_dk: Option<u64>, adim: Option<u32>, simdi_ms: u64) -> Result<Self, String> {
        let metin = metin.trim();
        if metin.is_empty() {
            return Err(tr("Görev metni boş.").into());
        }
        let izinli: Vec<String> = temiz_liste(izinli)
            .into_iter()
            .filter(|e| !matches!(engel(&Pencere { exe: e.clone(), ..Pencere::default() }), Some(Engel::Engelli(_))))
            .collect();
        if izinli.is_empty() {
            return Err(tr("İzinli uygulama listesi boş (engelli uygulamalar eklenemez).").into());
        }
        let sure = sure_dk.unwrap_or(SURE_EN_COK_DK).clamp(SURE_EN_AZ_DK, SURE_EN_COK_DK);
        let adim = adim.unwrap_or(ADIM_EN_COK).clamp(ADIM_EN_AZ, ADIM_EN_COK);
        Ok(Self {
            metin: metin.chars().take(300).collect(),
            izinli,
            sure_ms: sure * 60_000,
            adim_siniri: adim,
            baslangic_ms: simdi_ms,
            adim: 0,
            durum: Durum::Calisiyor,
            geri_sayim_bitis: 0,
            onayli_kartlar: Vec::new(),
            bekleyen_oge: None,
            onayli_oge: None,
        })
    }

    pub fn durum(&self) -> &Durum {
        &self.durum
    }

    pub fn adim(&self) -> u32 {
        self.adim
    }

    pub fn adim_siniri(&self) -> u32 {
        self.adim_siniri
    }

    pub fn sure_ms(&self) -> u64 {
        self.sure_ms
    }

    pub fn izinli(&self) -> &[String] {
        &self.izinli
    }

    pub fn bitti(&self) -> bool {
        matches!(self.durum, Durum::Bitti(_))
    }

    pub fn kalan_ms(&self, simdi_ms: u64) -> u64 {
        self.sure_ms.saturating_sub(simdi_ms.saturating_sub(self.baslangic_ms))
    }

    /// Her araç çağrısından önce: süre, adım, duraklama ve pencere engelleri. Geçerse adım sayılır ve yeni adım no döner.
    /// `pencereler`: ön plan penceresi (+ imlecin altındaki pencere); hepsi denetlenir.
    pub fn onay(&mut self, simdi_ms: u64, pencereler: &[Pencere]) -> Result<u32, Ret> {
        self.onay_ogeli(simdi_ms, pencereler, None)
    }

    /// `onay` + basılacak düğmenin adı (UI Automation): hassas adlıysa kart ister; onay tek basışlıktır.
    pub fn onay_ogeli(&mut self, simdi_ms: u64, pencereler: &[Pencere], dugme: Option<&str>) -> Result<u32, Ret> {
        if let Durum::Bitti(s) = &self.durum {
            return Err(Ret::Bitti(s.clone()));
        }
        if let Some(s) = self.zaman_kontrol(simdi_ms) {
            return Err(Ret::Bitti(s));
        }
        if let Durum::Duraklatildi { neden, .. } = &self.durum {
            return Err(Ret::Duraklatildi(neden.clone()));
        }
        if simdi_ms < self.geri_sayim_bitis {
            return Err(Ret::GeriSayim(self.geri_sayim_bitis - simdi_ms));
        }
        if self.adim >= self.adim_siniri {
            self.durum = Durum::Bitti(Son::Adim);
            return Err(Ret::Bitti(Son::Adim));
        }
        for p in pencereler {
            match engel(p) {
                Some(Engel::Engelli(n)) => {
                    self.durum = Durum::Bitti(Son::Engelli(n.clone()));
                    return Err(Ret::Bitti(Son::Engelli(n)));
                }
                Some(Engel::Kart(k)) if !self.onayli_kartlar.contains(&kart_anahtari(&p.exe, &k, &p.baslik)) => {
                    let neden = DurNeden::Kart(k);
                    self.durum = Durum::Duraklatildi { baslangic_ms: simdi_ms, neden: neden.clone() };
                    return Err(Ret::Duraklatildi(neden));
                }
                _ => {}
            }
            if !p.exe.is_empty() && !self.izinli.contains(&p.exe) {
                let neden = DurNeden::ListeDisi(p.exe.clone());
                self.durum = Durum::Duraklatildi { baslangic_ms: simdi_ms, neden: neden.clone() };
                return Err(Ret::Duraklatildi(neden));
            }
            if p.exe.is_empty() {
                // Hangi uygulama olduğu bilinmiyor: izinli sayılamaz.
                let neden = DurNeden::ListeDisi("bilinmeyen".into());
                self.durum = Durum::Duraklatildi { baslangic_ms: simdi_ms, neden: neden.clone() };
                return Err(Ret::Duraklatildi(neden));
            }
        }
        if let Some(ad) = dugme
            && let Some(k) = oge_kelimesi(ad)
        {
            // Son pencere: tıklamada imlecin altındaki, tuşta ön plandaki.
            let (exe, baslik) = pencereler.last().map(|p| (p.exe.as_str(), p.baslik.as_str())).unwrap_or_default();
            let anahtar = format!("{}|{}", kart_anahtari(exe, k, baslik), ad.to_lowercase());
            if self.onayli_oge.as_deref() != Some(anahtar.as_str()) {
                let neden = DurNeden::Kart(k.to_owned());
                self.bekleyen_oge = Some(anahtar);
                self.durum = Durum::Duraklatildi { baslangic_ms: simdi_ms, neden: neden.clone() };
                return Err(Ret::Duraklatildi(neden));
            }
            self.onayli_oge = None;
        }
        self.adim += 1;
        Ok(self.adim)
    }

    /// Girdiden hemen önceki yan etkisiz denetim (14c L3): görev çalışıyor ve pencereler hâlâ dokunulabilir mi.
    pub fn hala_uygun(&self, pencereler: &[Pencere]) -> bool {
        matches!(self.durum, Durum::Calisiyor)
            && !pencereler.is_empty()
            && pencereler.iter().all(|p| {
                let engelsiz = match engel(p) {
                    None => true,
                    Some(Engel::Kart(k)) => self.onayli_kartlar.contains(&kart_anahtari(&p.exe, &k, &p.baslik)),
                    Some(Engel::Engelli(_)) => false,
                };
                engelsiz && self.izinli.contains(&p.exe)
            })
    }

    /// Süre doldu mu / duraklama 30 sn'yi aştı mı. Dolduysa görevi bitirir. Zamanlayıcı ve `onay` çağırır.
    pub fn zaman_kontrol(&mut self, simdi_ms: u64) -> Option<Son> {
        if self.bitti() {
            return None;
        }
        let son = if simdi_ms.saturating_sub(self.baslangic_ms) >= self.sure_ms {
            Some(Son::Sure)
        } else if let Durum::Duraklatildi { baslangic_ms, .. } = &self.durum {
            (simdi_ms.saturating_sub(*baslangic_ms) >= DURAKLAMA_ZAMAN_ASIMI_MS).then_some(Son::ZamanAsimi)
        } else {
            None
        };
        if let Some(s) = &son {
            self.durum = Durum::Bitti(s.clone());
        }
        son
    }

    /// Gerçek kullanıcı girdisi: çalışıyorsa duraklar (geri sayım sırasındaysa yeniden). `true` = durum değişti.
    pub fn gercek_girdi(&mut self, simdi_ms: u64) -> bool {
        if matches!(self.durum, Durum::Calisiyor) {
            self.durum = Durum::Duraklatildi { baslangic_ms: simdi_ms, neden: DurNeden::Girdi };
            self.geri_sayim_bitis = 0;
            return true;
        }
        false
    }

    /// Kullanıcı "Devam" dedi (yalnız girdi duraklamasında). 3 sn geri sayım başlar.
    pub fn devam(&mut self, simdi_ms: u64) -> Result<(), String> {
        match &self.durum {
            Durum::Duraklatildi { neden: DurNeden::Girdi, .. } => {
                self.durum = Durum::Calisiyor;
                self.geri_sayim_bitis = simdi_ms + GERI_SAYIM_MS;
                Ok(())
            }
            Durum::Duraklatildi { .. } => Err(tr("Bu duraklama için ayrı onay gerekir.").into()),
            _ => Err(tr("Görev duraklatılmış değil.").into()),
        }
    }

    /// Liste dışı uygulama için onaylı kart: uygulama listeye girer, görev sürer. Engelli uygulama eklenmez.
    pub fn liste_disi_onayla(&mut self) -> Result<(), String> {
        let Durum::Duraklatildi { neden: DurNeden::ListeDisi(exe), .. } = &self.durum else {
            return Err(tr("Bekleyen uygulama izni yok.").into());
        };
        let exe = exe.clone();
        if exe.is_empty() || exe == "bilinmeyen" || matches!(engel(&Pencere { exe: exe.clone(), ..Pencere::default() }), Some(Engel::Engelli(_))) {
            return Err(tr("Bu uygulamaya izin verilemez.").into());
        }
        if !self.izinli.contains(&exe) {
            self.izinli.push(exe);
        }
        self.durum = Durum::Calisiyor;
        Ok(())
    }

    /// Hassas ekran (ödeme/silme…) için onaylı kart: bu uygulama+kelime bir daha sorulmaz.
    pub fn kart_onayla(&mut self, exe: &str, baslik: &str) -> Result<(), String> {
        let Durum::Duraklatildi { neden: DurNeden::Kart(k), .. } = &self.durum else {
            return Err(tr("Bekleyen onay kartı yok.").into());
        };
        if let Some(oge) = self.bekleyen_oge.take() {
            self.onayli_oge = Some(oge);
        } else {
            let anahtar = kart_anahtari(&exe_adi(exe), k, baslik);
            self.onayli_kartlar.push(anahtar);
        }
        self.durum = Durum::Calisiyor;
        Ok(())
    }

    /// K5: kart üzerinde çip çıkarma. En az 1 uygulama kalır; listeye ekleme yolu yok.
    pub fn izin_kaldir(&mut self, exe: &str) -> bool {
        let e = exe_adi(exe);
        if self.izinli.len() > 1 && self.izinli.contains(&e) {
            self.izinli.retain(|x| *x != e);
            return true;
        }
        false
    }

    pub fn bitir(&mut self, son: Son) {
        if !self.bitti() {
            self.durum = Durum::Bitti(son);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(exe: &str, baslik: &str) -> Pencere {
        Pencere { exe: exe.into(), baslik: baslik.into(), yukseltilmis: false }
    }

    fn gorev() -> Gorev {
        Gorev::yeni("YouTube'da müzik aç", vec!["chrome".into(), "C:\\x\\Spotify.exe".into()], None, None, 0).unwrap()
    }

    #[test]
    fn sinirlar_yalniz_asagi_cekilir() {
        let g = gorev();
        assert_eq!((g.sure_ms(), g.adim_siniri()), (10 * 60_000, 50));
        let g = Gorev::yeni("x", vec!["a".into()], Some(99), Some(999), 0).unwrap();
        assert_eq!((g.sure_ms(), g.adim_siniri()), (10 * 60_000, 50), "üst sınır aşılamaz");
        let g = Gorev::yeni("x", vec!["a".into()], Some(0), Some(1), 0).unwrap();
        assert_eq!((g.sure_ms(), g.adim_siniri()), (2 * 60_000, 10), "alt sınır korunur");
        let g = Gorev::yeni("x", vec!["a".into()], Some(5), Some(20), 0).unwrap();
        assert_eq!((g.sure_ms(), g.adim_siniri()), (5 * 60_000, 20));
    }

    #[test]
    fn bos_metin_bos_liste_ve_engelli_uygulama() {
        assert!(Gorev::yeni("  ", vec!["a".into()], None, None, 0).is_err());
        assert!(Gorev::yeni("x", vec![], None, None, 0).is_err());
        assert!(Gorev::yeni("x", vec!["KeePass.exe".into()], None, None, 0).is_err(), "yalnız engelli: liste boş sayılır");
        let g = Gorev::yeni("x", vec!["keepass".into(), "chrome".into()], None, None, 0).unwrap();
        assert_eq!(g.izinli(), ["chrome"]);
        let g = Gorev::yeni("x", vec!["Chrome.exe".into(), "chrome".into()], None, None, 0).unwrap();
        assert_eq!(g.izinli(), ["chrome"], "yinelenen atılır");
    }

    #[test]
    fn adim_sayaci_ve_sinir() {
        let mut g = Gorev::yeni("x", vec!["chrome".into()], None, Some(10), 0).unwrap();
        for i in 1..=10 {
            assert_eq!(g.onay(1000, &[p("chrome", "YouTube")]), Ok(i));
        }
        assert_eq!(g.onay(1000, &[p("chrome", "YouTube")]), Err(Ret::Bitti(Son::Adim)));
        assert!(g.bitti());
        assert_eq!(g.adim(), 10);
        assert_eq!(g.onay(1000, &[]), Err(Ret::Bitti(Son::Adim)), "biten görev bir daha çalışmaz");
    }

    #[test]
    fn sure_siniri() {
        let mut g = Gorev::yeni("x", vec!["chrome".into()], Some(2), None, 5_000).unwrap();
        assert_eq!(g.kalan_ms(5_000), 120_000);
        assert!(g.onay(5_000 + 119_999, &[p("chrome", "")]).is_ok());
        assert_eq!(g.onay(5_000 + 120_000, &[p("chrome", "")]), Err(Ret::Bitti(Son::Sure)));
        assert_eq!(g.kalan_ms(10_000_000), 0);
    }

    #[test]
    fn engel_listesi_eslesmesi() {
        let e = |x: &Pencere| engel(x);
        assert!(matches!(e(&p("keepassxc", "Veritabanı")), Some(Engel::Engelli(_))));
        assert!(matches!(e(&p("systemsettings", "Ayarlar")), Some(Engel::Engelli(_))));
        assert!(matches!(e(&p("zodyvel", "Zodyvel")), Some(Engel::Engelli(_))), "kendi kartını tıklayamaz");
        assert!(matches!(e(&p("chrome", "Ziraat Bankası - İnternet Şube")), Some(Engel::Engelli(_))));
        assert!(matches!(e(&p("chrome", "PayPal: Giriş")), Some(Engel::Engelli(_))));
        assert!(matches!(e(&Pencere { exe: "powershell".into(), baslik: "Yönetici: Windows PowerShell".into(), yukseltilmis: true }), Some(Engel::Engelli(_))));
        for x in ["powershell", "windowsterminal", "regedit", "taskmgr", "cmd", "code", "wsl", "python", "node", "rundll32", "msiexec", "searchhost"] {
            assert!(matches!(e(&p(x, "x")), Some(Engel::Engelli(_))), "{x}");
        }
        assert_eq!(e(&p("chrome", "YouTube")), None);
        assert_eq!(e(&p("notepad", "kurs notları - Not Defteri")), None, "kelime içi eşleşme yok: kurs ≠ kur");
        assert_eq!(e(&p("explorer", "Silahlar")), None);
        assert!(yazi_yasak("explorer") && !yazi_yasak("notepad"));
    }

    #[test]
    fn hassas_ekran_kart_ister_ve_onaydan_sonra_sormaz() {
        let mut g = Gorev::yeni("x", vec!["explorer".into()], None, None, 0).unwrap();
        let dlg = p("explorer", "Dosyayı Sil");
        assert_eq!(g.onay(10, std::slice::from_ref(&dlg)), Err(Ret::Duraklatildi(DurNeden::Kart("sil".into()))));
        assert!(g.onay(11, &[p("explorer", "x")]).is_err(), "duraklıyken araç yok");
        assert!(g.liste_disi_onayla().is_err(), "yanlış onay türü");
        g.kart_onayla("Explorer.exe", "Dosyayı Sil").unwrap();
        assert_eq!(g.onay(12, &[dlg]), Ok(1));
        assert_eq!(g.adim(), 1, "reddedilen çağrılar adım saymaz");
    }

    #[test]
    fn kart_onayi_yalniz_ayni_baslik_icin_gecerli() {
        let mut g = Gorev::yeni("x", vec!["explorer".into()], None, None, 0).unwrap();
        assert!(g.onay(10, &[p("explorer", "Dosyayı Sil")]).is_err());
        g.kart_onayla("explorer", "Dosyayı Sil").unwrap();
        assert!(g.onay(11, &[p("explorer", "Dosyayı Sil")]).is_ok());
        assert_eq!(g.onay(12, &[p("explorer", "Hesabı Sil")]), Err(Ret::Duraklatildi(DurNeden::Kart("sil".into()))), "yeni başlık yeniden sorar");
    }
    #[test]
    fn hassas_dugme_kart_ister_ve_onay_tek_basisliktir() {
        let mut g = gorev();
        let w = [p("chrome", "Gelen kutusu")];
        assert_eq!(g.onay_ogeli(1, &w, Some("Gönder")), Err(Ret::Duraklatildi(DurNeden::Kart("gönder".into()))));
        g.kart_onayla("chrome", "Gelen kutusu").unwrap();
        assert_eq!(g.onay_ogeli(2, &w, Some("Gönder")), Ok(1));
        assert!(g.onay_ogeli(3, &w, Some("Gönder")).is_err(), "ikinci basış yeniden sorar");
        g.kart_onayla("chrome", "Gelen kutusu").unwrap();
        assert!(g.onay_ogeli(4, &w, Some("Sil")).is_err(), "onay başka düğmeye geçmez");
        let mut g = gorev();
        assert_eq!(g.onay_ogeli(1, &w, Some("Oynat")), Ok(1));
        assert_eq!(oge_kelimesi("SİL"), Some("sil"));
        assert_eq!(oge_kelimesi("Publish post"), Some("publish"));
        assert_eq!(oge_kelimesi("Silahlar"), None);
    }

    #[test]
    fn her_dilde_banka_ve_sifre_yoneticisi_engellenir() {
        let basliklar = [
            ("tr", "Ziraat BANKASI İnternet Şube"), ("en", "Password Manager"), ("de", "Mein Konto – Sparkasse"), ("fr", "Banque Populaire"),
            ("es", "Banco Santander"), ("pt", "Gerenciador de senhas do Google"), ("it", "Banca Intesa"), ("pl", "Menedżer haseł Google"),
            ("ru", "Сбербанк Онлайн"), ("ja", "三菱UFJ銀行"), ("ko", "국민은행 인터넷뱅킹"), ("zh", "中国工商银行"),
        ];
        assert_eq!(basliklar.map(|b| b.0), crate::lang::LANGS.map(|l| l.0), "her dilin örneği olmalı");
        for (dil, b) in basliklar {
            assert!(matches!(engel(&p("chrome", b)), Some(Engel::Engelli(_))), "{dil}: {b}");
        }
        for b in ["Datenbank – Dokumentation", "Banco de dados", "Banca dati", "Банк данных"] {
            assert_eq!(engel(&p("chrome", b)), None, "{b}");
        }
        assert!(engel(&p("chrome", "Datenbank | Deutsche Bank")).is_some(), "ikinci söz yine aranır");
    }

    #[test]
    fn her_dilde_odeme_sifre_silme_kurma_gonderme_sorar() {
        let sozler: [(&str, [&str; 5]); 12] = [
            ("tr", ["Ödeme", "Şifre değiştir", "Sil", "Kur", "Gönder"]),
            ("en", ["Checkout", "Change password", "Delete", "Install", "Send"]),
            ("de", ["Zahlungsart wählen", "Passwort ändern", "Löschen", "Jetzt installieren", "Senden"]),
            ("fr", ["Paiement sécurisé", "Mot de passe oublié", "Supprimer", "Installer", "Envoyer"]),
            ("es", ["Método de pago", "Cambiar contraseña", "Eliminar", "Instalar", "Enviar"]),
            ("pt", ["Pagamento", "Alterar senha", "Excluir", "Instalar", "Enviar"]),
            ("it", ["Pagamento", "Cambia password", "Elimina", "Installa", "Invia"]),
            ("pl", ["Płatność", "Zmień hasło", "Usuń", "Zainstaluj", "Wyślij"]),
            ("ru", ["Оплата заказа", "Сменить пароль", "Удалить", "Установить", "Отправить"]),
            ("ja", ["お支払い方法", "パスワードを変更", "削除する", "今すぐインストール", "送信する"]),
            ("ko", ["결제하기", "비밀번호 변경", "삭제하기", "지금 설치", "보내기"]),
            ("zh", ["确认支付", "修改密码", "删除文件", "立即安装", "发送消息"]),
        ];
        assert_eq!(sozler.map(|s| s.0), crate::lang::LANGS.map(|l| l.0), "her dilin örneği olmalı");
        for (dil, s) in sozler {
            for b in s {
                assert!(matches!(engel(&p("chrome", b)), Some(Engel::Kart(_))), "{dil}: {b}");
                assert!(oge_kelimesi(b).is_some(), "{dil}: {b}");
            }
        }
        for b in ["Удалённый доступ", "Payload", "Kupferdraht", "설정", "設定", "Reproducir"] {
            assert_eq!(oge_kelimesi(b), None, "{b}");
        }
    }

    #[test]
    fn son_denetim_pencere_degisince_reddeder() {
        let mut g = gorev();
        assert!(g.hala_uygun(&[p("chrome", "YouTube")]));
        assert!(!g.hala_uygun(&[]));
        assert!(!g.hala_uygun(&[p("chrome", "YouTube"), p("discord", "x")]));
        assert!(!g.hala_uygun(&[p("keepass", "x")]));
        assert!(!g.hala_uygun(&[p("chrome", "Hesabı Sil")]));
        assert!(g.gercek_girdi(1));
        assert!(!g.hala_uygun(&[p("chrome", "YouTube")]));
    }

    #[test]
    fn liste_disi_uygulama_duraklatir_ve_onayla_eklenir() {
        let mut g = gorev();
        assert_eq!(g.onay(1, &[p("discord", "Genel")]), Err(Ret::Duraklatildi(DurNeden::ListeDisi("discord".into()))));
        g.liste_disi_onayla().unwrap();
        assert!(g.izinli().contains(&"discord".to_owned()));
        assert_eq!(g.onay(2, &[p("discord", "Genel")]), Ok(1));
    }

    #[test]
    fn engelli_uygulama_gorevi_bitirir_ve_onaylanamaz() {
        let mut g = gorev();
        let r = g.onay(1, &[p("chrome", "x"), p("bitwarden", "Kasa")]);
        assert!(matches!(r, Err(Ret::Bitti(Son::Engelli(_)))));
        assert!(g.bitti());
        // Imleç altındaki ikinci pencere de denetlenir; bilinmeyen exe izinli sayılmaz.
        let mut g = gorev();
        assert!(matches!(g.onay(1, &[p("", "?")]), Err(Ret::Duraklatildi(DurNeden::ListeDisi(_)))));
        assert!(g.liste_disi_onayla().is_err(), "bilinmeyen uygulamaya izin verilemez");
    }

    #[test]
    fn girdi_duraklamasi_geri_sayim_ve_zaman_asimi() {
        let mut g = gorev();
        assert!(g.gercek_girdi(100));
        assert!(!g.gercek_girdi(101), "zaten duraklı");
        assert_eq!(g.onay(200, &[p("chrome", "")]), Err(Ret::Duraklatildi(DurNeden::Girdi)));
        g.devam(1_000).unwrap();
        assert_eq!(g.onay(2_000, &[p("chrome", "")]), Err(Ret::GeriSayim(2_000)));
        // Geri sayımda fare yine oynadı: yeniden duraklar.
        assert!(g.gercek_girdi(2_500));
        assert!(g.devam(5_000).is_ok());
        assert_eq!(g.onay(7_999, &[p("chrome", "")]), Err(Ret::GeriSayim(1)));
        assert_eq!(g.onay(8_000, &[p("chrome", "")]), Ok(1));
        // 30 sn cevapsız kalırsa biter.
        assert!(g.gercek_girdi(10_000));
        assert_eq!(g.zaman_kontrol(39_999), None);
        assert_eq!(g.zaman_kontrol(40_000), Some(Son::ZamanAsimi));
        assert!(g.bitti());
        assert!(g.devam(41_000).is_err());
    }

    #[test]
    fn izin_kaldir_en_az_bir_kalir() {
        let mut g = gorev();
        assert!(g.izin_kaldir("Spotify.exe"));
        assert!(!g.izin_kaldir("chrome"), "son uygulama çıkarılamaz");
        assert_eq!(g.izinli(), ["chrome"]);
        assert!(!g.izin_kaldir("yok"));
    }

    #[test]
    fn bitir_ilk_nedeni_korur() {
        let mut g = gorev();
        g.bitir(Son::Kullanici);
        g.bitir(Son::Tamam);
        assert_eq!(g.durum(), &Durum::Bitti(Son::Kullanici));
        assert_eq!(exe_adi("C:\\Program Files\\Google\\Chrome\\application\\CHROME.EXE"), "chrome");
    }
}
