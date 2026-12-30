//! `ring.json`: sürüm numaralı öğe listesi.
//!
//! - Bilinmeyen türdeki, eksik ya da güvensiz hedefli öğe atlanır ve sayılır; geri kalan liste çalışır. Dosya burada hiç
//!   yazılmaz, yani atlanan öğe kaybolmaz.
//! - Arayüze yol ve adres gitmez (`View`), yalnız kimlik gider. Kimlik listenin kuşağını taşır: yenilenen listede eski
//!   kimlik hiçbir şey açmaz.
//! - Program ya Windows'un uygulama kimliğiyle (`id`) ya da bir yolla (`target`) yazılır; komut satırı metni diye bir
//!   alan yok.

use serde::Serialize;
use serde_json::{Map, Value};

pub const VERSION: u64 = 1;
pub const MIN_ITEMS: usize = 4;
pub const MAX_ITEMS: usize = 10;
pub const MAX_SUB: usize = 8;
const MAX_NAME: usize = 40;
const MAX_NOTE: usize = 60;
const MAX_TARGET: usize = 1024;
const MAX_ID: usize = 600;
const COLOR: &str = "#a99bff";

/// Kullanıcıdan kullanıcıya değişen klasörler; hedefin başında `{downloads}` gibi yazılır.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    LocalAppData,
    ProgramFiles,
    Windows,
}

impl Known {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "desktop" => Self::Desktop,
            "documents" => Self::Documents,
            "downloads" => Self::Downloads,
            "pictures" => Self::Pictures,
            "localappdata" => Self::LocalAppData,
            "programfiles" => Self::ProgramFiles,
            "windows" => Self::Windows,
            _ => return None,
        })
    }
}

/// Yerel bir yol. `base` varsa `rest` onun altındadır (boş olabilir), yoksa `rest` `C:\…` biçiminde tam yoldur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub base: Option<Known>,
    pub rest: String,
}

impl Place {
    /// Ağ yolu, aygıt yolu, `..` ve gizli veri akışı (`dosya:akış`) kabul edilmez.
    fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_TARGET || text.chars().any(|c| c.is_control() || "\"/<>|?*".contains(c)) {
            return None;
        }
        let (base, rest) = match text.strip_prefix('{') {
            Some(tail) => {
                let (name, rest) = tail.split_once('}')?;
                let rest = if rest.is_empty() { "" } else { rest.strip_prefix('\\')? };
                (Some(Known::parse(name)?), rest)
            }
            None => {
                let b = text.as_bytes();
                if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
                    return None;
                }
                (None, text)
            }
        };
        let tail = if base.is_some() { rest } else { &rest[3..] };
        let clean = !tail.contains(':') && (tail.is_empty() || tail.trim_end_matches('\\').split('\\').all(|p| !p.is_empty() && p != "." && p != ".."));
        clean.then(|| Self { base, rest: rest.to_owned() })
    }

    /// Windows sondaki nokta ve boşlukları atar: `a.exe.` de `a.exe`'dir.
    fn extension(&self) -> String {
        let name = self.rest.rsplit('\\').next().unwrap_or("").trim_end_matches(['.', ' ']);
        name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
    }
}

