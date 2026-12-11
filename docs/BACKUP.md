# Backup and restore

- Settings → Your data → **Download a backup** writes one .zip: `studyhub-backup.json` (what is inside), `library.db` (a consistent snapshot, taken with `VACUUM INTO`) and `files/…` (every stored file, unchanged).
- **Restore from a backup…** (Settings, or on the first-launch screen) unpacks into a scratch folder, checks the library opens and passes `PRAGMA quick_check`, then swaps it in. Whatever was there is moved to `before-restore-<time>` inside the data folder; nothing is deleted. A failed swap is rolled back.
- Zip entries are limited to the manifest, `library.db` and `files/…`; any other path (including `..`) refuses the whole restore.
- API keys live in the OS credential store and are never in a backup. Settings such as the chosen AI provider and your name are (they are in the database).
- Backups from a newer app version are refused with a clear message; older ones are upgraded when opened.
- Tests: `crates/core/tests/backup.rs`.

## What takes space
Files (PDFs, scans, thumbnails, pages) are stored once by hash. The database holds notes, drawings, transcripts and the text search. The AI search index (vectors) is the part that grows with the amount of text; Settings shows all three. Downloaded audio for transcription and the web-page cache clean themselves up.
