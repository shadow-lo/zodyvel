//! Dock'un kendi sağ tık menüsü: Windows'un yerel menüsü yerine dock'un panel penceresinde (`dock-flyout`) temayla
//! çizilir (`src/dock/flyout/Menu.svelte`). İçerik Windows'un atlama listesine yakın: açık pencereler, yeni pencere,
//! dock'a ekle/çıkar, yönetici olarak çalıştır, dosya konumu, uygulamanın kendi görevleri ve son dosyalar.
//!
//! Arayüze yalnız adlar ve satır kimlikleri gider; dosya yolları burada kalır (`DOCS`, `JUMPS`). Seçim, ancak son
//! gösterilen menüde bulunan bir kimlikse yapılır.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, WebviewWindow};

use super::{endtask, icons, jumplist, peek, tray, winwatch};
use crate::lang::{tr, trf};
use crate::win;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// `<iş>|<değer>`; seçilince aynen geri gelir.
    pub id: String,
    pub icon: String,
    pub label: String,
    pub danger: bool,
}

impl Row {
    pub fn new(action: &str, value: &str, icon: &str, label: &str) -> Self {
        Self { id: format!("{action}|{value}"), icon: icon.into(), label: label.chars().take(48).collect(), danger: false }
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub title: Option<String>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Win {
    pub hwnd: u64,
    pub title: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// Düğme anahtarı (arayüz simgeyi `dock_icon` ile ister) ya da `tray:<id>`.
    pub key: String,
    pub name: String,
    pub note: String,
    /// Yalnız tepsi simgesinde dolu.
    pub icon: Option<String>,
    pub windows: Vec<Win>,
    pub sections: Vec<Section>,
}

impl View {
    /// Seçilen kimlik bu menüde var mı (saf, testli).
    fn has(&self, id: &str) -> bool {
        self.sections.iter().flat_map(|s| &s.rows).any(|r| r.id == id)
            || id.strip_prefix("win|").and_then(|h| h.parse().ok()).is_some_and(|h: u64| self.has_window(h))
    }

    fn has_window(&self, hwnd: u64) -> bool {
        self.windows.iter().any(|w| w.hwnd == hwnd)
    }
}

/// Gösterilen menü ve satırların arkasındaki hedefler. Üçü birlikte değişir: sıra numarası hiçbir zaman başka bir
/// menünün dosyasını göstermez.
#[derive(Default)]
pub struct Menu {
    view: View,
    /// Son/sık dosyaların yolları (satır kimliğinde yalnız sıra numarası taşınır).
    docs: Vec<String>,
    /// Atlama listesi öğeleri (görevler, kategoriler, sabitlenenler).
    jumps: Vec<jumplist::Open>,
}

impl From<View> for Menu {
    fn from(view: View) -> Self {
        Self { view, ..Self::default() }
    }
}

/// Seçilen satırın hedefi: seçim anında alınır, menü kapanınca listelerden bağımsızdır.
enum Target {
    Doc(String),
    Jump(jumplist::Open),
}

impl Menu {
    fn target(&self, id: &str) -> Option<Target> {
        let (action, value) = id.split_once('|')?;
        let at = value.parse::<usize>().ok()?;
        match action {
            "doc" => self.docs.get(at).cloned().map(Target::Doc),
            "jump" => self.jumps.get(at).cloned().map(Target::Jump),
            _ => None,
        }
    }
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Panel kapanınca içerik (pencere başlıkları, dosya yolları) bellekte tutulmaz.
pub fn clear() {
    super::quit::forget();
    *locked(&MENU) = None;
}

/// Bu satır şu an gösterilen menüde mi.
pub fn shows(id: &str) -> bool {
    locked(&MENU).as_ref().is_some_and(|m| m.view.has(id))
}

/// Menüyü gösterir. `at`: tıklanan dock penceresi ve düğmenin yeri; None ise açık panelin yerinde.
pub fn open(app: &AppHandle, menu: impl Into<Menu>, at: Option<(WebviewWindow, f64, f64)>) -> Result<(), String> {
    let menu = menu.into();
    let id = format!("menu:{}", menu.view.key);
    // Aynı düğmeye ikinci sağ tık menüyü kapatır; içerik ancak menü gerçekten açılacaksa değişir.
    super::open_panel(app, "menu", &id, at, None, move || *locked(&MENU) = Some(menu))
}

/// Dock düğmesinin menüsü.
#[tauri::command]
pub async fn dock_menu(app: AppHandle, window: WebviewWindow, key: String, left: f64, width: f64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        peek::hide(&app);
        if super::toggled_off(&app, &format!("menu:{key}")) {
            return Ok(());
        }
        let menu = build(&app, window.label(), &key);
        open(&app, menu, Some((window, left, width)))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn build(app: &AppHandle, label: &str, key: &str) -> Menu {
    let _com = icons::com();
    let item = winwatch::item_at(label, key).or_else(|| winwatch::item(key));
    let name = item.as_ref().map(|i| i.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Uygulama").into());
    let windows: Vec<Win> = item
        .map(|i| i.windows)
        .unwrap_or_default()
        .into_iter()
        .map(|hwnd| {
            let title: String = winwatch::title_of(hwnd).chars().take(120).collect();
            Win { hwnd, title: if title.trim().is_empty() { name.clone() } else { title } }
        })
        .collect();
    let open = windows.len();

    let mut main = vec![if open > 0 { Row::new("new", key, "plus", tr("Yeni pencere")) } else { Row::new("new", key, "window", tr("Aç")) }];
    if super::pin_id(key).is_some() {
        main.push(Row::new("unpin", key, "unpin", tr("Dock'tan çıkar")));
    } else if super::loose_target(key).is_some() {
        main.push(Row::new("pin", key, "pin", tr("Dock'a ekle")));
    }
    if super::program_path(app, key).is_some() {
        main.push(Row::new("admin", key, "shield", tr("Yönetici olarak çalıştır")));
        main.push(Row::new("reveal", key, "folder", tr("Dosya konumunu aç")));
    }
    let mut sections = vec![Section { title: None, rows: main }];

    let aumid = super::aumid_of(app, key);
    let (pinned, custom) = aumid.as_deref().map(|id| (jumplist::pinned(id), jumplist::custom(id))).unwrap_or_default();
    let (recent, frequent) = aumid.as_deref().map(|id| icons::documents(id, 5)).unwrap_or_default();
    let mut jumps = Vec::new();
    let mut jump = |title: &str, items: Vec<jumplist::Entry>| {
        let rows: Vec<Row> = items
            .into_iter()
            .take(8)
            .map(|entry| {
                jumps.push(entry.open);
                Row::new("jump", &(jumps.len() - 1).to_string(), "open", &entry.name)
            })
            .collect();
        Section { title: Some(title.to_owned()), rows }
    };
    // Görevler en üstte (ör. "Yeni gizli pencere"), sonra sabitlenenler ve uygulamanın kendi bölümleri.
    let (tasks, categories): (Vec<_>, Vec<_>) = custom.into_iter().partition(|s| s.title == jumplist::TASKS);
    for section in tasks {
        sections.push(jump(tr(jumplist::TASKS), section.items.into_iter().flatten().collect()));
    }
    sections.push(jump(tr("Sabitlenmiş"), pinned));
    for section in categories {
        sections.push(jump(&section.title, section.items.into_iter().flatten().collect()));
    }
    let mut paths = Vec::new();
    for (title, list) in [(tr("Son kullanılanlar"), recent), (tr("Sık kullanılanlar"), frequent.into_iter().take(3).collect())] {
        let rows = list
            .into_iter()
            .map(|doc| {
                paths.push(doc.path);
                Row::new("doc", &(paths.len() - 1).to_string(), "file", &doc.name)
            })
            .collect();
        sections.push(Section { title: Some(title.into()), rows });
    }
    if open > 1 {
        sections.push(Section { title: None, rows: vec![Row::new("close", key, "close", tr("Bütün pencereleri kapat")).danger()] });
    }
    if let Some(end) = endtask::row(super::current_prefs(app).end_task && open > 0, key) {
        sections.push(Section { title: None, rows: vec![end] });
    }
    sections.retain(|s| !s.rows.is_empty());

    let note = match open {
        0 => tr("Kapalı").to_owned(),
        n => trf!("{0} pencere açık", n),
    };
    Menu { view: View { key: key.to_owned(), name, note, icon: None, windows, sections }, docs: paths, jumps }
}

#[tauri::command]
pub fn dock_menu_get() -> Option<View> {
    locked(&MENU).as_ref().map(|m| m.view.clone())
}

/// Menüden seçim: panel kapanır, iş arka planda yapılır (ayar yazımı ve kabuk işi arayüzü tutmasın).
#[tauri::command]
pub fn dock_menu_pick(app: AppHandle, id: String) -> Result<(), String> {
    let target = {
        let menu = locked(&MENU);
        let shown = menu.as_ref().filter(|m| m.view.has(&id)).ok_or(tr("Menü öğesi bulunamadı."))?;
        shown.target(&id)
    };
    let (action, value) = id.split_once('|').ok_or(tr("Menü öğesi bulunamadı."))?;
    // Tepsi simgesinde paneli `tray::menu_pick` kapatır: uygulama, Zodyvel hâlâ öndeyken öne getirilmeli.
    if !action.starts_with("tray-") {
        super::dock_flyout_hide(app.clone());
    }
    let (action, value) = (action.to_owned(), value.to_owned());
    std::thread::spawn(move || {
        let _ = act(app, &action, value, target);
    });
    Ok(())
}

fn act(app: AppHandle, action: &str, value: String, target: Option<Target>) -> Result<(), String> {
    match target {
        Some(Target::Doc(path)) => {
            win::shell_open(&path);
            return Ok(());
        }
        Some(Target::Jump(open)) => {
            let _com = icons::com();
            jumplist::open(&open);
            return Ok(());
        }
        None => {}
    }
    match action {
        "new" => return super::dock_new(app, value),
        "pin" => return super::dock_pin(app, value),
        "unpin" => return super::dock_unpin(app, value),
        "close" => super::dock_close(value),
        "win" => {
            if let Ok(hwnd) = value.parse() {
                win::bring_to_front_soon(hwnd);
            }
        }
        "admin" => {
            if let Some(file) = super::program_path(&app, &value) {
                icons::run_as_admin(&file);
            }
        }
        "reveal" => {
            if let Some(file) = super::program_path(&app, &value) {
                icons::reveal(&file);
            }
        }
        "tray-open" | "tray-reveal" | "tray-own" => return tray::menu_pick(&app, action, &value),
        _ => {}
    }
    Ok(())
}

/// Menüdeki pencere satırının X'i: normal kapatma isteği (zorla sonlandırma yok). Menü açık kalır.
#[tauri::command]
pub fn dock_menu_close(hwnd: u64) -> bool {
    if !locked(&MENU).as_ref().is_some_and(|m| m.view.has_window(hwnd)) {
        return false;
    }
    let asked = peek::request_close(hwnd);
    if asked {
        winwatch::expect_gone(&[hwnd]);
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_only_shown_rows() {
        let view = View {
            windows: vec![Win { hwnd: 42, title: "Belge".into() }],
            sections: vec![Section { title: None, rows: vec![Row::new("new", "pin:a", "plus", "Yeni pencere")] }],
            ..View::default()
        };
        assert!(view.has("new|pin:a"));
        assert!(!view.has("admin|pin:a"));
        assert!(!view.has("new|pin:b"));
        assert!(view.has("win|42"));
        assert!(!view.has("win|43") && !view.has("win|x") && !view.has(""));
        assert!(view.has_window(42) && !view.has_window(1));
    }

    #[test]
    fn targets_belong_to_the_shown_menu() {
        let menu = Menu { docs: vec!["C:\\a.txt".into()], jumps: vec![jumplist::Open::Path("C:\\b.txt".into())], ..Menu::default() };
        assert!(matches!(menu.target("doc|0"), Some(Target::Doc(p)) if p == "C:\\a.txt"));
        assert!(matches!(menu.target("jump|0"), Some(Target::Jump(jumplist::Open::Path(p))) if p == "C:\\b.txt"));
        assert!(menu.target("doc|1").is_none() && menu.target("doc|x").is_none() && menu.target("new|0").is_none());
    }

    #[test]
    fn rows_are_short() {
        let row = Row::new("doc", "3", "file", &"ş".repeat(90)).danger();
        assert_eq!((row.id.as_str(), row.label.chars().count(), row.danger), ("doc|3", 48, true));
    }
}
