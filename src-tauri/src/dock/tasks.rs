//! Dock düğmeleri: sabitler + açık uygulamalar. Saf mantık (Win32 yok, testli): hangi pencere dock'ta görünür
//! (Alt+Tab kuralları), aynı uygulamanın pencereleri nasıl gruplanır, sıra ne olur, tıklama ne yapar.
//!
//! Sıra: önce sabitler (ayardaki sırayla), sonra sabitlenmemiş açık uygulamalar ilk görüldükleri sırayla.
//! Grup anahtarı: pencerenin AppUserModelID'si (Mağaza uygulamaları, kendi kimliğini veren masaüstü uygulamaları),
//! yoksa exe yolu; ikisi de küçük harfle.

use serde::Serialize;

use super::relaunch::exe_key;

/// Bir üst düzey pencere (winwatch.rs doldurur).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WinInfo {
    pub hwnd: u64,
    pub title: String,
    /// Sürecin exe yolu (okunamazsa boş).
    pub exe: String,
    pub aumid: Option<String>,
    /// Uygulamanın kendi bildirdiği, argümansız açılış exe'si (Steam: pencere `steamwebhelper.exe`'nin, bu `steam.exe`).
    pub relaunch: Option<String>,
    pub visible: bool,
    /// Başka sanal masaüstünde ya da askıdaki Mağaza penceresi (`DWMWA_CLOAKED`).
    pub cloaked: bool,
    pub tool_window: bool,
    pub app_window: bool,
    pub owned: bool,
    /// Kendi yardımcı pencerelerimiz (ada, dock, widget) listelenmez; Ayarlar ve Güncelleme listelenir.
    pub own: bool,
}

/// Alt+Tab'ın gösterdiği pencereler: görünür, gizlenmemiş, başlıklı; `WS_EX_APPWINDOW` ya da sahipsiz ve araç
/// penceresi olmayan.
pub fn eligible(w: &WinInfo) -> bool {
    w.visible && !w.cloaked && !w.own && !w.title.trim().is_empty() && (w.app_window || (!w.owned && !w.tool_window))
}

pub fn group_key(w: &WinInfo) -> String {
    match &w.aumid {
        Some(id) if !id.trim().is_empty() => format!("app:{}", id.trim().to_lowercase()),
        _ => format!("exe:{}", w.exe.to_lowercase()),
    }
}

/// Sabitin eşleşme anahtarı: Mağaza hedefi → `app:<aumid>`, .exe → `exe:<yol>`, .lnk → kısayolun hedef exe'si
/// (çözülemezse `None`; o sabit açıkken nokta göstermez ama yine açılır). Adres kısayolu hiçbir pencereyle eşleşmez.
pub fn pin_key(target: &str, lnk_target: Option<&str>) -> Option<String> {
    if let Some(aumid) = crate::apps::store_aumid(target) {
        return Some(format!("app:{}", aumid.to_lowercase()));
    }
    let lower = target.to_lowercase();
    if lower.ends_with(".exe") {
        return Some(exe_key(target));
    }
    lnk_target.filter(|t| t.to_lowercase().ends_with(".exe")).map(exe_key)
}

/// Pencereye uyan sabit: önce kimliği, sonra bildirdiği açılış exe'si, sonra sürecinin exe'si.
fn pin_of(pins: &[Pin], w: &WinInfo, group: &str) -> Option<usize> {
    let exe = (!w.exe.is_empty()).then(|| exe_key(&w.exe));
    [Some(group.to_owned()), w.relaunch.as_deref().map(exe_key), exe]
        .into_iter()
        .flatten()
        .find_map(|key| pins.iter().position(|p| p.key.as_deref() == Some(key.as_str())))
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Düğmenin kimliği: sabitse `pin:<id>`, değilse grup anahtarı.
    pub key: String,
    pub pin_id: Option<String>,
    pub name: String,
    /// Açık pencereleri (ilk görülme sırasıyla).
    pub windows: Vec<u64>,
    /// Pencerelerinden biri önde.
    pub active: bool,
    /// Dikkat istiyor (yanıp sönüyor).
    pub flashing: bool,
}

pub struct Pin<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub key: Option<String>,
}

