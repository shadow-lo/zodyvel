//! "Dünden kalan" (Kokpit, md/karsilama-liste-devir.md §3): biten ya da hataya düşen son turların küçük,
//! kalıcı kaydı. Zodyvel kapanınca Gelenler düşer; boş Kokpit ertesi gün en son işi buradan gösterir.
//!
//! Diske yalnız şunlar yazılır: oturumun adı ve klasörü, ajanın son sözünün ilk 160 karakteri, durum (bitti ya
//! da hata) ve zaman. Komut, fark, dosya içeriği hiçbir zaman yazılmaz; log'a da düşmez. Oturum başına tek
//! kayıt (en sonuncusu), 7 günden eskiler okunurken atılır, toplamda en çok 20 kayıt.
//! Dosya: `%LOCALAPPDATA%\Zodyvel\recall.dat`, DPAPI ile şifreli (W6a, `crate::store`; eski `recall.json` bir kez
//! taşınıp silinir). AI modülü ya da "Dünden kalanı hatırla" kapalıyken ne yazılır
//! ne okunur; anahtar kapanınca dosya silinir (settings.rs apply).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use crate::lang::trf;

/// Son sözden en çok bu kadar karakter.
pub const MAX_TEXT: usize = 160;
/// Ad ve klasör için üst sınır (karakter).
const MAX_FIELD: usize = 260;
/// Toplamda en çok bu kadar kayıt.
pub const MAX_ENTRIES: usize = 20;
/// Bundan eski kayıtlar atılır.
pub const MAX_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recall {
    /// Oturum kimliği ("ai:…"); oturum başına tek kayıt bunun üzerinden tutulur.
    pub session: String,
    /// Görünen ad ("zodyvels · AI aracı").
    pub name: String,
    /// Oturumun klasörü; bilinmiyorsa boş.
    #[serde(default)]
    pub folder: String,
    /// Son sözün ilk 160 karakteri (tek satır).
    pub text: String,
    /// "done" ya da "error".
    pub status: String,
    /// Unix ms.
    pub at: u64,
}

const KIND: crate::store::Kind = crate::store::Kind { magic: b"ZVR1", entropy: b"Zodyvel.recall.v1" };

fn path() -> PathBuf {
    crate::debuglog::dir().join("recall.dat")
}

fn legacy_path() -> PathBuf {
    crate::debuglog::dir().join("recall.json")
}

/// Denetim karakterlerini atar, boşlukları teke indirir, `max` karakterde keser.
fn one_line(text: &str, max: usize) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let words = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(max).collect::<String>().trim_end().to_string()
}

/// Gelen kaydı temizler; durum bilinmiyorsa, kimlik ya da ad boşsa, zaman gelecekteyse kayıt yok.
pub fn clean(entry: Recall, now: u64) -> Option<Recall> {
    if !matches!(entry.status.as_str(), "done" | "error") || entry.at == 0 || entry.at > now + 60_000 {
        return None;
    }
    let session = one_line(&entry.session, 120);
    let name = one_line(&entry.name, MAX_FIELD);
    if session.is_empty() || name.is_empty() {
        return None;
    }
    Some(Recall {
        session,
        name,
        folder: one_line(&entry.folder, MAX_FIELD),
        // W3 (DERIN 3.6): ajanın son cevabı jeton/parola içerebilir; diske maskelenmiş yazılır. Klasör maskelenmez
        // (oturuma dönüş onu kullanır).
        text: one_line(&crate::redact::redact_snippet(&entry.text), MAX_TEXT),
        status: entry.status,
        at: entry.at,
    })
}

/// 7 günden eskileri atar, oturum başına en yeniyi bırakır, en yeniden eskiye sıralar, en çok 20.
pub fn prune(mut list: Vec<Recall>, now: u64) -> Vec<Recall> {
    list.retain(|r| r.at <= now + 60_000 && now.saturating_sub(r.at) <= MAX_AGE_MS);
    list.sort_by_key(|a| std::cmp::Reverse(a.at));
    let mut seen = std::collections::HashSet::new();
    list.retain(|r| seen.insert(r.session.clone()));
    list.truncate(MAX_ENTRIES);
    list
}

/// Yeni kaydı ekler (aynı oturumun eskisinin yerine geçer).
pub fn merge(list: Vec<Recall>, entry: Recall, now: u64) -> Vec<Recall> {
    let mut next: Vec<Recall> = list.into_iter().filter(|r| r.session != entry.session).collect();
    next.push(entry);
    prune(next, now)
}

/// Kayıtlar; açılamayan dosya boş liste sayılır (bir sonraki yazım üstüne yazar: içerik zaten 7 günlük kısa özet).
fn read() -> Vec<Recall> {
    if let Some(list) = crate::store::migrate_plain::<Vec<Recall>>(KIND, &path(), &legacy_path()) {
        return list;
    }
    match crate::store::read(KIND, &path()) {
        crate::store::Read::Ok(list) => list,
        _ => Vec::new(),
    }
}

