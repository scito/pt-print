# SPDX-License-Identifier: GPL-3.0-only
<#
.SYNOPSIS
    Windows: update the dependencies, run the checks and build the release binary.

.DESCRIPTION
    Runs cargo update (semver-compatible; also the versions in docs/dependencies.md), fmt, clippy and the tests, and builds pt-print.exe with
    the MSVC toolchain for this machine (x86_64 or ARM64). Needs Rust (rustup) with the MSVC
    toolchain and the Visual Studio Build Tools ("Desktop development with C++").

.PARAMETER NoUpdate
    Keep Cargo.lock and docs/dependencies.md as they are.
.PARAMETER NoTest
    Skip fmt, clippy and tests.
.PARAMETER Target
    Rust target, default: x86_64-pc-windows-msvc or aarch64-pc-windows-msvc for this machine.
.PARAMETER Zip
    Also pack pt-print-<version>-windows-<arch>.zip like the release workflow.
.PARAMETER Install
    Copy pt-print.exe to %LOCALAPPDATA%\Programs\pt-print and add that folder to the user PATH.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Zip
#>
[CmdletBinding()]
param(
    [switch]$NoUpdate,
    [switch]$NoTest,
    [string]$Target,
    [switch]$Zip,
    [switch]$Install
)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Step([string]$Text) { Write-Host "`n==> $Text" -ForegroundColor Cyan }
# Stop on a failing native command (cargo); $ErrorActionPreference does not cover them in PS 5.
function Run {
    & $args[0] $args[1..($args.Count - 1)]
    if ($LASTEXITCODE -ne 0) { throw "failed ($LASTEXITCODE): $($args -join ' ')" }
}

if (-not $Target) {
    $Target = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
}
$arch = if ($Target -like 'aarch64-*') { 'arm64' } else { 'x86_64' }

if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Run rustup target add $Target
}

if (-not $NoUpdate) {
    Step 'Updating dependencies (cargo update)'
    Run cargo update
    # as docs_sync in scripts/deps.sh, which needs Bash
    $env:UPDATE_GOLDEN = '1'
    try { Run cargo test -q -p architecture-tests --test dependencies }
    finally { Remove-Item Env:UPDATE_GOLDEN }
    git --no-pager diff --stat -- Cargo.lock docs/dependencies.md
}

if (-not $NoTest) {
    Step 'Checks'
    Run cargo fmt --all --check
    Run cargo clippy --workspace --all-targets --all-features -- -D warnings
    Run cargo test --workspace
    Run cargo test --workspace --all-features
}

Step "Building Windows release ($Target)"
Run cargo build --release --locked --target $Target -p pt-print
$exe = "target\$Target\release\pt-print.exe"
$version = (& $exe --version).Split(' ')[-1]

if ($Zip) {
    Step 'ZIP'
    $name = "pt-print-v$($version.TrimStart('v'))-windows-$arch"
    $dir = "target\dist\$name"
    Remove-Item -Recurse -Force $dir, "$dir.zip" -ErrorAction SilentlyContinue
    New-Item -ItemType Directory "$dir\licenses" | Out-Null
    Copy-Item $exe $dir
    Copy-Item README.md, CHANGELOG.md, docs\config.example.toml $dir
    Copy-Item LICENSE "$dir\licenses\LICENSE-pt-print.txt"
    Copy-Item tests\fonts\LICENSE-Roboto.txt, tests\fonts\LICENSE-RobotoMono.txt, tests\fonts\LICENSE-NotoSymbols.txt, tests\fonts\LICENSE-NotoEmoji.txt, LICENSES\Unicode-3.0.txt, tests\fonts\LICENSE-KaTeX.txt "$dir\licenses"
    Compress-Archive -Path $dir -DestinationPath "$dir.zip"
    Get-FileHash -Algorithm SHA256 "$dir.zip" | Format-List Hash, Path
}

if ($Install) {
    Step 'Installing'
    $bin = Join-Path $env:LOCALAPPDATA 'Programs\pt-print'
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item $exe $bin -Force
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($userPath -split ';') -notcontains $bin) {
        [Environment]::SetEnvironmentVariable('Path', "$userPath;$bin".TrimStart(';'), 'User')
        Write-Host "Added $bin to the user PATH; open a new terminal."
    }
    Write-Host "Completion: see README 'Shell completion'."
}

Step 'Done'
Get-Item $exe | Format-List FullName, Length, LastWriteTime
& $exe --version
