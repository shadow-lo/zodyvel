//! Tur biterken (`Stop`) arka planda süren işler. AI aracı bunları `background_tasks` alanında yollar (2.1.329 ile
//! gerçek olayda görüldü, `md/dogru-durum.md`). Köprü yalnız adada gösterilecek kısa özeti gönderir.
//!
//! "Bitti" yalnız kendiliğinden biteceği bilinen işler için bekletilir: bilinmeyen tür ve geliştirme sunucusu "açık"
//! sayılır. Yanlış tahminde ada en kötü bugünkü gibi erken "Bitti" der; hiç "Bitti" dememesinden iyidir.

use serde_json::{Value, json};

/// Gönderilen en çok iş ve ad uzunluğu (karakter).
const MAX_TASKS: usize = 16;
const MAX_NAME: usize = 80;
/// Bitince oturumu uyandıran türler.
const WAKING: &[&str] = &["shell", "subagent", "workflow"];
const ENDED: &[&str] = &["completed", "failed", "killed", "stopped", "cancelled"];

/// Süren işler: `[{id, kind, name, open}]`. `open`: bitmesi beklenmeyen iş. Alan hiç yoksa `None` (eski sürüm:
/// bilinmiyor), iş yoksa boş liste.
pub fn tasks(payload: &Value) -> Option<Vec<Value>> {
    let list = payload.get("background_tasks")?.as_array()?;
    let text = |t: &Value, k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").trim().to_owned();
    Some(
        list.iter()
            .filter(|t| !ENDED.contains(&text(t, "status").as_str()))
            .take(MAX_TASKS)
            .map(|t| {
                let (kind, command) = (text(t, "type"), text(t, "command"));
                let name = [text(t, "description"), text(t, "name"), command.clone()].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
                let name: String = name.lines().next().unwrap_or("").chars().take(MAX_NAME).collect();
                let open = !WAKING.contains(&kind.as_str()) || (kind == "shell" && endless(&command));
                json!({ "id": text(t, "id"), "kind": kind, "name": name, "open": open })
            })
            .collect(),
    )
}

/// Kendiliğinden bitmeyen komut mu (geliştirme sunucusu, izleme, canlı kayıt)?
pub fn endless(command: &str) -> bool {
    const ALWAYS: &[&str] = &["nodemon", "uvicorn", "gunicorn", "http-server", "live-server", "http.server", "ngrok", "logcat", "runserver", "--watch", "-wait"];
    const RUNNERS: &[&str] = &["npm", "pnpm", "yarn", "bun", "run", "next", "nuxt", "astro", "vite", "tauri", "ng", "wrangler", "cargo", "artisan", "npx"];
    const SCRIPTS: &[&str] = &["dev", "start", "serve", "watch", "preview", "storybook"];
    let lower = command.to_lowercase();
    lower.split([';', '&', '|', '\n', '(', ')']).any(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        let has = |w: &str| words.contains(&w);
        words.iter().any(|w| ALWAYS.contains(w))
            || words.windows(2).any(|w| RUNNERS.contains(&w[0]) && SCRIPTS.iter().any(|s| w[1] == *s || w[1].starts_with(&format!("{s}:"))))
            || (has("tail") && (has("-f") || has("--follow")))
            || (has("flask") && has("run"))
            || (has("compose") && has("up") && !has("-d"))
            || (has("sleep") && has("infinity"))
            // Yalın `vite` sunucudur; `vite build` biter.
            || (matches!(words.as_slice(), ["vite", rest @ ..] | ["npx" | "pnpm" | "bunx", "vite", rest @ ..] if rest.first().is_none_or(|r| r.starts_with('-'))))
    })
}

/// Oturumu uyandıran istek kullanıcıdan mı, biten arka plan işinden mi: ikincisi "Yeni istek" sayılmaz.
pub fn is_wake(prompt: &str) -> bool {
    prompt.trim_start().starts_with("<task-notification>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_shell_and_agent_tasks_hold_the_turn() {
        // AI aracı 2.1.329'un yolladığı biçim.
        let p = json!({ "background_tasks": [
            { "id": "bu0e67yfu", "type": "shell", "status": "running", "description": "Testleri çalıştır", "command": "sleep 8; echo hazir" },
            { "id": "ae1c01d8", "type": "subagent", "status": "running", "description": "Kodu tara", "agent_type": "general-purpose" }
        ]});
        let t = tasks(&p).unwrap();
        assert_eq!(t[0], json!({ "id": "bu0e67yfu", "kind": "shell", "name": "Testleri çalıştır", "open": false }));
        assert_eq!(t[1]["open"], false);
    }

    #[test]
    fn missing_field_is_unknown_and_empty_is_idle() {
        assert_eq!(tasks(&json!({})), None);
        assert_eq!(tasks(&json!({ "background_tasks": null })), None);
        assert_eq!(tasks(&json!({ "background_tasks": [] })), Some(vec![]));
    }

    #[test]
    fn ended_tasks_drop_and_unknown_kinds_stay_open() {
        let p = json!({ "background_tasks": [
            { "id": "a", "type": "shell", "status": "completed", "command": "ls" },
            { "id": "b", "type": "monitor", "status": "running", "command": "tail x" },
            { "id": "c", "type": "yeni tür", "status": "running" }
        ]});
        let t = tasks(&p).unwrap();
        assert_eq!(t.len(), 2);
        assert!(t.iter().all(|x| x["open"] == true));
    }

    #[test]
    fn name_is_one_short_line_and_list_is_capped() {
        let long = format!("{}\nikinci satır", "ş".repeat(200));
        let p = json!({ "background_tasks": vec![json!({ "id": "a", "type": "shell", "status": "running", "command": long }); 40] });
        let t = tasks(&p).unwrap();
        assert_eq!(t.len(), MAX_TASKS);
        assert_eq!(t[0]["name"].as_str().unwrap().chars().count(), MAX_NAME);
    }

    #[test]
    fn servers_and_watchers_never_end() {
        for c in [
            "npm run dev", "pnpm dev --port 3000", "cd app && yarn start", "bun run dev:web", "npx vite", "vite --host", "cargo tauri dev",
            "python -m http.server 8000", "tail -f log.txt", "vitest --watch", "cargo watch -x test", "docker compose up", "flask run", "Get-Content a.log -Wait",
        ] {
            assert!(endless(c), "{c}");
        }
    }

    #[test]
    fn builds_and_tests_end() {
        for c in [
            "npm run build", "npm test", "vite build", "npx vite build", "cargo test --workspace", "git checkout dev && cargo build", "docker compose up -d", "tail -n 20 log.txt",
            "sleep 30", "pnpm run test:dev", "",
        ] {
            assert!(!endless(c), "{c}");
        }
    }

    #[test]
    fn wake_prompt_is_not_the_user() {
        assert!(is_wake("<task-notification>\n<task-id>bu0e67yfu</task-id>"));
        assert!(!is_wake("şu <task-notification> ne demek?"));
    }
}
