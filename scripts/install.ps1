param([string]$Destination = (Join-Path $HOME ".envforge-cli"))
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw "Install stable Rust/Cargo first." }
& cargo install --locked --path $Root --root $Destination
if ($LASTEXITCODE -ne 0) { throw "Cargo installation failed." }
Write-Host "Installed in $Destination\bin. Add it to PATH if needed."
