# SPDX-License-Identifier: GPL-3.0-only
<#
.SYNOPSIS
    Windows: run the checks and build the release binary, optionally with updated dependencies.

.DESCRIPTION
    Runs fmt, clippy and the tests, and builds pt-print.exe with the MSVC toolchain for this
    machine (x86_64 or ARM64). Needs Rust (rustup) with the MSVC toolchain and the Visual Studio Build Tools ("Desktop development with C++").

.PARAMETER Update
    First update the dependencies in Cargo.lock (cargo update, semver-compatible) and their versions
    in docs/dependencies.md; if the checks pass, commit these two files without asking, before the
    release build (never with -NoTest, or if they were already changed; nothing is pushed).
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
    [switch]$Update,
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

# The same as scripts/deps-common.sh, which needs Bash
$depsFiles = 'Cargo.lock', 'docs/dependencies.md'
$depsMessage = 'chore(deps): update compatible versions'
$depsState = ''   # '': no update; pending: not committed because of $depsReason; committed; current
$depsReason = 'the update or the checks failed'
function Test-DepsChanged {
    git diff --quiet HEAD -- $depsFiles
    return $LASTEXITCODE -ne 0
}
# at the end of the output, also after a failure
function Show-DepsHint {
    if ($script:depsState -eq 'committed') {
        Write-Host "`n DEPENDENCIES UPDATED AND COMMITTED " -ForegroundColor White -BackgroundColor DarkBlue -NoNewline
        Write-Host " $(git --no-pager log -1 --format='%h %s' -- $depsFiles)"
        Write-Host "On $(git branch --show-current), not pushed."
    } elseif ($script:depsState -eq 'current') {
        Write-Host "`nDependencies: already up to date, nothing to commit."
    } elseif ($script:depsState -eq 'pending' -and (Test-DepsChanged)) {
        Write-Host "`n DEPENDENCIES CHANGED, NOT COMMITTED " -ForegroundColor Black -BackgroundColor Yellow -NoNewline
        Write-Host " $script:depsReason"
        Write-Host 'A build from this state has a "-dirty" version. Commit or discard the changes:'
        Write-Host "  git commit -m '$depsMessage' -- $depsFiles"
        Write-Host "  git restore --staged --worktree -- $depsFiles"
    }
}
trap { Show-DepsHint; break }

if (-not $Target) {
    $Target = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
}
$arch = if ($Target -like 'aarch64-*') { 'arm64' } else { 'x86_64' }

if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Run rustup target add $Target
}

if ($Update) {
    Step 'Updating dependencies (cargo update)'
    $depsChangedBefore = [bool](git status --porcelain -- $depsFiles)
    $depsState = 'pending'
    Run cargo update
    # as docs_sync in scripts/deps.sh, which needs Bash
    $env:UPDATE_GOLDEN = '1'
    try { Run cargo test -q -p architecture-tests --test dependencies }
    finally { Remove-Item Env:UPDATE_GOLDEN }
    git --no-pager diff --stat -- $depsFiles
}

if (-not $NoTest) {
    Step 'Checks'
    Run cargo fmt --all --check
    Run cargo clippy --workspace --all-targets --all-features -- -D warnings
    Run cargo test --workspace
    Run cargo test --workspace --all-features
}

if ($Update) {
    Step 'Committing the updated dependencies'
    if (-not (Test-DepsChanged)) {
        $depsState = 'current'
    } elseif ($NoTest) {
        $depsReason = 'the checks were skipped (-NoTest)'
    } elseif ($depsChangedBefore) {
        $depsReason = "$($depsFiles): already changed before the update"
    } else {
        git commit -m $depsMessage -- $depsFiles
        if ($LASTEXITCODE -eq 0) { $depsState = 'committed' } else { $depsReason = 'git commit failed' }
    }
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
Show-DepsHint
