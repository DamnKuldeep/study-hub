$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
npm install
cargo test -p studyhub-core
npm run tauri build
Write-Host 'Installer is in src-tauri\target\release\bundle'