/// Çift tıklayınca kod çalıştıran türler: "dosya" öğesi bunları göstermez, program "uygulama" öğesidir.
const RUNS: [&str; 24] = [
    "exe", "com", "scr", "pif", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "msi", "msp", "reg", "cpl", "jar",
    "lnk", "url", "scf", "appref-ms",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Windows'un uygulama kimliği (`shell:AppsFolder` içindeki ad).
    Installed(String),
    App(Place),
    File(Place),
    Web(String),
    /// Uygulamanın kendi işlevi; adını ana uygulama bilir.
    Action(String),
    Group(Vec<Item>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Wait,
    Work,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub note: String,
    pub icon: String,
    pub color: String,
    pub tile: Option<String>,
    pub status: Option<Status>,
    pub badge: Option<u8>,
    /// Kullanıcı uygulamanın kendi simgesi yerine çizimi seçti.
    pub drawn: bool,
    pub kind: Kind,
}

impl Item {
    /// Çizim değil, uygulamanın kendi simgesi gösterilir.
    pub fn own_icon(&self) -> bool {
        !self.drawn && matches!(self.kind, Kind::Installed(_) | Kind::App(_))
    }
}

/// Tek satırın öğesi; geçersizse yok. `parent`: içinde durduğu kategorinin rengi. Kategorinin içi okunmaz ve boş döner:
/// düzenleyici alt satırları tek tek okur.
pub fn row(value: &Value, parent: Option<&str>, actions: &[&str]) -> Option<Item> {
    let o = value.as_object()?;
    if parent.is_none() && o.get("type").and_then(Value::as_str) == Some("group") {
        return dress(o, color(o, "color").unwrap_or_else(|| COLOR.to_owned()), Kind::Group(Vec::new()));
    }
    item(o, parent, actions, &mut 0)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// JSON değil ya da `items` listesi yok.
    Unreadable,
    /// Bizden yeni bir sürüm yazmış.
    Newer(u64),
    /// Geçerli öğe sayısı en azdan küçük.
    TooFew(usize),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable => write!(f, "Dosya okunamadı ya da biçimi bozuk."),
            Self::Newer(v) => write!(f, "Dosya daha yeni bir sürümle yazılmış (sürüm {v})."),
            Self::TooFew(n) => write!(f, "En az {MIN_ITEMS} geçerli öğe gerekiyor, {n} tane var."),
        }
    }
}

#[derive(Debug)]
pub struct List {
    items: Vec<Item>,
    /// Atlanan öğe sayısı (fazlalıklar dahil).
    pub skipped: usize,
    generation: u32,
}

/// Arayüze giden öğe: hedef yok.
#[derive(Clone, Debug, Serialize)]
pub struct View<'a> {
    id: String,
    name: &'a str,
    note: &'a str,
    icon: &'a str,
    color: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    tile: Option<&'a str>,
    /// Kendi simgesi var; ana uygulama onu ayrıca verir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    app: bool,
    /// Uygulamanın kendi işlevi; içeriği değişen kategorileri arayüz buradan tanır.
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    badge: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<Vec<View<'a>>>,
}

impl List {
    /// `actions`: ana uygulamanın şu an sunduğu işlevler; listede olmayan işlev atlanır.
    pub fn parse(text: &str, generation: u32, actions: &[&str]) -> Result<Self, Error> {
        // Windows'un Not Defteri dosyanın başına BOM koyabilir.
        let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Error::Unreadable)?;
        let version = root.get("version").and_then(Value::as_u64).ok_or(Error::Unreadable)?;
        if version > VERSION {
            return Err(Error::Newer(version));
        }
        let rows = root.get("items").and_then(Value::as_array).ok_or(Error::Unreadable)?;
        let mut skipped = 0;
        let items = take(rows, MAX_ITEMS, None, actions, &mut skipped);
        if items.len() < MIN_ITEMS { Err(Error::TooFew(items.len())) } else { Ok(Self { items, skipped, generation }) }
    }

    pub fn view(&self) -> Vec<View<'_>> {
        views(&self.items, &self.generation.to_string())
    }

    /// Uymayan öğeleri çıkarır (`nested`: kategorinin içinde), boşalan kategori de kalkar. Dosyaya dokunmaz; kalan öğe
    /// `MIN_ITEMS`'tan az olabilir.
    pub fn retain(&mut self, fits: impl Fn(&Item, bool) -> bool) {
        self.items.retain_mut(|it| {
            if let Kind::Group(sub) = &mut it.kind {
                sub.retain(|s| fits(s, true));
                return !sub.is_empty();
            }
            fits(it, false)
        });
    }

    /// İlk halkadaki işlevler: kimlik ve ad.
    pub fn actions(&self) -> Vec<(String, String)> {
        let one = |(i, it): (usize, &Item)| match &it.kind {
            Kind::Action(name) => Some((format!("{}-{i}", self.generation), name.clone())),
            _ => None,
        };
        self.items.iter().enumerate().filter_map(one).collect()
    }

    /// Kimliğin öğesi; kategori döner ama açılacak bir şeyi yoktur.
    pub fn find(&self, id: &str) -> Option<&Item> {
        let mut parts = id.split('-');
        if parts.next()? != self.generation.to_string() {
            return None;
        }
        let mut item = self.items.get(parts.next()?.parse::<usize>().ok()?)?;
        if let Some(sub) = parts.next() {
            let Kind::Group(items) = &item.kind else { return None };
            item = items.get(sub.parse::<usize>().ok()?)?;
        }
        parts.next().is_none().then_some(item)
    }
}

