# Run on an interactive Windows desktop as the normal signed-in user.
[CmdletBinding()]
param(
    [switch]$LocalTools, [switch]$Offline, [switch]$NoGui, [switch]$GuiOnly,
    [ValidateSet('ui','handoff','workspace','languages','settings','design','agent','publish','production','figures')]
    [string[]]$Scenario = @('ui','handoff','workspace','languages','settings','design','agent','publish','production','figures')
)
. (Join-Path $PSScriptRoot 'windows-env.ps1') -LocalTools:$LocalTools -Offline:$Offline
if ($GuiOnly -and $NoGui) { throw 'Select GUI tests or console tests.' }
$previousCanvas = $env:SCIDRAW_RUST_CANVAS
$previousWebView = $env:WEBVIEW2_USER_DATA_FOLDER
Push-Location -LiteralPath $SciDrawRoot
try {
    if (-not $GuiOnly) {
        Invoke-SciDrawTool python.exe Scripts/check-versions.py
        Initialize-SciDrawFrontend
        Invoke-SciDrawTool npm.cmd --prefix apps/desktop test
        $env:SCIDRAW_RUST_CANVAS = $null
        Invoke-SciDrawTool node.exe --experimental-strip-types --test 'Tests/*.test.cjs'
        $env:SCIDRAW_RUST_CANVAS = '1'
        Invoke-SciDrawTool node.exe --experimental-strip-types --test Tests/alignment.test.cjs Tests/grid.test.cjs
        $env:SCIDRAW_RUST_CANVAS = $previousCanvas
        Invoke-SciDrawTool python.exe Scripts/test-prompt.py
        python.exe -c "from importlib.util import find_spec; import sys; sys.exit(0 if find_spec('jsonschema') else 1)"
        if ($LASTEXITCODE -eq 0) {
            $fixtures = @(Get-ChildItem -LiteralPath 'docs/verification/macos','docs/verification/windows' -Filter '*.scidraw' -File |
                Sort-Object Name | ForEach-Object { $_.FullName })
            Invoke-SciDrawTool python.exe packages/contracts/verify_storage.py @fixtures
            Invoke-SciDrawTool python.exe packages/contracts/verify_protocol.py
        } elseif ($env:GITHUB_ACTIONS -eq 'true') {
            throw 'Missing jsonschema in CI'
        } else {
            Write-Warning 'Optional JSON Schema checks skipped, install jsonschema in your Python environment.'
        }
        Invoke-SciDrawTool cargo fmt --all '--' --check
        Invoke-SciDrawTool cargo clippy --locked --workspace --all-targets '--' -D warnings
        Invoke-SciDrawTool cargo test --locked --workspace --no-fail-fast
        if (-not $NoGui) {
            # The native dialog test is disabled in headless cargo test runs.
            Invoke-SciDrawTool cargo test --locked -p scidraw-desktop platform::tests::native_file_panels '--' --ignored --exact --test-threads=1
        }
        Invoke-SciDrawTool cargo build --locked -p scidraw-desktop -p scidraw-cli
    }
    if ($NoGui) { return }
    $app = Join-Path $env:CARGO_TARGET_DIR 'debug\scidraw-desktop.exe'
    if (-not (Test-Path -LiteralPath $app)) { throw 'Build the debug application before -GuiOnly.' }
    $report = Join-Path $env:CARGO_TARGET_DIR ("windows-qa\" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $report | Out-Null
    Write-Host "Logs $report"
    $failures = @()
    foreach ($item in $Scenario) {
        $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $report "WebView2-$item"
        $log = Join-Path $report "$item.log"
        Write-Host "Starting $item"
        & $app "--qa-$item" *> $log
        $code = $LASTEXITCODE
        $result = Get-Content -LiteralPath $log
        $result | Select-String 'QA client |QA installed OCR |SciDraw QA (PASS|FAILED)' | ForEach-Object { $_.Line }
        if ($code -ne 0 -or -not ($result -match '^SciDraw QA PASS ')) {
            $failures += $item
            Get-Content -LiteralPath $log -Tail 8
        }
    }
    if ($failures.Count) { throw "SciDraw GUI checks failed: $($failures -join ', ')" }
    Write-Host "Passed all $($Scenario.Count) requested Windows UI checks."
} finally {
    $env:SCIDRAW_RUST_CANVAS = $previousCanvas
    $env:WEBVIEW2_USER_DATA_FOLDER = $previousWebView
    Pop-Location
}
