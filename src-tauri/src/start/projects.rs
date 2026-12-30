//! Başlat menüsünün Projeler sekmesi: projeyle birlikte açılacak uygulamalar. Oturumların durumu arayüze widget'ların
//! yolundan gelir (`widgets_agents`, `sees_agents`).
//!
//! - Seçim ayarlarda, yalnız bu bilgisayarda durur: proje adı ve uygulama kimlikleri. Projenin klasörü yazılmaz.
//! - Yazan tek komut `start_project_set`; dizinde olmayan uygulama kaydedilmez.
//! - AI ya da oturum modülü kapalıysa komutlar reddeder.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::apps::{self, FOLDER, MAX_NAME, Pin, blocking, clean_pins};
use super::{Msg, send};
use crate::lang::{tr, trf};
use crate::agents::AgentHub;
use crate::{settings, win};

/// Projeyle birlikte açılan en çok uygulama (arayüzde PROJECT_APPS).
pub const MAX_PROJECT_APPS: usize = 5;
/// Seçimi saklanan en çok proje; doluysa en eskisi düşer.
const MAX_PROJECTS: usize = 40;

/// Bir projenin uygulamaları.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectApps {
    pub project: String,
    pub apps: Vec<Pin>,
}

/// Bozuk, boş ve yinelenen kayıtlar atılır, sınırlar uygulanır.
pub fn clean_projects(list: Vec<ProjectApps>) -> Vec<ProjectApps> {
    let mut seen = HashSet::new();
    let mut out: Vec<ProjectApps> = list
        .into_iter()
        .filter(|p| apps::valid(&p.project, MAX_NAME) && seen.insert(p.project.clone()))
        .map(|p| ProjectApps { project: p.project, apps: clean_pins(p.apps).into_iter().take(MAX_PROJECT_APPS).collect() })
        .filter(|p| !p.apps.is_empty())
        .collect();
    out.drain(..out.len().saturating_sub(MAX_PROJECTS));
    out
}

/// Projenin seçimini değiştirir; yerinde kalır, yeniyse sona eklenir. Boş seçim kaydı kaldırır.
fn put(list: &[ProjectApps], project: &str, apps: Vec<Pin>) -> Vec<ProjectApps> {
    let mut out = list.to_vec();
    match out.iter_mut().find(|p| p.project == project) {
        Some(p) => p.apps = apps,
        None => out.push(ProjectApps { project: project.to_owned(), apps }),
    }
    clean_projects(out)
}

fn enabled(app: &AppHandle) -> Result<settings::Settings, String> {
    let current = apps::enabled(app)?;
    if current.modules.agents && !current.modules.no_ai { Ok(current) } else { Err(tr("AI oturumları kapalı (Ayarlar › Modüller).").into()) }
}

fn chosen(list: &[ProjectApps], project: &str) -> Vec<Pin> {
    list.iter().find(|p| p.project == project).map(|p| p.apps.clone()).unwrap_or_default()
}

/// Projeyle birlikte açılacak uygulamaları kaydeder.
#[tauri::command]
pub async fn start_project_set(app: AppHandle, project: String, ids: Vec<String>) -> Result<(), String> {
    enabled(&app)?;
    if !apps::valid(&project, MAX_NAME) {
        return Err(tr("Geçersiz proje.").into());
    }
    if ids.len() > MAX_PROJECT_APPS {
        return Err(trf!("Bir projeyle en çok {0} uygulama açılabilir.", MAX_PROJECT_APPS));
    }
    blocking(move || {
        let index = apps::index();
        settings::modify(&app, |s| {
            let picked = apps::arrange(&ids, &index, &chosen(&s.start.projects, &project));
            s.start.projects = put(&s.start.projects, &project, picked);
        })
        .map(|_| ())
    })
    .await?
}

/// "Hepsini aç": projenin seçili uygulamalarını sırayla açar. İlki açılınca menü kapanır.
#[tauri::command]
pub async fn start_project_open(app: AppHandle, project: String) -> Result<(), String> {
    let list = chosen(&enabled(&app)?.start.projects, &project);
    if list.is_empty() {
        return Err(tr("Bu proje için uygulama seçilmemiş.").into());
    }
    let opened = blocking(move || {
        let mut opened = 0;
        for pin in list {
            if win::shell_open(&format!("{FOLDER}{}", pin.id)) {
                opened += 1;
                if opened == 1 {
                    send(Msg::Close { restore: false });
                }
            }
        }
        opened
    })
    .await?;
    if opened == 0 { Err(tr("Uygulamalar açılamadı.").into()) } else { Ok(()) }
}

/// Projenin klasörünü Gezgin'de açar. Klasör açık oturumdan okunur; arayüze gitmez, saklanmaz.
#[tauri::command]
pub async fn start_project_folder(app: AppHandle, hub: State<'_, Arc<AgentHub>>, project: String) -> Result<(), String> {
    enabled(&app)?;
    let folder = hub.folder_where(|category, title| project_of(category, title) == project).ok_or(tr("Projenin klasörü bilinmiyor."))?;
    // Klasör değilse açılmaz: oturumun bildirdiği yol bir programı çalıştırmasın.
    if !blocking(move || Path::new(&folder).is_absolute() && Path::new(&folder).is_dir() && win::shell_open(&folder)).await? {
        return Err(tr("Klasör açılamadı.").into());
    }
    send(Msg::Close { restore: false });
    Ok(())
}

/// Oturumun projesi: klasör ya da proje adı, yoksa sohbetin adı (arayüzde model.ts `projectOf`).
pub(crate) fn project_of<'a>(category: &'a str, title: &'a str) -> &'a str {
    if category.is_empty() { title } else { category }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins(ids: &[&str]) -> Vec<Pin> {
        ids.iter().map(|id| Pin { id: (*id).into(), name: id.to_uppercase() }).collect()
    }

    fn project(name: &str, ids: &[&str]) -> ProjectApps {
        ProjectApps { project: name.into(), apps: pins(ids) }
    }

    #[test]
    fn selection_is_kept_per_project() {
        let list = put(&[], "zodyvel", pins(&["kod", "terminal"]));
        let list = put(&list, "blog", pins(&["not"]));
        let list = put(&list, "zodyvel", pins(&["kod"]));
        assert_eq!(list, [project("zodyvel", &["kod"]), project("blog", &["not"])]);
        assert_eq!(chosen(&list, "blog"), pins(&["not"]));
        assert!(chosen(&list, "yok").is_empty());
        assert_eq!(put(&list, "zodyvel", vec![]), [project("blog", &["not"])]);
    }

    #[test]
    fn broken_and_extra_records_are_dropped() {
        let many: Vec<String> = (0..9).map(|i| format!("a{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let list = clean_projects(vec![project("a", &many), project("a", &["x"]), project(" ", &["x"]), project("b\n", &["x"]), project("c", &[])]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].apps.len(), MAX_PROJECT_APPS);
        let full = clean_projects((0..MAX_PROJECTS + 3).map(|i| project(&format!("p{i}"), &["x"])).collect());
        assert_eq!((full.len(), full[0].project.as_str()), (MAX_PROJECTS, "p3"));
    }

    #[test]
    fn project_is_the_folder_name_when_known() {
        assert_eq!((project_of("zodyvel", "Naber"), project_of("", "Naber")), ("zodyvel", "Naber"));
    }
}
