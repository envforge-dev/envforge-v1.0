$ErrorActionPreference = "Stop"

if ($env:OS -ne "Windows_NT") { throw "Use prepare.sh on Linux or macOS." }

$processArchitecture = [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
$architecture = switch ($processArchitecture) {
    "X64" { "x86_64" }
    "Arm64" { "aarch64" }
    default { throw "Unsupported CPU architecture: $processArchitecture" }
}

$package = Join-Path "registry" "windows-$architecture/hello/1.0.0"
$bin = Join-Path $package "bin"
New-Item -ItemType Directory -Force -Path $bin | Out-Null
New-Item -ItemType File -Force -Path (Join-Path $package "deps.txt") | Out-Null

$source = Join-Path $PSScriptRoot "hello.rs"
& rustc $source -o (Join-Path $bin "hello.exe")
if ($LASTEXITCODE -ne 0) { throw "Could not build the example package." }

Write-Host "Created local hello package for windows-$architecture."
