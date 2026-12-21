# Dot-sourced only by the Windows build and test scripts. Changes are process-local.
param([switch]$LocalTools, [switch]$Offline)
$ErrorActionPreference = "Stop"
if (-not $IsWindows -or $PSVersionTable.PSVersion.Major -lt 7) {
    throw "Use PowerShell 7 on Windows."
}
$SciDrawRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$buildRoot = $SciDrawRoot
if ($SciDrawRoot -match '[^\x21-\x7e]') {
    $short = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($SciDrawRoot).ShortPath
    if ($short -and $short -notmatch '[^\x21-\x7e]') { $buildRoot = $short }
}
if ($LocalTools) {
    $tools = Join-Path $buildRoot 'target\win-tools'
    $nodeDir = Get-ChildItem -LiteralPath $tools -Filter 'node-v*-win-*' -Directory |
        Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'node.exe') } |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $nodeDir -or -not (Test-Path -LiteralPath (Join-Path $tools 'cargo\bin\cargo.exe'))) {
        throw "Local toolchain missing. Omit -LocalTools to use rustup and Node on PATH."
    }
    $env:CARGO_HOME = Join-Path $tools 'cargo'
    $env:RUSTUP_HOME = Join-Path $tools 'rustup'
    $env:Path = "$env:CARGO_HOME\bin;$($nodeDir.FullName);$env:Path"
    $env:npm_config_cache = Join-Path $tools 'npm-cache'
    if (Test-Path -LiteralPath (Join-Path $tools 'schema\jsonschema')) {
        $env:PYTHONPATH = "$(Join-Path $tools 'schema');$env:PYTHONPATH"
    }
}
$env:CARGO_TARGET_DIR = Join-Path $buildRoot 'target'
$env:PYTHONUTF8 = '1'
if ($Offline) {
    $env:CARGO_NET_OFFLINE = 'true'
    $env:npm_config_offline = 'true'
}
function Invoke-SciDrawTool {
    # A named $Program parameter consumes Cargo's -p as a PowerShell abbreviation.
    param([string]$Executable)
    & $Executable @args
    if ($LASTEXITCODE -ne 0) { throw "$executable failed with exit code $LASTEXITCODE" }
}
function Initialize-SciDrawFrontend {
    if (-not (Test-Path -LiteralPath 'apps/desktop/node_modules/.bin/vite.cmd')) {
        Invoke-SciDrawTool npm.cmd --prefix apps/desktop ci --ignore-scripts --no-audit --no-fund --registry=https://registry.npmjs.org --replace-registry-host=always
    }
}
$hostTriple = ((rustc -vV | Select-String '^host: ').Line -replace '^host: ','')
if ($hostTriple -eq 'x86_64-pc-windows-gnu') {
    if ($buildRoot -match '[^\x21-\x7e]') {
        throw 'GNU tools need an ASCII checkout without spaces or a usable Windows short path.'
    }
    foreach ($tool in @('clang.exe','ld.lld.exe','dlltool.exe','windres.exe')) {
        Get-Command $tool -ErrorAction Stop | Out-Null
    }
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'clang'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = '-C link-arg=-fuse-ld=lld'
} elseif ($hostTriple -notlike '*-pc-windows-msvc') {
    throw "Unsupported Windows toolchain $hostTriple"
}
if ([version](node.exe -p 'process.versions.node') -lt [version]'22.13.0') {
    throw 'Install Node.js 22.13 or newer.'
}
if ('wasm32-unknown-unknown' -notin (rustup target list --installed)) {
    throw 'First run rustup target add wasm32-unknown-unknown'
}
Write-Host "SciDraw $hostTriple / $(rustc --version) / Node $(node.exe --version)"
