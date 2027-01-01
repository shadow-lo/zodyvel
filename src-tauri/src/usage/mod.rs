//! AI aracı kullanım özeti komutu (Ayarlar → Özellikler → Kullanım ve maliyet özeti). Kayıtlar yalnız
//! arayüz isteyince (AI paneli açıkken) ve arka plandaki bir iş parçacığında okunur; özellik kapalıyken
//! hiçbir dosya açılmaz. Ayrıntı: `core.rs`.

pub mod core;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use crate::parts::Part;
use tauri::{AppHandle, Manager, State};

use self::core::{Ledger, Span, Summary};
use crate::lang::tr;

#[derive(Default)]
pub struct UsageHub {
    ledger: Arc<Mutex<Ledger>>,
}

/// AI aracının kayıt klasörü: `*_CONFIG_DIR` ya da `%USERPROFILE%\.<araç>`, altında `projects`.
fn projects_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join(".claude"))
        .join("projects")
}

/// Özellik kapalıysa `None` (hiçbir şey okunmaz). Aralıkları arayüz yerel takvime göre verir.
#[tauri::command]
pub async fn usage_summary(
    app: AppHandle,
    hub: State<'_, UsageHub>,
    today: Span,
    week: Span,
    last_week: Span,
    days: Vec<Span>,
) -> Result<Option<Summary>, String> {
    // Denetim D6: AI ajanları modülü kapalıyken AI aracı kayıtları da okunmaz.
    let settings = crate::settings::current(&app);
    if !settings.features.usage || !settings.modules.agents {
        return Ok(None);
    }
    let since = days.iter().chain([&today, &week, &last_week]).map(|s| s.from).min().unwrap_or(today.from);
    let ledger = hub.ledger.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut ledger = ledger.lock().map_err(|_| tr("Kullanım kayıtları okunamadı.").to_owned())?;
        ledger.refresh(&projects_dir(), since);
        Ok(Some(ledger.summary(today, week, last_week, &days)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Başlat menüsünün "Bugünkü iş" kartı: yalnız sayılar (proje, model, ücret ve metin yok).
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    pub active_ms: u64,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    /// Son yedi günün aktif süresi, eskiden bugüne.
    pub days: Vec<u64>,
}

fn work(ledger: &Ledger, today: Span, days: &[Span]) -> Work {
    let s = ledger.summary(today, today, today, &days[days.len().saturating_sub(7)..]);
    Work { active_ms: s.today.active_ms, files: s.today.files, added: s.today.added, removed: s.today.removed, days: s.days.iter().map(|d| d.active_ms).collect() }
}

/// Kartın özeti; özellik kapalıysa ya da `still` yanlış dönüp okuma yarıda kaldıysa `None`. `days` AI panelinin verdiği
/// aralıkların aynısı olmalı: daha kısa aralık, panelin okunmuş eski satırlarını attırırdı.
pub async fn work_today(app: &AppHandle, today: Span, days: Vec<Span>, still: fn() -> bool) -> Result<Option<Work>, String> {
    let settings = crate::settings::current(app);
    if !settings.widget_on(Part::Usage) || !settings.widget_on(Part::Agents) {
        return Ok(None);
    }
    let since = days.iter().chain([&today]).map(|s| s.from).min().unwrap_or(today.from);
    let ledger = app.state::<UsageHub>().ledger.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut ledger = ledger.lock().map_err(|_| tr("Kullanım kayıtları okunamadı.").to_owned())?;
        Ok(ledger.refresh_while(&projects_dir(), since, &still).map(|_| work(&ledger, today, &days)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Kaydın sonundan okunan en çok bayt: son yanıt neredeyse her zaman buradadır.
const TAIL: u64 = 512 * 1024;

/// AI ayrıntısı: bir AI aracı oturumunun modeli ve tahmini bağlam doluluğu. `session`: aracın oturum
/// kimliği (yalnız harf, rakam ve tire). Özellik kapalıysa ya da kayıt bulunamazsa `None`.
#[tauri::command]
pub async fn usage_session(app: AppHandle, session: String) -> Result<Option<self::core::SessionContext>, String> {
    let settings = crate::settings::current(&app);
    if !settings.features.agent_context || !settings.modules.agents {
        return Ok(None);
    }
    if session.is_empty() || session.len() > 64 || !session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::{Read, Seek, SeekFrom};
        let name = format!("{session}.jsonl");
        let file = std::fs::read_dir(projects_dir()).ok().into_iter().flatten().flatten().map(|d| d.path().join(&name)).find(|p| p.is_file());
        let Some(path) = file else { return Ok(None) };
        let mut handle = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let len = handle.metadata().map(|m| m.len()).unwrap_or(0);
        handle.seek(SeekFrom::Start(len.saturating_sub(TAIL))).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        handle.take(TAIL).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(self::core::session_context(&String::from_utf8_lossy(&bytes)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Özellik kapanınca okunmuş kayıtlar bellekten atılır (okuma sürüyorsa beklemeden geçer).
pub fn forget(app: &AppHandle) {
    if let Some(hub) = app.try_state::<UsageHub>()
        && let Ok(mut ledger) = hub.ledger.try_lock()
    {
        *ledger = Ledger::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_has_only_the_last_seven_days() {
        let day = |i: u64| Span { from: i * 86_400_000, to: (i + 1) * 86_400_000 };
        let days: Vec<Span> = (0..14).map(day).collect();
        let w = work(&Ledger::default(), day(13), &days);
        assert_eq!((w.active_ms, w.days.len()), (0, 7));
        assert_eq!(work(&Ledger::default(), day(1), &days[..2]).days.len(), 2);
        let json = serde_json::to_value(&w).unwrap();
        assert_eq!(json.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), ["activeMs", "files", "added", "removed", "days"]);
    }
}
