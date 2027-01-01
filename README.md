<p align="center">
  <img src="docs/img/hero.svg" alt="Zodyvel and its mascot Zody" width="820">
</p>

<h1 align="center">Zodyvel</h1>
<p align="center"><b>A tiny island on top of your screen: AI agents, music, to-dos and system load, all in one glance, with Zody as your friendly assistant.</b></p>

<p align="center">
  <a href="https://github.com/shadow-lo/zodyvel/releases/latest"><img alt="Download" src="https://img.shields.io/badge/download-latest%20release-8B7CFF?style=for-the-badge"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-6FE3CF?style=for-the-badge"></a>
</p>
<p align="center">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white">
  <img alt="Svelte" src="https://img.shields.io/badge/Svelte-FF3E00?logo=svelte&logoColor=white">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white">
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white">
</p>

<p align="center">
  <img src="docs/img/island.svg" alt="The Zodyvel island" width="720">
</p>

A lightweight "island" that lives at the top center of your Windows screen: status and approvals for your AI coding tools, the music that is playing, your to-dos and system load. Its mascot and assistant is **Zody**. An Android companion app is in the source tree; the phone connection is turned off in current releases.

> The interface is available in 12 languages: English, Turkish, German, French, Spanish, Portuguese, Italian, Polish, Russian, Japanese, Korean and Chinese.

## 💜 Meet Zody

<img src="docs/img/zody-blink.svg" alt="Zody blinking" width="96" align="left">

Zody is the little screen-faced mascot with glowing eyes who lives on the island. It looks around while agents work, blinks when you hover, lights up its eyes in the color of the current state and perks up when an approval is waiting. Zody is the default theme, with a warm voice: friendly notices and gentle nudges instead of cold alerts.

<br clear="left">

### Zody Dots

<p align="center">
  <img src="docs/img/dots.svg" alt="Zody Dots" width="560">
</p>

A row of small dots that shows what is going on at a glance: sleeping, waiting, thinking, working, approval needed, done (a little smile), error, limit. Pure CSS transforms, no animation while idle, so it stays light on CPU.

## ⬇️ Install

