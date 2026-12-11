# Making the Windows app

## Once, on your PC
1. Install the build tools: Rust (rustup, MSVC toolchain), Node 22, "Desktop development with C++" from Visual Studio Build Tools. WebView2 ships with Windows 10/11.
2. In the project folder: `npm install`, then `cargo test --workspace` and `npm run build` (both must pass).
3. Try the real app: `npm run tauri dev`. Check, with your own files: import a PDF, a page, a playlist; ask a question; Settings → Download a backup, then Restore on a fresh data folder.
4. Build the installer: `npm run tauri build -- --bundles nsis`. It is written to `target\release\bundle\nsis\Study Hub_0.1.0_x64-setup.exe`. It installs for the current user only (no administrator prompt).
5. Install it on a clean user or computer and run through step 3 again.

## Releasing for others
1. Put the project in a public GitHub repository (free Actions minutes).
2. Raise the version in `src-tauri/tauri.conf.json` (and `Cargo.toml`), commit, then `git tag v0.1.0 && git push --tags`.
3. The `release` workflow builds the Windows installer and a universal macOS `.dmg` on GitHub's runners and attaches both to a GitHub release. Share that page's link.
4. Windows will show "Windows protected your PC" for an unsigned installer: More info → Run anyway. Code signing costs money and can be added later.

## Later
- Automatic updates: Tauri's updater plugin with the release files as the source (needs a signing key pair kept as a repository secret).
- Mac notarization and Windows code signing (both need paid certificates; until then users see a one-time warning).
