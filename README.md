<div align="center">

# Study Hub

**Your files, YouTube playlists and notes in one local library, with an AI that answers from your own material.**

[**⬇ Download (Windows and Mac)**](../../releases/latest) · [Setup guide](#setup-in-two-minutes) · [Backups](docs/BACKUP.md) · [Build from source](docs/RELEASE.md)

</div>

Study Hub is a desktop app for people who study from a pile of PDFs, lecture videos and their own notes. Everything lives in one folder on your computer. There is no account, no cloud and no subscription. You bring your own API keys, and the AI only runs when you press Ask.

## What it does

- **Library** – folders for PDFs, images, documents and any other file. Open, annotate and search them.
- **Pages** – Markdown notes with a `/` menu for headings, tables, tasks, code and drawings. Export to PDF, Markdown or HTML.
- **YouTube** – import a playlist, watch inside the app, track what you have finished.
- **Ask** – ask a question and the AI searches your library, reads the right pages (including scanned pages and slides), and answers from your own material. It can also look things up on the web when your files do not cover it, and it tells you which part came from where.
- **Backup** – one zip holds everything. Download it in Settings, restore it on a new computer.

## Setup in two minutes

1. **Download** from the [latest release](../../releases/latest): `Study Hub_x.y.z_x64-setup.exe` for Windows, or `Study Hub_x.y.z_universal.dmg` for Mac (Apple Silicon and Intel).
2. **Install it.**
   - **Windows:** run the installer. It installs for your user only, so it needs no admin rights. Windows may show a blue "Windows protected your PC" box because the app is not code-signed yet. Click **More info → Run anyway**.
   - **Mac:** open the `.dmg` and drag Study Hub to Applications. The app is not notarized yet, so the first time, right-click it and choose **Open**, then **Open** again. If macOS still refuses, run `xattr -dr com.apple.quarantine "/Applications/Study Hub.app"` in Terminal.
3. **First launch:** pick where your data should live (the default is fine), then optionally paste your keys. You can skip every key and add them later in Settings.
4. **Add something** (drop a PDF into the Library) and try **Ask**.

### Getting keys (all optional, all free tiers)

| For | Where | Notes |
| --- | --- | --- |
| AI answers (recommended) | [NVIDIA NIM](https://build.nvidia.com/settings/api-keys) | Free developer tier. The default provider. |
| AI answers (alternative) | [OpenRouter](https://openrouter.ai/keys) | Many models, some free. |
| YouTube playlists | [Google Cloud Console](https://console.cloud.google.com/apis/library/youtube.googleapis.com) | Enable "YouTube Data API v3" and create an API key. |

Keys are stored in your system's credential store (Windows Credential Manager or macOS Keychain). They are never written to your data folder, never included in backups, and never sent anywhere except to the provider you chose.

## Your data

Everything is in one plain folder: a small `library.db` and a `files/` folder. Copy it to move computers, or use **Settings → Your data → Download a backup** for a single zip. See [docs/BACKUP.md](docs/BACKUP.md). Do not put the folder inside OneDrive or Dropbox while the app is open.

## Privacy

- No account, no telemetry, no cloud sync.
- When you press Ask, only the few passages needed for that question are sent to the AI provider you selected. If that provider's model is busy, another model from the **same provider** is tried. Your data never goes to a provider you did not choose.
- Web lookups happen only when the agent decides your files do not cover a question.

## Build from source

Requirements: Node 22, Rust (stable), and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system (Windows: WebView2 and the Microsoft C++ Build Tools; Mac: Xcode command line tools).

```powershell
git clone https://github.com/DamnKuldeep/study-hub.git
cd study-hub
npm ci
npm run tauri dev                      # run in development
npm run tauri build                    # produce the installer for your system
```

The installer appears in `target/release/bundle/` (`nsis` on Windows, `dmg` on Mac). Tests: `cargo test --workspace` and `npx tsc -b`.

## Project layout

- `crates/core` – pure Rust library (SQLite, file vault, backup). No UI, fully tested.
- `src-tauri` – thin Tauri shell exposing the core, plus the AI agent in `src/llm`.
- `src` – React UI, one folder per feature under `src/features`.
- `docs/` – [architecture](docs/ARCHITECTURE.md), [AI agent notes](docs/AI.md), [backup format](docs/BACKUP.md), [releasing](docs/RELEASE.md).

## Platforms

Windows 10/11 (64-bit) and macOS 10.13 or newer (Apple Silicon and Intel). The Windows build is the most tested; the Mac build is produced by CI, so please [open an issue](../../issues) if something looks off.

## License

[MIT](LICENSE)
