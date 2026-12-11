# Architecture

## Principles
1. **Core is headless.** `crates/core` has no Tauri dependency. Everything is testable with `cargo test`.
2. **One data folder.** `library.db` (SQLite, WAL) plus `files/<aa>/<hash>.<ext>` (content-addressed vault). Copy the folder to move machines.
3. **Imports are copies.** Files are hashed and copied into the vault, so deleting the original never affects the app. Identical files are stored once.
4. **Deletes are soft.** Trash keeps folders and items for 30 days under a batch id, so a folder restores as a unit. Blobs are removed only when nothing references them.
5. **Secrets stay out of the data folder.** API keys live in the OS credential store (Windows Credential Manager, macOS Keychain). The UI can set, check and clear them but never read them back.
6. **Nothing personal in the installer.** First launch runs a wizard; paths and keys are per install.
7. **Small files.** About 200 lines per file, one concern each. The UI talks to Rust only through `src/core/ipc.ts`.
8. **Forward-only migrations** via `PRAGMA user_version`.

## Data model (phase 1)
settings, folders (nested, soft-deleted), blobs, items (kind, status, soft-deleted), notes, tags, item_tags.

## Roadmap
1. Library, wizard, trash (done)
2. Video and PDF viewers, notes, canvases (Excalidraw), search (FTS5), YouTube playlist import
3. Other file viewers, code workspace (editor, terminal, notebooks)
4. AI core: chunking, embeddings, hybrid retrieval, cited answers, local and OpenRouter backends with idle unload
5. Transcripts (yt-dlp then local speech-to-text) and web access
6. Studio (flashcards, quiz, tutor, report, timeline, summary) and knowledge graph
7. Polish and Mac build