/// Dock düğmelerini kurar. `windows` ilk görülme sırasında, yalnız `eligible` olanlar.
pub fn build(pins: &[Pin], windows: &[WinInfo], active: Option<u64>, flashing: &[u64]) -> Vec<Item> {
    let mut items: Vec<Item> = pins
        .iter()
        .map(|p| Item {
            key: format!("pin:{}", p.id),
            pin_id: Some(p.id.to_owned()),
            name: p.name.to_owned(),
            windows: Vec::new(),
            active: false,
            flashing: false,
        })
        .collect();
    let mut loose_keys: Vec<String> = Vec::new();
    for w in windows {
        let key = group_key(w);
        // Sabit hem grup anahtarıyla hem exe yoluyla eşleşir: exe'den sabitlenen ama kendi AUMID'sini veren
        // masaüstü uygulaması ikinci bir düğme açmaz.
        let slot = match pin_of(pins, w, &key) {
            Some(i) => i,
            None => match loose_keys.iter().position(|k| *k == key) {
                Some(j) => pins.len() + j,
                None => {
                    loose_keys.push(key.clone());
                    items.push(Item {
                        key,
                        pin_id: None,
                        name: display_name(w),
                        windows: Vec::new(),
                        active: false,
                        flashing: false,
                    });
                    items.len() - 1
                }
            },
        };
        let item = &mut items[slot];
        item.windows.push(w.hwnd);
        item.active |= active == Some(w.hwnd);
        item.flashing |= flashing.contains(&w.hwnd);
    }
    items
}

/// Sabitlenmemiş uygulamanın adı: exe adı (uzantısız), yoksa pencere başlığı.
fn display_name(w: &WinInfo) -> String {
    let file = w.exe.rsplit(['\\', '/']).next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    if stem.is_empty() || stem.eq_ignore_ascii_case("ApplicationFrameHost") { w.title.chars().take(40).collect() } else { stem.to_owned() }
}

/// Düğmeye tıklanınca ne olur.
#[derive(Debug, PartialEq, Eq)]
pub enum Click {
    /// Penceresi yok: sabit açılır.
    Launch,
    /// Bu pencere öne getirilir.
    Focus(u64),
    /// Tek penceresi önde: küçültülür.
    Minimize(u64),
}

/// Tek pencere: önde değilse öne, öndeyse küçült. Birden çok pencere: biri öndeyse sonrakine geç (döner), hiçbiri
/// önde değilse en son kullanılanı (`recent`, en yeni başta) öne getir.
pub fn click(windows: &[u64], foreground: Option<u64>, recent: &[u64]) -> Click {
    match windows {
        [] => Click::Launch,
        [only] if foreground == Some(*only) => Click::Minimize(*only),
        [only] => Click::Focus(*only),
        many => match foreground.and_then(|f| many.iter().position(|w| *w == f)) {
            Some(i) => Click::Focus(many[(i + 1) % many.len()]),
            None => Click::Focus(recent.iter().copied().find(|r| many.contains(r)).unwrap_or(many[0])),
        },
    }
}

/// Pencere öne geldi: kullanım sırasının başına geçer (en yeni başta).
pub fn touch(recent: &mut Vec<u64>, hwnd: u64) {
    if recent.first() != Some(&hwnd) {
        recent.retain(|h| *h != hwnd);
        recent.insert(0, hwnd);
    }
}

/// İlk görülme sırasını korur: bilinenler yerinde kalır, kapananlar düşer, yeniler sona eklenir.
pub fn keep_order<T: PartialEq + Clone>(order: &mut Vec<T>, alive: &[T]) {
    order.retain(|h| alive.contains(h));
    for h in alive {
        if !order.contains(h) {
            order.push(h.clone());
        }
    }
}

/// Sabitlenmemiş düğmeleri kullanıcının sürükleyerek verdiği sıraya dizer (sabitler başta, yerinde kalır).
/// `order` sabitlenmemiş anahtarların sırası; içinde olmayan sona, gelişteki sırasıyla.
pub fn sort_loose(items: Vec<Item>, order: &[String]) -> Vec<Item> {
    let (pins, mut loose): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| i.pin_id.is_some());
    // Kararlı sıralama: listede olmayanlar kendi aralarındaki sırayı korur.
    loose.sort_by_key(|i| order.iter().position(|k| *k == i.key).unwrap_or(usize::MAX));
    pins.into_iter().chain(loose).collect()
}