fn write(list: &[Recall]) -> Result<(), String> {
    crate::store::write(KIND, &path(), list)
}

/// Dosyayı siler (anahtar kapandı). Yoksa bir şey yapmaz.
pub fn forget() {
    let _ = fs::remove_file(path());
    let _ = fs::remove_file(legacy_path());
}

fn allowed(app: &AppHandle) -> bool {
    let s = crate::settings::current(app);
    s.modules.agents && s.features.recall
}

/// Kayıtlar, en yeniden eskiye (eskiler ayıklanmış). İzin yoksa boş; dosyaya dokunulmaz.
#[tauri::command]
pub fn recall_list(app: AppHandle) -> Vec<Recall> {
    if !allowed(&app) {
        return Vec::new();
    }
    let now = super::now_ms();
    let all = read();
    let kept = prune(all.clone(), now);
    if kept != all {
        let _ = write(&kept);
    }
    kept
}

/// Biten ya da hataya düşen turu kaydeder (TS: cockpit.svelte.ts trackDone). İzin yoksa yazılmaz.
#[tauri::command]
pub fn recall_put(app: AppHandle, entry: Recall) -> Result<(), String> {
    if !allowed(&app) {
        return Ok(());
    }
    let now = super::now_ms();
    let Some(entry) = clean(entry, now) else { return Ok(()) };
    write(&merge(read(), entry, now)).map_err(|e| trf!("Kayıt yazılamadı: {0}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 60 * 60 * 1000;
    const NOW: u64 = 100 * DAY;

    fn rec(session: &str, at: u64) -> Recall {
        Recall { session: session.into(), name: format!("{session} · Claude"), folder: "C:\\work".into(), text: "Bitti.".into(), status: "done".into(), at }
    }

    #[test]
    fn clean_cuts_text_and_flattens_lines() {
        let long = format!("{}\nikinci satır\t{}", "a".repeat(150), "b".repeat(40));
        let r = clean(Recall { text: long, ..rec("claude:1", NOW) }, NOW).unwrap();
        assert_eq!(r.text.chars().count(), MAX_TEXT);
        assert!(!r.text.contains('\n') && !r.text.contains('\t'));
        assert!(r.text.starts_with(&"a".repeat(150)));
    }

    #[test]
    fn clean_masks_secrets_in_text() {
        let r = clean(Recall { text: "Token: ghp_a1B2c3D4e5F6g7H8i9J0k1L2m3 hazır".into(), ..rec("claude:1", NOW) }, NOW).unwrap();
        assert!(!r.text.contains("ghp_") && r.text.contains("hazır"), "{}", r.text);
    }

    #[test]
    fn clean_rejects_unknown_status_empty_name_and_future() {
        assert!(clean(Recall { status: "running".into(), ..rec("claude:1", NOW) }, NOW).is_none());
        assert!(clean(Recall { name: "  ".into(), ..rec("claude:1", NOW) }, NOW).is_none());
        assert!(clean(Recall { session: String::new(), ..rec("claude:1", NOW) }, NOW).is_none());
        assert!(clean(rec("claude:1", NOW + DAY), NOW).is_none());
        assert!(clean(rec("claude:1", 0), NOW).is_none());
        assert!(clean(Recall { status: "error".into(), ..rec("claude:1", NOW) }, NOW).is_some());
    }

    #[test]
    fn one_entry_per_session_newest_wins() {
        let list = merge(vec![rec("claude:1", NOW - 1000), rec("claude:2", NOW - 500)], rec("claude:1", NOW), NOW);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].session, "claude:1");
        assert_eq!(list[0].at, NOW);
    }

    #[test]
    fn drops_older_than_seven_days() {
        let list = prune(vec![rec("claude:1", NOW - 8 * DAY), rec("claude:2", NOW - 6 * DAY)], NOW);
        assert_eq!(list.iter().map(|r| r.session.as_str()).collect::<Vec<_>>(), ["claude:2"]);
    }

    #[test]
    fn keeps_at_most_twenty_newest_first() {
        let list: Vec<Recall> = (0..30).map(|i| rec(&format!("claude:{i}"), NOW - i * 1000)).collect();
        let kept = prune(list, NOW);
        assert_eq!(kept.len(), MAX_ENTRIES);
        assert_eq!(kept[0].session, "claude:0");
        assert!(kept.windows(2).all(|w| w[0].at >= w[1].at));
    }

    #[test]
    fn stored_json_holds_only_the_allowed_fields() {
        let json = serde_json::to_value(rec("claude:1", NOW)).unwrap();
        let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["at", "folder", "name", "session", "status", "text"]);
    }
}
