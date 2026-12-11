# One-time developer setup for Study Hub on Windows. Run in PowerShell.
$ErrorActionPreference = 'Stop'
function Need($cmd, $id, $name) {
  if (Get-Command $cmd -ErrorAction SilentlyContinue) { Write-Host "OK   $name"; return }
  Write-Host "Installing $name..."
  winget install --id $id -e --accept-source-agreements --accept-package-agreements
}
Need node  'OpenJS.NodeJS.LTS'            'Node.js'
Need rustc 'Rustlang.Rustup'              'Rust (rustup)'
Need git   'Git.Git'                      'Git'
if (-not (Test-Path 'C:\Program Files (x86)\Microsoft Visual Studio\Installer')) {
  Write-Host 'Installing Visual Studio Build Tools (C++)...'
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override '--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
}
Write-Host 'Done. Close and reopen PowerShell, then run: npm install'
