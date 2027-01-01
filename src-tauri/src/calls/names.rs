//! Discord'un arama düğmelerinin adları, kendi dillerinin hepsinde. Kaynak: Discord'un herkese açık web dosyaları
//! (01.01.2027). Türkçe adlar ayrıca cihazda ölçüldü. Çevrilmemiş dil İngilizce gösterir.

use super::model::Op;

/// Sustur, sağırlaştır, bağlantıyı kes (ikincisi sahne kanalındaki "sessizce kes").
type Row = (&'static str, &'static str, [&'static str; 2]);

const NAMES: [Row; 29] = [
    // bg
    ("Изкл. на звука", "Заглушаване", ["Прекъсни връзката", "Тихо прекъсване на връзката"]),
    // cs
    ("Ztlumit", "Ztlumit zvuk", ["Odpojit", "Tiše odpojit"]),
    // da
    ("Gør stum", "Gør døv", ["Frakobl", "Afbryd diskret"]),
    // de
    ("Stummschalten", "Ein- und Ausgabe deaktivieren", ["Verbindung trennen", "Verbindung still trennen"]),
    // el
    ("Σίγαση", "Κώφωση", ["Αποσύνδεση", "Αθόρυβη αποσύνδεση"]),
    // en
    ("Mute", "Deafen", ["Disconnect", "Disconnect Quietly"]),
    // es
    ("Silenciar", "Ensordecer", ["Desconectar", "Desconectarse en silencio"]),
    // fi
    ("Mykistä", "Hiljennä", ["Katkaise yhteys", "Katkaise yhteys hiljaisesti"]),
    // fr
    ("Rendre muet", "Mettre en sourdine", ["Déconnecter", "Se déconnecter en silence"]),
    // hi
    ("म्यूट करें", "आवाज़ बंद करना", ["डिस्कनेक्ट करें", "चुपके से डिस्कनेक्ट करें"]),
    // hr
    ("Isključi mikrofon", "Isključi zvuk", ["Prekini vezu", "Prekini vezu u tišini"]),
    // hu
    ("Némítás", "Süketítés", ["Szétkapcsolás", "Leválasztás csendben"]),
    // it
    ("Silenzia", "Silenzia l'audio", ["Disconnetti", "Disconnetti silenziosamente"]),
    // ja
    ("ミュート", "スピーカーミュート", ["切断", "こっそり接続切断"]),
    // ko
    ("음소거", "헤드셋 음소거", ["연결 끊기", "조용히 연결 끊기"]),
    // lt
    ("Nutildyti", "Išjungti garsą", ["Atsijungti", "Atsijungti tyliai"]),
    // nl
    ("Dempen", "Onhoorbaar maken", ["Verbinding verbreken", "Verbinding stilletjes verbreken"]),
    // no
    ("Demp", "Slå av lyd", ["Koble fra", "Koble fra diskré"]),
    // pl
    ("Wycisz", "Wyłącz dźwięk", ["Rozłącz", "Rozłącz po cichu"]),
    // pt-BR
    ("Silenciar", "Desativar áudio", ["Desconectar", "Desconectar discretamente"]),
    // ro
    ("Oprește sunetul", "Dezactivează sunetul", ["Deconectează-te", "Deconectează-te discret"]),
    // ru
    ("Заглушить", "Откл. звук", ["Отключиться", "Отключиться без оповещения"]),
    // sv
    ("Tysta", "Ljud av", ["Koppla från", "Koppla från tyst"]),
    // th
    ("ปิดเสียง", "ปิดการได้ยิน", ["ตัดการเชื่อมต่อ", "ยกเลิกการเชื่อมต่อแบบไม่มีเสียง"]),
    // tr
    ("Sustur", "Sağırlaştır", ["Bağlantıyı Kes", "Sessizce Bağlantıyı Kes"]),
    // uk
    ("Заглушити", "Вимкнути звук", ["Відключитися", "Відключитися без сповіщення"]),
    // vi
    ("Tắt âm", "Tắt tiếng", ["Ngắt kết nối", "Ngắt kết nối trong yên lặng"]),
    // zh-CN
    ("静音", "耳机静音", ["断开连接", "安静地断开连接"]),
    // zh-TW
    ("靜音", "拒聽", ["中斷連接", "悄悄中斷連線"]),
];

/// Gelen arama: çalarken pencerenin yanıp sönen başlığı, "aramaya katıl" ve onun yanındaki "kapat". Aynı kaynaktan.
const RINGING: [(&str, &str, &str); 30] = [
    ("Входящо обаждане", "Присъединяване към обаждане", "Затваряне"),
    ("Příchozí hovor", "Přidat se k hovoru", "Zahodit"),
    ("Indkommende opkald", "Deltag i opkald", "Afskedig"),
    ("Eingehender Anruf", "Anruf beitreten", "Verwerfen"),
    ("Εισερχόμενη κλήση", "Συμμετοχή στην κλήση", "Απόρριψη"),
    ("Incoming Call", "Join Call", "Dismiss"),
    ("Llamada entrante", "Unirse a llamada", "Rechazar"),
    ("Llamada entrante", "Unirse a la llamada", "Desestimar"),
    ("Saapuva puhelu", "Liity puheluun", "Sulje"),
    ("Appel entrant", "Se joindre à l'appel", "Ignorer"),
    ("इनकमिंग कॉल", "कॉल को जॉइन करें", "हटा दें"),
    ("Dolazni poziv", "Pridruži se pozivu", "Odbaci"),
    ("Bejövő hívás", "Csatlakozás híváshoz", "Elvetés"),
    ("Chiamata in arrivo", "Unisciti alla chiamata", "Chiudi"),
    ("着信", "通話に参加", "却下する"),
    ("수신 전화", "통화 참가하기", "닫기"),
    ("Gaunamas Skambutis", "Prisijungti prie skambučio", "Atmesti"),
    ("Inkomende oproep", "Meedoen met oproep", "Afwijzen"),
    ("Innkommende anrop", "Bli med i samtalen", "Avvis"),
    ("Połączenie przychodzące", "Dołącz do rozmowy", "Odrzuć"),
    ("Chamada recebida", "Juntar-se à chamada", "Ignorar"),
    ("Apel în intrare", "Alătură-te apelului", "Ignoră"),
    ("Входящий звонок", "Присоединиться к звонку", "Отклонить"),
    ("Inkommande samtal", "Gå med i samtal", "Avvisa"),
    ("มีสายเรียกเข้า", "เข้าร่วมสาย", "ปลดออก"),
    ("Gelen Arama", "Aramaya Katıl", "Kapat"),
    ("Вхідний виклик", "Приєднатися до виклику", "Скасувати"),
    ("Cuộc gọi đến", "Tham Gia Cuộc Gọi", "Hủy bỏ"),
    ("正在来电", "加入通话", "忽略"),
    ("來電", "加入通話", "取消"),
];

/// Pencere başlığı "gelen arama" mı; başka hiçbir başlık tanınmaz.
pub fn is_ringing(title: &str) -> bool {
    let title = fold(title);
    RINGING.iter().any(|(ringing, ..)| fold(ringing) == title)
}

/// "Katıl" ve "kapat" adları, tekrarsız. İkincisi başka düğmelerde de geçer: yalnız "katıl"ın yanındakine bakılır.
pub fn answers() -> [Vec<&'static str>; 2] {
    let list = |pick: fn(&(&'static str, &'static str, &'static str)) -> &'static str| {
        let mut names: Vec<_> = RINGING.iter().map(pick).collect();
        names.sort_unstable();
        names.dedup();
        names
    };
    [list(|r| r.1), list(|r| r.2)]
}

fn pairs() -> impl Iterator<Item = (&'static str, Op)> {
    NAMES.iter().flat_map(|&(mic, deaf, [leave, quiet])| [(mic, Op::Mic), (deaf, Op::Deaf), (leave, Op::Leave), (quiet, Op::Leave)])
}

/// UIA koşuluna girecek adlar, tekrarsız.
pub fn all() -> Vec<&'static str> {
    let mut names: Vec<_> = pairs().map(|(name, _)| name).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Türkçe küçük harf: "I" noktasız, "İ" noktalı küçülür.
fn fold(text: &str) -> String {
    text.trim().replace('I', "ı").replace('İ', "i").to_lowercase()
}

pub fn discord_op(name: &str) -> Option<Op> {
    let name = fold(name);
    pairs().find(|(known, _)| fold(known) == name).map(|(_, op)| op)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_match_whole() {
        assert_eq!(discord_op("Sustur"), Some(Op::Mic));
        assert_eq!(discord_op("SAĞIRLAŞTIR"), Some(Op::Deaf));
        assert_eq!(discord_op("bağlantıyı kes"), Some(Op::Leave));
        assert_eq!(discord_op("Mute"), Some(Op::Mic));
        assert_eq!(discord_op("Silenzia l'audio"), Some(Op::Deaf));
        assert_eq!(discord_op("切断"), Some(Op::Leave));
        for other in ["Unmute", "Mute Channel", "Susturmayı kaldır", "Kanalı sustur", ""] {
            assert_eq!(discord_op(other), None, "{other}");
        }
    }

    #[test]
    fn only_the_whole_ringing_title_counts() {
        for title in ["Gelen Arama", "Incoming Call", "gelen arama", "着信"] {
            assert!(is_ringing(title), "{title}");
        }
        for title in ["Discord", "Discord | Gelen Arama", "(1) Incoming Call", "Aramaya Katıl", ""] {
            assert!(!is_ringing(title), "{title}");
        }
    }

    #[test]
    fn join_is_never_dismiss() {
        let [join, dismiss] = answers().map(|names| names.into_iter().map(fold).collect::<Vec<_>>());
        assert!(join.iter().all(|name| !dismiss.contains(name)));
        assert_eq!(join.len(), 30);
    }

    /// Bir dilin "sustur"u başka dilin "bağlantıyı kes"i olmasın.
    #[test]
    fn no_name_means_two_things() {
        for (name, op) in pairs() {
            assert_eq!(discord_op(name), Some(op), "{name}");
        }
    }
}