/// Bir dock'ta görünen alt kümenin yeni sırasını bütün sıraya işler: alt kümenin öğelerinin bütün listede tuttuğu
/// yerler, yeni sırayla doldurulur; diğerleri yerinde kalır (ekrana göre süzülmüş dock'ta sürükle-bırak).
pub fn reorder_subset(all: &[String], subset: &[String]) -> Vec<String> {
    let mut next = subset.iter().filter(|k| all.contains(k));
    let mut out: Vec<String> = all.iter().map(|k| if subset.contains(k) { next.next().unwrap_or(k).clone() } else { k.clone() }).collect();
    // Bütün listede olmayanlar (olmamalı) sona.
    out.extend(subset.iter().filter(|k| !all.contains(k)).cloned());
    out
}

/// Sabitin yeni yeri (sürükle-bırak): `id` listeden çıkarılıp `to` sırasına konur (sınır içinde).
pub fn move_to<T: Clone>(list: &[T], from: usize, to: usize) -> Vec<T> {
    let mut out = list.to_vec();
    if from >= out.len() {
        return out;
    }
    let item = out.remove(from);
    out.insert(to.min(out.len()), item);
    out
}

/// Kapanması beklenen pencerelere kaç ms arayla yeniden bakılır. Sonunda da listedeyse pencere gerçekten açıktır
/// ("Kaydedilsin mi?" sorusu, kapatmayı yok sayan uygulama) ve karesi doğru olarak kalır.
pub const LEAVE_STEPS: [u32; 4] = [300, 900, 2500, 6000];

/// Kapanması beklenen pencereler (saf, testli): (pencere, kaçıncı bakış).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Leaving(Vec<(u64, usize)>);

impl Leaving {
    pub const fn new() -> Leaving {
        Leaving(Vec::new())
    }

    pub fn add(&mut self, hwnd: u64) {
        self.0.retain(|(h, _)| *h != hwnd);
        self.0.push((hwnd, 0));
    }

    /// Listeden düşenleri ve bakışı bitenleri atar; kalan varsa sıradaki bakışa kadar beklenecek süre.
    pub fn next(&mut self, listed: &[u64]) -> Option<u32> {
        self.0.retain(|(h, step)| listed.contains(h) && *step < LEAVE_STEPS.len());
        let wait = self.0.iter().map(|(_, step)| LEAVE_STEPS[*step]).min();
        self.0.iter_mut().for_each(|(_, step)| *step += 1);
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: u64, exe: &str) -> WinInfo {
        WinInfo { hwnd, title: format!("Pencere {hwnd}"), exe: exe.into(), visible: true, ..Default::default() }
    }

    #[test]
    fn alt_tab_rules() {
        let w = win(1, r"C:\a.exe");
        assert!(eligible(&w));
        assert!(!eligible(&WinInfo { visible: false, ..w.clone() }));
        assert!(!eligible(&WinInfo { cloaked: true, ..w.clone() }));
        assert!(!eligible(&WinInfo { own: true, ..w.clone() }));
        assert!(!eligible(&WinInfo { title: "  ".into(), ..w.clone() }));
        assert!(!eligible(&WinInfo { tool_window: true, ..w.clone() }));
        assert!(!eligible(&WinInfo { owned: true, ..w.clone() }), "sahipli iletişim kutusu");
        assert!(eligible(&WinInfo { owned: true, app_window: true, ..w.clone() }), "APPWINDOW her zaman");
        assert!(eligible(&WinInfo { tool_window: true, app_window: true, ..w }));
    }

