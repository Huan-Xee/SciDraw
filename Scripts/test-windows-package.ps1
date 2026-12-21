# Only run on a trusted local artifact produced by build-windows.ps1 -Package.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Archive,
    [ValidateSet('science','design','structure')][string]$Example = 'science'
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $PSVersionTable.PSVersion.Major -lt 7) { throw 'Use PowerShell 7 on Windows.' }
$source = (Resolve-Path -LiteralPath $Archive).Path
$token = [guid]::NewGuid().ToString('N')
$root = Join-Path $PSScriptRoot "..\target\windows-qa\$token"
$folder = Join-Path $root '解压 后'
New-Item -ItemType Directory -Path $folder | Out-Null
Expand-Archive -LiteralPath $source -DestinationPath $folder
$packages = @(Get-ChildItem -LiteralPath $folder -Directory)
if ($packages.Count -ne 1) { throw 'Expected one top-level application directory.' }
$base = $packages[0].FullName
$manifest = Get-Content -Raw -LiteralPath (Join-Path $base 'build.json') | ConvertFrom-Json
$all = @(Get-ChildItem -LiteralPath $base -Recurse -File)
if ($manifest.product -ne 'SciDraw' -or $all.Count -ne ($manifest.files.Count + 1)) { throw 'Invalid package inventory.' }
foreach ($file in $all) {
    $rel = [IO.Path]::GetRelativePath($base,$file.FullName).Replace('\','/')
    if ($rel -eq 'build.json') { continue }
    $meta = @($manifest.files | Where-Object path -CEQ $rel)
    if ($meta.Count -ne 1 -or $meta[0].bytes -ne $file.Length -or
        $meta[0].sha256 -ne (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash) {
        throw "File mismatch $rel"
    }
}
Write-Host "Verified $($manifest.files.Count) files at revision $($manifest.revision)."
$app = Join-Path $base 'SciDraw.exe'
$cli = Join-Path $base 'bin\scidraw.exe'
$sample = Join-Path $base "examples\$Example.scidraw"
$before = (Get-FileHash -LiteralPath $sample -Algorithm SHA256).Hash
$project = [IO.Compression.ZipFile]::OpenRead($sample)
try {
    $reader = [IO.StreamReader]::new($project.GetEntry('document.json').Open())
    try { $doc = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
} finally { $project.Dispose() }
$expected = switch ($Example) { 'science' { 4 } 'design' { 2 } 'structure' { 1 } }
$pageCount = if ($doc.pages) { $doc.pages.Count } else { $doc.boards.Count }
if (-not $doc.title -or $pageCount -ne $expected) { throw "Expected $expected boards in $Example." }
if ($Example -eq 'design' -and ($doc.nodes[0].rotationDeg -ne 30 -or
        -not $doc.nodes[0].flipX -or $doc.nodes[1].overrides.gradient.angle -ne 60)) {
    throw 'Expected the 1.6 transform and gradient example.'
}
$previous = @{}
foreach ($key in 'Path','LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','SCIDRAW_BRIDGE_INSTANCE') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
$process = $null
try {
    $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path (Join-Path $root 'user')).FullName
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'WebView2'
    $env:SCIDRAW_BRIDGE_INSTANCE = 'smoke-' + $token.Substring(0, 16)
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $help = & $cli help --json --lang en | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $help.tools.Count -ne 13) { throw 'Packaged CLI tools missing.' }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $app -WorkingDirectory $base -ArgumentList ('"' + $sample + '"') -PassThru -WindowStyle Hidden
    do {
        Start-Sleep -Milliseconds 100
        $process.Refresh()
        if ($process.HasExited) { throw "Window exited early, code $($process.ExitCode)" }
    } until ($process.MainWindowTitle -eq "$($doc.title)  —  SciDraw" -or $timer.Elapsed.TotalSeconds -gt 45)
    if ($process.MainWindowTitle -ne "$($doc.title)  —  SciDraw" -or -not $process.Responding) {
        throw "Could not open sample. Last window title $($process.MainWindowTitle)"
    }
    $timer.Stop()
    Write-Host "Opened $($doc.title) in $($timer.ElapsedMilliseconds) ms. Host working set $([math]::Round($process.WorkingSet64 / 1MB, 1)) MiB."
    $state = & $cli doctor --json --lang en 2>&1 | ConvertFrom-Json
    if ($state.code -ne 'APP_UNAVAILABLE' -or $state.reachable -ne $false) { throw 'Expected the bridge to be closed by default.' }
    Write-Host 'Packaged CLI reports 13 tools and no external connection.'
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key]) }
    if ($process -and -not $process.HasExited) {
        if (-not $process.CloseMainWindow() -or -not $process.WaitForExit(15000)) {
            throw "Test window did not close normally. Inspect PID $($process.Id)."
        }
    }
}
if ($process.ExitCode -ne 0) { throw "Unexpected exit code $($process.ExitCode)" }
if ((Get-FileHash -LiteralPath $sample -Algorithm SHA256).Hash -ne $before) {
    throw 'Opening the packaged example changed the project.'
}
Write-Host "Portable launch, clean exit and unchanged $Example project passed."