fn views<'a>(items: &'a [Item], prefix: &str) -> Vec<View<'a>> {
    let one = |(i, it): (usize, &'a Item)| {
        let id = format!("{prefix}-{i}");
        View {
            name: &it.name,
            note: &it.note,
            icon: &it.icon,
            color: &it.color,
            tile: it.tile.as_deref(),
            app: it.own_icon(),
            action: if let Kind::Action(name) = &it.kind { Some(name) } else { None },
            status: it.status,
            badge: it.badge,
            items: if let Kind::Group(sub) = &it.kind { Some(views(sub, &id)) } else { None },
            id,
        }
    };
    items.iter().enumerate().map(one).collect()
}

/// En çok `max` geçerli öğe; gerisi atlanmış sayılır. `parent`: kategorinin rengi, kategori içinde kategori olmaz.
fn take(rows: &[Value], max: usize, parent: Option<&str>, actions: &[&str], skipped: &mut usize) -> Vec<Item> {
    let mut out = Vec::new();
    for row in rows {
        match row.as_object().filter(|_| out.len() < max).and_then(|o| item(o, parent, actions, skipped)) {
            Some(it) => out.push(it),
            None => *skipped += 1,
        }
    }
    out
}

fn text(o: &Map<String, Value>, key: &str, max: usize) -> Option<String> {
    let raw = o.get(key)?.as_str()?;
    let clean: String = raw.chars().filter(|c| !c.is_control()).collect();
    let clean: String = clean.trim().chars().take(max).collect();
    (!clean.is_empty()).then_some(clean)
}

/// Yalnız `#rrggbb`: değer doğrudan CSS'e gider.
fn color(o: &Map<String, Value>, key: &str) -> Option<String> {
    let c = o.get(key)?.as_str()?;
    (c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).then(|| c.to_lowercase())
}