    #[test]
    fn grouping_prefers_aumid() {
        let a = WinInfo { aumid: Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into()), ..win(1, r"C:\Windows\ApplicationFrameHost.exe") };
        assert_eq!(group_key(&a), "app:microsoft.windowscalculator_8wekyb3d8bbwe!app");
        assert_eq!(group_key(&win(2, r"C:\Apps\Code.EXE")), r"exe:c:\apps\code.exe");
        assert_eq!(group_key(&WinInfo { aumid: Some(" ".into()), ..win(3, r"C:\x.exe") }), r"exe:c:\x.exe");
    }

    #[test]
    fn pin_keys() {
        assert_eq!(pin_key(r"C:\Apps\Code.exe", None).as_deref(), Some(r"exe:c:\apps\code.exe"));
        assert_eq!(pin_key(r"C:\L\Code.lnk", Some(r"C:\Apps\Code.exe")).as_deref(), Some(r"exe:c:\apps\code.exe"));
        assert_eq!(pin_key(r"C:\L\Site.lnk", Some("https://x")), None);
        assert_eq!(pin_key(r"C:\L\Code.lnk", None), None);
        assert_eq!(pin_key("https://github.com", None), None);
        assert_eq!(pin_key(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", None).as_deref(), Some("app:microsoft.windowscalculator_8wekyb3d8bbwe!app"));
    }

    #[test]
    fn pins_first_then_running() {
        let pins = [
            Pin { id: "app-1", name: "Kod", key: Some(r"exe:c:\apps\code.exe".into()) },
            Pin { id: "app-2", name: "Not", key: None },
        ];
        let windows = [win(10, r"C:\Apps\Chrome.exe"), win(11, r"C:\Apps\Code.exe"), win(12, r"C:\Apps\chrome.exe"), win(13, r"C:\Apps\code.exe")];
        let items = build(&pins, &windows, Some(12), &[13]);
        let keys: Vec<_> = items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["pin:app-1", "pin:app-2", r"exe:c:\apps\chrome.exe"]);
        assert_eq!(items[0].windows, [11, 13]);
        assert!(items[0].flashing && !items[0].active);
        assert!(items[1].windows.is_empty());
        assert_eq!(items[2].windows, [10, 12]);
        assert!(items[2].active);
        assert_eq!(items[2].name, "Chrome");
        assert_eq!(items[2].pin_id, None);
    }

    #[test]
    fn pin_by_exe_matches_app_with_aumid() {
        let pins = [Pin { id: "app-1", name: "Tarayıcı", key: Some(r"exe:c:\apps\browser.exe".into()) }];
        let w = WinInfo { aumid: Some("Browser.Profile1".into()), ..win(20, r"C:\Apps\browser.exe") };
        let items = build(&pins, &[w], None, &[]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].windows, [20]);
    }

    #[test]
    fn pin_matches_app_whose_window_belongs_to_a_helper() {
        let steam = WinInfo {
            aumid: Some("Valve.Steam.Client".into()),
            relaunch: Some(r"C:\Steam\steam.exe".into()),
            ..win(30, r"C:\Steam\bin\steamwebhelper.exe")
        };
        let pin = |target: &str, lnk| [Pin { id: "app-1", name: "Steam", key: pin_key(target, lnk) }];
        for pins in [pin(r"C:\Steam\Steam.exe", None), pin(r"C:\L\Steam.lnk", Some(r"C:\Steam\steam.exe")), pin(&steam.exe, None)] {
            let items = build(&pins, std::slice::from_ref(&steam), None, &[]);
            assert_eq!(items.len(), 1, "ikinci düğme açılmaz");
            assert_eq!(items[0].windows, [30]);
        }
    }

    #[test]
    fn pin_survives_version_folder() {
        for target in [r"C:\D\Discord.exe", r"C:\D\app-1.0.1\Discord.exe"] {
            let pins = [Pin { id: "app-1", name: "Discord", key: pin_key(target, None) }];
            let items = build(&pins, &[win(31, r"C:\D\app-1.0.2\Discord.exe")], None, &[]);
            assert_eq!(items.len(), 1, "{target}");
        }
    }

    #[test]
    fn web_app_pin_beats_its_browser() {
        let pins = [
            Pin { id: "app-1", name: "Tarayıcı", key: Some(r"exe:c:\g\chrome.exe".into()) },
            Pin { id: "app-2", name: "Web", key: Some("app:chrome._crx_abc".into()) },
        ];
        let w = WinInfo { aumid: Some("Chrome._crx_abc".into()), ..win(32, r"C:\G\chrome.exe") };
        let items = build(&pins, &[w], None, &[]);
        assert_eq!(items[1].windows, [32]);
        assert!(items[0].windows.is_empty());
    }

    #[test]
    fn click_behaviour() {
        assert_eq!(click(&[], None, &[]), Click::Launch);
        assert_eq!(click(&[5], None, &[]), Click::Focus(5));
        assert_eq!(click(&[5], Some(5), &[5]), Click::Minimize(5));
        assert_eq!(click(&[5, 6, 7], Some(9), &[]), Click::Focus(5));
        assert_eq!(click(&[5, 6, 7], Some(6), &[6, 5]), Click::Focus(7), "biri öndeyken sırayla gezer");
        assert_eq!(click(&[5, 6, 7], Some(7), &[7, 6]), Click::Focus(5), "başa döner");
    }

    #[test]
    fn click_returns_to_last_used_window() {
        let mut recent = Vec::new();
        // İkinci pencere kullanıldı, sonra başka uygulamaya (9) geçildi.
        [5, 6, 9].into_iter().for_each(|h| touch(&mut recent, h));
        assert_eq!(recent, [9, 6, 5]);
        assert_eq!(click(&[5, 6], Some(9), &recent), Click::Focus(6));
        // Hepsi küçültüldü, önde pencere yok.
        assert_eq!(click(&[5, 6], None, &recent), Click::Focus(6));
        // Birinci yeniden kullanılınca o gelir; aynı pencere iki kez yazılmaz.
        touch(&mut recent, 5);
        touch(&mut recent, 5);
        assert_eq!(recent, [5, 9, 6]);
        assert_eq!(click(&[5, 6], None, &recent), Click::Focus(5));
    }

    #[test]
    fn order_is_stable() {
        let mut order = vec![3, 1, 2];
        keep_order(&mut order, &[2, 4, 3]);
        assert_eq!(order, [3, 2, 4]);
    }

    fn loose(key: &str) -> Item {
        Item { key: key.into(), pin_id: None, name: key.into(), windows: vec![1], active: false, flashing: false }
    }

    #[test]
    fn loose_follow_user_order() {
        let pin = Item { pin_id: Some("p".into()), ..loose("pin:p") };
        let items = vec![pin.clone(), loose("a"), loose("b"), loose("c")];
        let order: Vec<String> = ["c".into(), "a".into()].into();
        let keys: Vec<String> = sort_loose(items, &order).into_iter().map(|i| i.key).collect();
        assert_eq!(keys, ["pin:p", "c", "a", "b"]);
        let mut order: Vec<String> = vec!["x".into(), "c".into()];
        keep_order(&mut order, &["a".to_owned(), "c".to_owned()]);
        assert_eq!(order, ["c", "a"]);
    }

    #[test]
    fn subset_reorder() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<String>>();
        // Bu ekranda yalnız a, c, e görünüyor; e başa sürüklendi.
        assert_eq!(reorder_subset(&s(&["a", "b", "c", "d", "e"]), &s(&["e", "a", "c"])), s(&["e", "b", "a", "d", "c"]));
        // Süzme yokken alt küme bütün liste.
        assert_eq!(reorder_subset(&s(&["a", "b"]), &s(&["b", "a"])), s(&["b", "a"]));
        assert_eq!(reorder_subset(&s(&["a"]), &s(&["a", "z"])), s(&["a", "z"]));
    }

    #[test]
    fn leaving_windows_are_rechecked_until_gone() {
        let mut l = Leaving::new();
        assert_eq!(l.next(&[1, 2]), None, "beklenen yok: bakış yok");
        // Pencere ilk sayımda hâlâ görünür, sonra düşer.
        l.add(2);
        assert_eq!(l.next(&[1, 2]), Some(300));
        assert_eq!(l.next(&[1, 2]), Some(900));
        assert_eq!(l.next(&[1]), None);
        assert_eq!(l, Leaving::new());
        // Kapanmayan pencerede bakış sınırlı.
        l.add(1);
        let waits: Vec<_> = std::iter::from_fn(|| l.next(&[1])).collect();
        assert_eq!(waits, LEAVE_STEPS);
        assert_eq!(l, Leaving::new());
        // Listede hiç olmayan pencere (araç ipucu, iletişim kutusu) iş çıkarmaz.
        l.add(9);
        assert_eq!(l.next(&[1]), None);
    }

    #[test]
    fn drag_reorder() {
        let list = ["a", "b", "c", "d"];
        assert_eq!(move_to(&list, 0, 2), ["b", "c", "a", "d"]);
        assert_eq!(move_to(&list, 3, 0), ["d", "a", "b", "c"]);
        assert_eq!(move_to(&list, 1, 99), ["a", "c", "d", "b"]);
        assert_eq!(move_to(&list, 9, 0), list);
    }
}
