<div align="center">

<img src="docs/screenshots/icon.png" width="96" alt="Study Hub icon">

# Study Hub

**One calm place for your PDFs, lecture videos and notes. Local, private, free.**

[**⬇ Download for Windows or Mac**](../../releases/latest) &nbsp;·&nbsp; [Setup](#setup-in-two-minutes) &nbsp;·&nbsp; [Backups](docs/BACKUP.md) &nbsp;·&nbsp; [Build it yourself](#build-from-source)

<img src="docs/screenshots/library.png" width="860" alt="Study Hub library">

</div>

Study Hub is a desktop app for keeping your study material together. Drop in PDFs and documents, import YouTube playlists, write notes, and find anything with one search. Everything lives in a single folder on your computer: no account, no cloud, no subscription.

## What you get

- **Library**: folders for PDFs, images, documents and any other file. Open, highlight, annotate and tag.
- **Notes**: Markdown pages with a `/` menu for headings, tables, checklists, code, formulas and diagrams. Export to PDF, Markdown or HTML.
- **Videos**: import a YouTube playlist, watch inside the app, take notes pinned to a moment, and track what you have finished.
- **Search**: one box (`Ctrl K`) across file text, notes and titles.
- **Themes**: sepia, light, dark and midnight, or match your computer.
- **Backup**: one zip holds everything. Download it in Settings and restore it on a new computer.
- **Ask (optional)**: if you add an API key, you can ask questions and get answers drawn from your own files. It is off until you set it up, and everything else works without it.

<table>
<tr>
<td><img src="docs/screenshots/playlist.png" alt="A YouTube playlist with progress"></td>
<td><img src="docs/screenshots/notes.png" alt="Notes"></td>
</tr>
<tr>
<td align="center">A playlist with its lectures, progress and notes</td>
<td align="center">Notes with checklists, formulas and tables</td>
</tr>
<tr>
<td><img src="docs/screenshots/midnight.png" alt="Midnight theme"></td>
<td><img src="docs/screenshots/setup.png" alt="First-run setup"></td>
</tr>
<tr>
<td align="center">Midnight theme (there are four)</td>
<td align="center">First-run setup</td>
</tr>
</table>

<sub>Screenshots use sample content.</sub>

## Setup in two minutes

1. **Download** from the [latest release](../../releases/latest): `Study Hub_x.y.z_x64-setup.exe` for Windows, or `Study Hub_x.y.z_universal.dmg` for Mac (Apple Silicon and Intel).
2. **Install it.**
   - **Windows:** run the installer. It installs for your user only, so it needs no admin rights. Windows may show a blue "Windows protected your PC" box because the app is not code-signed yet. Click **More info → Run anyway**.
   - **Mac:** open the `.dmg` and drag Study Hub to Applications. The app is not notarized yet, so the first time, right-click it and choose **Open**, then **Open** again. If macOS still refuses, run `xattr -dr com.apple.quarantine "/Applications/Study Hub.app"` in Terminal.
3. **First launch:** pick where your data should live (the default is fine), then optionally paste your keys. You can skip every key and add them later in Settings.
4. **Add something**: drop a PDF into the Library, or import a playlist.

### Optional keys

Both are optional. You can skip them and add them later in Settings.

| For | Where | Notes |
| --- | --- | --- |
| Ask feature | [NVIDIA NIM](https://build.nvidia.com/settings/api-keys) | Free developer tier. The default provider. |
| Ask feature (alternative) | [OpenRouter](https://openrouter.ai/keys) | Many models, some free. |
| YouTube playlists | [Google Cloud Console](https://console.cloud.google.com/apis/library/youtube.googleapis.com) | Enable "YouTube Data API v3" and create an API key. |

Keys are stored in your system's credential store (Windows Credential Manager or macOS Keychain). They are never written to your data folder, never included in backups, and never sent anywhere except to the provider you chose.

## Your data

Everything is in one plain folder: a small `library.db` and a `files/` folder. Copy it to move computers, or use **Settings → Your data → Download a backup** for a single zip. See [docs/BACKUP.md](docs/BACKUP.md). Do not put the folder inside OneDrive or Dropbox while the app is open.

## Privacy

- No account, no telemetry, no cloud sync.
- Your files never leave your computer. The only exception is the optional Ask feature: when you press Ask, the few passages needed for that question go to the provider whose key you added, and nowhere else.
- Web lookups happen only inside Ask, and only when your files do not cover the question.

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
- `src-tauri` – thin Tauri shell exposing the core, plus the optional Ask agent in `src/llm`.
- `src` – React UI, one folder per feature under `src/features`.
- `docs/` – [architecture](docs/ARCHITECTURE.md), [Ask agent notes](docs/AI.md), [backup format](docs/BACKUP.md), [releasing](docs/RELEASE.md).

## Platforms

Windows 10/11 (64-bit) and macOS 10.13 or newer (Apple Silicon and Intel). The Windows build is the most tested; the Mac build is produced by CI, so please [open an issue](../../issues) if something looks off.

## License

[MIT](LICENSE)
