//! Başlat menüsündeki kartların dar komutları (widget'ların 2. parçası). Kalan hak `plan_accounts`, Bilgisayar
//! `widgets_system` ile beslenir; adanın ve Ayarlar'ın geniş komutları bu pencereye açılmaz.
//!
//! - Bugünkü iş ve Değişiklikler menü açıkken bir kez okunur; menü kapanınca okuma yarıda kalır (`is_open`).
//! - Yapılacaklar kartı yalnız işaretler, Sayaç yalnız başlatır ve duraklatır.
//! - Not metni, dosya ve depo adları günlüğe yazılmaz.

use std::sync::Arc;

use tauri::{AppHandle, State};

use super::apps::{blocking, enabled};
use super::is_open;
use crate::today::{Op, TodayHub, today_apply};
use crate::usage::core::Span;
use crate::usage::{self, Work};
use crate::{localgit, settings};

/// Yapılacaklar kartında bir işi işaretler ya da işaretini kaldırır.
#[tauri::command]
pub fn start_todo(app: AppHandle, hub: State<'_, Arc<TodayHub>>, id: u64) -> Result<(), String> {
    enabled(&app)?;
    today_apply(hub, Op::ToggleTodo { id }).map(|_| ())
}

fn timer_op(id: Option<u64>, run: bool) -> Op {
    if run { Op::TimerStart { id } } else { Op::TimerPause { id } }
}

/// Sayaç kartı: başlatır ya da duraklatır. Hiç sayaç yoksa (`id` boş) 25 dakikalık bir tane kurulur.
#[tauri::command]
pub fn start_timer(app: AppHandle, hub: State<'_, Arc<TodayHub>>, id: Option<u64>, run: bool) -> Result<(), String> {
    enabled(&app)?;
    today_apply(hub, timer_op(id, run)).map(|_| ())
}

/// Not kartı: Ayarlar'daki ve masaüstündeki notla aynı metin (sınır `settings::MAX_NOTE`).
#[tauri::command]
pub async fn start_note(app: AppHandle, text: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || settings::modify(&app, |s| s.clock.note = text).map(|_| ())).await?
}

/// Bugünkü iş kartının sayıları. Özellik kapalıysa ya da menü bu arada kapandıysa boş.
#[tauri::command]
pub async fn start_usage(app: AppHandle, today: Span, days: Vec<Span>) -> Result<Option<Work>, String> {
    enabled(&app)?;
    usage::work_today(&app, today, days, is_open).await
}

/// Değişiklikler kartının sayıları. Yerel Git kapalıysa ya da menü bu arada kapandıysa boş.
#[tauri::command]
pub async fn start_changes(app: AppHandle) -> Result<Option<localgit::Counts>, String> {
    enabled(&app)?;
    localgit::change_counts(app, is_open).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_card_only_starts_and_pauses() {
        assert!(matches!(timer_op(Some(4), true), Op::TimerStart { id: Some(4) }));
        assert!(matches!(timer_op(None, true), Op::TimerStart { id: None }));
        assert!(matches!(timer_op(Some(4), false), Op::TimerPause { id: Some(4) }));
    }

    /// Menü kapalıyken okuma daha başlamadan bırakılır.
    #[test]
    fn closed_menu_stops_the_reading() {
        assert!(!is_open());
        assert_eq!(usage::core::Ledger::default().refresh_while(&std::env::temp_dir().join("zodyvel-yok"), 0, &is_open), None);
    }
}