Download the installer from the [latest release](https://github.com/shadow-lo/zodyvel/releases/latest), run it, then move your mouse to the top center of the screen.

> Source code and installers now live together in this repository. The app updates itself from here.

## ✨ Features

- 🤖 **AI agents:** live status of your AI coding sessions, approve or deny tool requests from the island. Nothing is ever approved automatically; after 90 s the request falls back to the tool's own prompt.
- 🛑 **Risk warnings:** bulk deletes, writes outside the project and force pushes get a red strip on the approval card, and the shortcut cannot approve them. It does not catch every danger, so read the command.
- ☕ **Keep awake:** Windows does not go to sleep while an AI task is running. On battery this is off by default.
- 🟣 **Zody theme and Dots:** a hover area with the next to-do, your agenda, one row per running session and quick links; top bar tabs cycle with the mouse wheel, Ctrl+Tab or arrow keys.
- 🛠️ **Zody's jobs:** describe a task in plain words and Zody turns it into a job on the AI model you pick. Nothing starts until you press OK, and irreversible steps ask again. Job notes are stored encrypted.
- 🐙 **GitHub, read-only:** summaries of issues and pull requests, plus fork review: a rule-based security pre-filter and per-fork AI notes. Diffs are read as text, forks are never cloned or built. It is a helper, not an antivirus.
- ⏱️ **Scheduled jobs with a limit guard:** recurring jobs that pause before your 5-hour or weekly AI limit and can pick the less busy account.
- 📈 **Two-account limit cards:** separate 5-hour and weekly usage for two different accounts, and an option to continue when the limit resets.
- 🧩 **Desktop widgets (off by default):** clock, to-dos, music, timer, notes, system, weather and more, pinned to the desktop or in a drawer at the screen edge. A widget keeps working when you turn its island tab off.
- 🎯 **Edge notch:** a small notch at the screen edge opens your widgets, your AI tools (who is working, who is waiting, how much limit is left) or your computer's load and temperatures.
- 🧸 **Cute Zodys (off by default):** eight characters for your AI tools, GitHub, Mail, Music and Calendar.
- 🚢 **Dock (experimental, off by default):** a Zodyvel bar in place of the Windows taskbar, with window previews, calendar, sound and power panels. Turn it off and the Windows taskbar comes back.
- 🪟 **Start menu (experimental, off by default):** opens with the Windows key: pinned apps, search, files, projects, power buttons and a widget area you arrange yourself. Turn it off and the Windows menu comes back.
- 🕹️ **Pixel theme:** the island, Dock and Start menu drawn in pixels, in Silver, Candy or Winter. Winter brings snow and a hat for Zody.
- ✅ **To-dos:** one list with #project tags and filters, add them by telling Zody; stored encrypted with Windows DPAPI.
- 🎵 **Music:** anything that supports Windows media controls (Spotify, YouTube in a browser, Media Player…).
- 📊 **System load:** the same CPU/RAM/GPU counters as Task Manager, plus temperatures where Windows can read them.
- ⚙️ **Settings by place:** they open with a picture of your screen; click the part you want to change.
- 🎮 Hides itself during full-screen games, videos and presentations.

Optional features are off by default, and a disabled module does not run or hold memory.

## 🧱 Tech stack

Tauri 2 with a Rust core, a Svelte + TypeScript UI, Windows media and WebView2 APIs, and an optional Android companion (Tauri mobile).

## 🛠️ Build from source

Requirements: Node 24 LTS, pnpm, Rust (stable, MSVC), Visual Studio C++ build tools and the Windows 11 SDK. WebView2 ships with Windows 11.

```powershell
pnpm install
pnpm app          # dev: island + live reload
pnpm dev          # UI only, browser preview with sample data (no Tauri)
pnpm test         # UI tests (vitest)
pnpm check        # Svelte/TypeScript check
cd src-tauri; cargo test; cargo clippy -- -D warnings
pnpm tauri build --no-bundle   # optimized exe
pnpm package      # installer (NSIS)
```

If the project lives in a synced folder (OneDrive, Dropbox…), point the Rust build directory somewhere unsynced: copy `.cargo/config.example.toml` to `.cargo/config.toml` and edit the path.

Release signing keys are never part of the repo. `scripts/updater-key.mjs` creates an updater key in your user profile. If you fork the project, generate your own keys and change the updater `pubkey` and `endpoints` in `src-tauri/tauri.conf.json`.

## 🎮 Usage

Move the mouse to the top center of the screen and the island opens. Click for the overview, click again for the full panel. Esc or clicking outside collapses it. **Ctrl+Alt+Z** toggles the island; while an approval card is showing, **Ctrl+Alt+Enter** approves and **Ctrl+Alt+Backspace** denies.

To connect your AI coding tools: tray icon → **Settings** → **AI** → **Connect**, review the changes, then **Apply**. The existing file is backed up and only Zodyvel entries are added. For troubleshooting, start with `ZODYVEL_DEBUG=1`; event names are written to `%LOCALAPPDATA%\Zodyvel\debug.log`.

## 🗂️ Layout

```text
src/island/             the island: shell, levels (views/), parts
src/settings/           settings window (loaded only when opened)
src/mascot/             Zody, the mascot drawn in code
src/lib/                state machine, store, IPC, sample data
src-tauri/src/          Rust core (agents, island window, pointer tracking, shortcuts, tray, sources…)
src-tauri/hook/         zodyvel-hook.exe and the shared protocol
src-tauri/phone-proto/  desktop ⇄ phone pairing and protocol
phone-app/              Android companion app (Tauri mobile)
tests/                  vitest tests
```

## 📄 License

[MIT](LICENSE)
