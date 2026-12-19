# Optional single-daemon mode. Never stop or replace the installed application.
$ErrorActionPreference = 'Stop'
try {
    $backend = Join-Path $env:LOCALAPPDATA 'Programs\PasteFerry\pasteferryd.exe'
    $frontend = Join-Path $PSScriptRoot 'FerryNative.exe'
    $runtime = Join-Path $env:LOCALAPPDATA 'FerryNative\v0.1.0'
    $config = Join-Path $env:LOCALAPPDATA 'PasteFerry\config.json'
    if (Get-Process -Name PasteFerry,pasteferryd,FerryNative,ferry-native -ErrorAction SilentlyContinue) {
        throw 'Exit FerryNative and quit PasteFerry from its tray icon before running this script.'
    }
    if ((Get-Content -LiteralPath $config -Raw -Encoding UTF8 | ConvertFrom-Json).quick_paste_disabled) {
        throw 'Enable Quick Paste in the original app first.'
    }
    $backendHash = 'A1CB2878DADA3F33EC2FE9B8EB9A773B486A8EB1297728709DE3091ED62F9ACB'
    $frontendHash = (Get-FileHash -LiteralPath $frontend -Algorithm SHA256).Hash
    function Copy-VerifiedBinary([string]$SourceFile, [string]$Name, [string]$Expected) {
        if ((Get-FileHash -LiteralPath $SourceFile -Algorithm SHA256).Hash -ne $Expected) {
            throw "Unsupported binary version at $SourceFile"
        }
        $targetFile = Join-Path $runtime $Name
        if (-not (Test-Path -LiteralPath $targetFile)) {
            [System.IO.File]::Copy($SourceFile, $targetFile, $false)
        }
        if ((Get-FileHash -LiteralPath $targetFile -Algorithm SHA256).Hash -ne $Expected) {
            throw "Unexpected existing file at $targetFile. No overwrite attempted."
        }
        return $targetFile
    }
    [void][System.IO.Directory]::CreateDirectory($runtime)
    $ui = Copy-VerifiedBinary $frontend 'PasteFerry.exe' $frontendHash
    $service = Copy-VerifiedBinary $backend 'pasteferryd.exe' $backendHash
    $child = Start-Process -FilePath $service -WorkingDirectory $runtime -WindowStyle Hidden -PassThru
    for ($i = 0; $i -lt 60; $i++) {
        Start-Sleep -Milliseconds 250
        if ($child.HasExited) { throw 'The Go service exited. Check PasteFerry logs.' }
        $picker = Get-Process -Name PasteFerry -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ui } | Select-Object -First 1
        if ($picker -and $picker.WaitForInputIdle(3000)) {
            Start-Process -FilePath $ui -WorkingDirectory $runtime
            return
        }
    }
    throw 'No quick paste window detected. Check the tray and quit the Go service before restarting the original app.'
} catch {
    Write-Warning $_.Exception.Message
    [void](Read-Host 'Press Enter to close')
    exit 1
}