/// Küçük harf, rakam ve tire: simge ve işlev adları.
fn word(o: &Map<String, Value>, key: &str) -> Option<String> {
    let w = o.get(key)?.as_str()?;
    ((1..=32).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then(|| w.to_owned())
}

fn web(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    // `https://banka.com@kotu.site` gibi yanıltan adresler alınmaz.
    let clean = !host.is_empty() && !host.contains(['@', '\\']) && url.len() <= MAX_TARGET && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"');
    clean.then(|| url.to_owned())
}

/// Windows'un uygulama kimliği.
fn app_id(id: &str) -> Option<String> {
    (!id.trim().is_empty() && id.len() <= MAX_ID && !id.chars().any(char::is_control)).then(|| id.to_owned())
}

fn item(o: &Map<String, Value>, parent: Option<&str>, actions: &[&str], skipped: &mut usize) -> Option<Item> {
    let color = color(o, "color").unwrap_or_else(|| parent.unwrap_or(COLOR).to_owned());
    let target = || o.get("target").and_then(Value::as_str);
    let kind = match o.get("type")?.as_str()? {
        "app" if o.contains_key("id") => Kind::Installed(app_id(o.get("id")?.as_str()?)?),
        "app" => Kind::App(Place::parse(target()?).filter(|p| matches!(p.extension().as_str(), "exe" | "lnk"))?),
        "file" => Kind::File(Place::parse(target()?).filter(|p| !RUNS.contains(&p.extension().as_str()))?),
        "web" => Kind::Web(web(target()?)?),
        "action" => Kind::Action(word(o, "target").filter(|w| actions.contains(&w.as_str()))?),
        "group" if parent.is_none() => {
            let mut inside = 0;
            let items = take(o.get("items")?.as_array()?, MAX_SUB, Some(&color), actions, &mut inside);
            if items.is_empty() {
                return None;
            }
            *skipped += inside;
            Kind::Group(items)
        }
        _ => return None,
    };
    dress(o, color, kind)
}

/// Türü belli öğenin adı ve görünüşü; adı yoksa öğe de yok.
fn dress(o: &Map<String, Value>, color: String, kind: Kind) -> Option<Item> {
    Some(Item {
        name: text(o, "name", MAX_NAME)?,
        note: text(o, "note", MAX_NOTE).unwrap_or_default(),
        icon: word(o, "icon").unwrap_or_else(|| "file".into()),
        color,
        tile: self::color(o, "tile"),
        status: match o.get("status").and_then(Value::as_str) {
            Some("wait") => Some(Status::Wait),
            Some("work") => Some(Status::Work),
            Some("done") => Some(Status::Done),
            _ => None,
        },
        badge: o.get("badge").and_then(Value::as_u64).filter(|n| *n > 0).map(|n| n.min(99) as u8),
        drawn: o.get("drawn").and_then(Value::as_bool).unwrap_or(false),
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../ornek.json");
    const ACTIONS: [&str; 5] = ["ask", "session", "project", "prompt", "x"];

    fn parse(text: &str, generation: u32) -> Result<List, Error> {
        List::parse(text, generation, &ACTIONS)
    }

    fn one(json: &str) -> Option<Item> {
        item(serde_json::from_str::<Value>(json).unwrap().as_object().unwrap(), None, &ACTIONS, &mut 0)
    }

    fn target(kind: &str, target: &str) -> Option<Kind> {
        let row = serde_json::json!({ "type": kind, "name": "x", "target": target });
        item(row.as_object().unwrap(), None, &ACTIONS, &mut 0).map(|i| i.kind)
    }

    #[test]
    fn sample_is_fully_valid() {
        let list = parse(SAMPLE, 1).unwrap();
        assert_eq!((list.items.len(), list.skipped), (8, 0));
        assert!(parse(&format!("\u{feff}{SAMPLE}"), 1).is_ok());
    }

    #[test]
    fn view_has_no_targets() {
        let list = parse(SAMPLE, 1).unwrap();
        let json = serde_json::to_string(&list.view()).unwrap();
        for secret in ["target", "notepad", "https:", "{downloads}"] {
            assert!(!json.contains(secret), "{secret}");
        }
        // Alt öğe rengini kategoriden alır.
        assert_eq!(list.view()[1].items.as_ref().unwrap()[0].color, "#a99bff");
    }

    #[test]
    fn ids_open_only_their_own_list() {
        let list = parse(SAMPLE, 3).unwrap();
        assert_eq!(list.view()[7].items.as_ref().unwrap()[2].id, "3-7-2");
        assert_eq!(list.find("3-7-2").unwrap().name, "Resimler");
        assert_eq!(list.find("3-4").unwrap().name, "Not Defteri");
        for id in ["", "3", "2-4", "3-8", "3-4-0", "3-7-9", "3-7-2-1", "3--1", "C:\\Windows\\notepad.exe"] {
            assert!(list.find(id).is_none(), "{id}");
        }
    }

    #[test]
    fn unknown_and_broken_rows_are_skipped() {
        let row = r#"{"type":"action","name":"a","target":"x"}"#;
        let json = format!(r#"{{"version":1,"items":[{row},{{"type":"hologram","name":"b"}},7,{row},{{"type":"app","name":"c"}},{row},{row}]}}"#);
        let list = parse(&json, 1).unwrap();
        assert_eq!((list.items.len(), list.skipped), (4, 3));
        let many = format!(r#"{{"version":1,"items":[{}]}}"#, [row; 12].join(","));
        let list = parse(&many, 1).unwrap();
        assert_eq!((list.items.len(), list.skipped), (10, 2));
    }

    #[test]
    fn whole_file_errors() {
        assert_eq!(parse("{", 1).unwrap_err(), Error::Unreadable);
        assert_eq!(parse(r#"{"items":[]}"#, 1).unwrap_err(), Error::Unreadable);
        assert_eq!(parse(r#"{"version":2,"items":[]}"#, 1).unwrap_err(), Error::Newer(2));
        assert_eq!(parse(r#"{"version":1,"items":[]}"#, 1).unwrap_err(), Error::TooFew(0));
    }

    #[test]
    fn app_takes_a_plain_program_path_only() {
        assert_eq!(target("app", r"C:\Araçlar\Kod.EXE"), Some(Kind::App(Place { base: None, rest: r"C:\Araçlar\Kod.EXE".into() })));
        assert_eq!(target("app", r"{windows}\notepad.exe"), Some(Kind::App(Place { base: Some(Known::Windows), rest: "notepad.exe".into() })));
        for bad in [
            "notepad.exe", r"\\sunucu\a.exe", r"\\?\C:\a.exe", r"C:\a\..\b.exe", r"C:a.exe", r"C:\a.bat", r"C:\a.txt", r#"C:\a.exe" /c x"#,
            r"C:\a.exe /c calc", r"C:\a.txt:b.exe", r"{yok}\a.exe", r"{windows}a.exe", r"{windows}\C:\a.exe", r"{windows}\\a.exe", "C:\\a\n.exe",
        ] {
            assert_eq!(target("app", bad), None, "{bad}");
        }
    }

    #[test]
    fn installed_app_is_named_by_its_id() {
        let it = one(r#"{"type":"app","name":"Kod","id":"Microsoft.VisualStudioCode","target":"C:\\\\a.exe"}"#).unwrap();
        assert_eq!(it.kind, Kind::Installed("Microsoft.VisualStudioCode".into()));
        for bad in [r#""""#, r#"" ""#, r#""a\nb""#, "7", "null"] {
            assert!(one(&format!(r#"{{"type":"app","name":"a","id":{bad}}}"#)).is_none(), "{bad}");
        }
        assert!(one(&format!(r#"{{"type":"app","name":"a","id":"{}"}}"#, "a".repeat(MAX_ID + 1))).is_none());
    }

    #[test]
    fn only_apps_ask_for_their_icon_and_ids_stay_here() {
        let row = r#"{"type":"app","name":"a","id":"Gizli!App"}"#;
        let json = format!(r#"{{"version":1,"items":[{row},{row},{row},{{"type":"web","name":"w","target":"https://a.b"}}]}}"#);
        let list = parse(&json, 1).unwrap();
        let view = serde_json::to_value(list.view()).unwrap();
        assert_eq!((view[0]["app"].as_bool(), view[3].get("app")), (Some(true), None));
        assert!(!view.to_string().contains("Gizli"));
    }

    #[test]
    fn actions_the_host_does_not_offer_are_skipped() {
        let list = List::parse(SAMPLE, 1, &["ask"]).unwrap();
        // Üç hazır kategori örnek işlevlerden ibaret: içleri boş kalınca onlar da düşer.
        assert_eq!((list.items.len(), list.skipped), (5, 3));
        assert_eq!(List::parse(SAMPLE, 1, &[]).unwrap().items.len(), 4);
    }

    #[test]
    fn hidden_actions_leave_the_view_and_ids_follow() {
        let mut list = parse(SAMPLE, 2).unwrap();
        list.retain(|it, _| !matches!(&it.kind, Kind::Action(a) if a == "session" || a == "ask"));
        // "Zody'ye sor" ve içi boşalan Oturumlar kalkar.
        assert_eq!(list.items.len(), 6);
        assert_eq!(list.find("2-0").unwrap().name, "Projeler");
        assert!(list.actions().is_empty());
        let list = parse(SAMPLE, 2).unwrap();
        assert_eq!(list.actions(), [("2-0".to_owned(), "ask".to_owned())]);
        assert_eq!(serde_json::to_value(list.view()).unwrap()[0]["action"], "ask");
    }

    #[test]
    fn drawn_app_does_not_ask_for_its_icon() {
        assert!(one(r#"{"type":"app","name":"a","id":"x"}"#).unwrap().own_icon());
        assert!(!one(r#"{"type":"app","name":"a","id":"x","drawn":true}"#).unwrap().own_icon());
        assert!(!one(r#"{"type":"action","name":"a","target":"x"}"#).unwrap().own_icon());
    }

    #[test]
    fn a_single_row_reads_like_the_list() {
        let read = |json: &str, parent| row(&serde_json::from_str(json).unwrap(), parent, &ACTIONS);
        // Yeni kategori daha boşken de okunur; kategorinin içinde kategori yok.
        let group = r##"{"type":"group","name":"g","color":"#112233","items":[]}"##;
        assert_eq!(read(group, None).unwrap().color, "#112233");
        assert!(read(group, Some("#112233")).is_none());
        let leaf = r#"{"type":"action","name":"a","target":"x"}"#;
        assert_eq!(read(leaf, Some("#112233")).unwrap().color, "#112233");
        assert!(read(r#"{"type":"file","name":"a","target":"C:\\a.bat"}"#, None).is_none());
        assert!(read("7", None).is_none());
    }

    #[test]
    fn file_never_runs_code() {
        assert!(target("file", r"C:\").is_some());
        assert!(target("file", "{downloads}").is_some());
        assert!(target("file", r"D:\notlar\yol-haritasi.md").is_some());
        for bad in [r"C:\a.exe", r"C:\a.PS1", r"C:\a.bat.", r"C:\a.cmd ", r"C:\a.lnk", r"\\sunucu\a.txt"] {
            assert_eq!(target("file", bad), None, "{bad}");
        }
    }

    #[test]
    fn web_is_http_only() {
        assert!(target("web", "https://github.com/a?b=c#d").is_some());
        for bad in ["file:///C:/a", "javascript:alert(1)", "https://", "https://banka.com@kotu.site/", "https://a b", "ms-settings:x"] {
            assert_eq!(target("web", bad), None, "{bad}");
        }
    }

    #[test]
    fn groups_do_not_nest_or_stay_empty() {
        assert!(one(r#"{"type":"group","name":"g","items":[]}"#).is_none());
        let leaf = r#"{"type":"action","name":"a","target":"x"}"#;
        let got = one(&format!(r#"{{"type":"group","name":"g","items":[{leaf},{{"type":"group","name":"h","items":[{leaf}]}}]}}"#)).unwrap();
        assert!(matches!(got.kind, Kind::Group(items) if items.len() == 1));
    }

    #[test]
    fn looks_are_safe_for_css() {
        let it = one(r##"{"type":"action","name":" a\u0007b ","target":"x","color":"red;}","tile":"#GGGGGG","icon":"../x","badge":500}"##).unwrap();
        assert_eq!((it.name.as_str(), it.color.as_str(), it.tile, it.icon.as_str(), it.badge), ("ab", COLOR, None, "file", Some(99)));
        assert_eq!(one(r##"{"type":"action","name":"a","target":"x","color":"#é1234"}"##).unwrap().color, COLOR);
    }
}
