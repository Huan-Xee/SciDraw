# PowerShell 7. A source checkout needs Node, Rust, the WASM target and a native linker.
[CmdletBinding()]
param([switch]$LocalTools, [switch]$Offline, [switch]$Release, [switch]$Package)
. (Join-Path $PSScriptRoot 'windows-env.ps1') -LocalTools:$LocalTools -Offline:$Offline
Push-Location -LiteralPath $SciDrawRoot
try {
    Initialize-SciDrawFrontend
    Invoke-SciDrawTool npm.cmd --prefix apps/desktop run build
    $options = @('build', '--locked', '-p', 'scidraw-desktop', '-p', 'scidraw-cli')
    $profile = 'debug'
    if ($Release -or $Package) { $options += '--release'; $profile = 'release' }
    Invoke-SciDrawTool cargo @options
    $out = Join-Path $env:CARGO_TARGET_DIR $profile
    $app = Join-Path $out 'scidraw-desktop.exe'
    $cli = Join-Path $out 'scidraw.exe'
    $loader = Join-Path $out 'WebView2Loader.dll'
    foreach ($file in @($app,$cli)) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing build output $file" }
    }
    if ($hostTriple.EndsWith('-gnu') -and -not (Test-Path -LiteralPath $loader)) {
        throw 'The GNU executable needs the WebView2 loader supplied by the locked Rust SDK.'
    }
    Write-Host "Built $app"
    if (-not $Package) { return }

    $arch = switch ($hostTriple.Split('-')[0]) {
        'x86_64' { 'x64' }
        'aarch64' { 'arm64' }
        'i686' { 'x86' }
        default { throw "Unknown target $hostTriple" }
    }
    $rev = git rev-parse --short HEAD
    if ($LASTEXITCODE) { throw 'Cannot identify Git revision.' }
    if (git status --porcelain --untracked-files=no) { $rev += '-modified' }
    $stamp = Get-Date -Format yyyyMMdd-HHmmss
    $version = (Get-Content -Raw -LiteralPath apps/desktop/package.json | ConvertFrom-Json).version
    # Keep local builds separate while publishing a predictable, versioned asset name.
    $staging = Join-Path $SciDrawRoot "dist\SciDraw-Windows-$arch-$rev-$stamp"
    $dest = Join-Path $staging "SciDraw-$version-Windows-$arch"
    if ((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath "$dest.zip")) {
        throw 'A package with this timestamp already exists.'
    }
    New-Item -ItemType Directory -Path (Join-Path $dest 'bin') | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $dest 'examples') | Out-Null
    # SciDraw.exe and scidraw.exe collide on case-insensitive filesystems.
    Copy-Item -LiteralPath $app -Destination (Join-Path $dest 'SciDraw.exe')
    Copy-Item -LiteralPath $cli -Destination (Join-Path $dest 'bin\scidraw.exe')
    if (Test-Path -LiteralPath $loader) { Copy-Item -LiteralPath $loader -Destination $dest }
    foreach ($notice in 'ShapeNotices.txt','GeometryNotices.txt') {
        Copy-Item -LiteralPath (Join-Path 'resources' $notice) -Destination $dest
    }
    Copy-Item -LiteralPath 'resources/mathjax/LICENSE' -Destination (Join-Path $dest 'MathJax-LICENSE.txt')
    Copy-Item -LiteralPath 'docs/windows/START.zh-CN.md' -Destination (Join-Path $dest '使用说明.md')
    foreach ($sample in 'minimal.scidraw','branch.scidraw','gallery.scidraw','handoff.scidraw','geology.scidraw','science.scidraw','structure.scidraw','measurements.csv','measurements.xlsx') {
        Copy-Item -LiteralPath (Join-Path 'resources/examples' $sample) -Destination (Join-Path $dest 'examples')
    }
    Copy-Item -LiteralPath 'docs/verification/windows/design.scidraw' -Destination (Join-Path $dest 'examples')
    $manifest = [ordered]@{
        product='SciDraw'
        version=$version
        revision=$rev
        target=$hostTriple
        builtAt=(Get-Date).ToUniversalTime().ToString('o')
        files=@(Get-ChildItem -LiteralPath $dest -File -Recurse | Sort-Object FullName | ForEach-Object {
            [ordered]@{ path=[IO.Path]::GetRelativePath($dest,$_.FullName).Replace('\','/')
                bytes=$_.Length; sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash }
        })
    }
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $dest 'build.json') -Encoding utf8
    Compress-Archive -LiteralPath $dest -DestinationPath "$dest.zip" -CompressionLevel Optimal
    Write-Host "Portable $dest\SciDraw.exe"
    Write-Host "ZIP $dest.zip"
    Write-Host "SHA256 $((Get-FileHash -LiteralPath "$dest.zip" -Algorithm SHA256).Hash)"
} finally {
    Pop-Location
}
