# PowerShell 7, Windows SDK. Create an identity package for the matching x64 MSI.
[CmdletBinding()]
param(
    [string]$SigningThumbprint,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist')
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$sdk = (Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\makeappx.exe' |
    Sort-Object FullName -Descending | Select-Object -First 1).DirectoryName
if (!$sdk) { throw 'Windows SDK not found' }
[xml]$manifest = Get-Content -Raw -LiteralPath "$PSScriptRoot\Menu.appxmanifest"
$identity = $manifest.Package.Identity
if ($SigningThumbprint) {
    if ($SigningThumbprint -notmatch '^[0-9a-f]{40}$') { throw 'Invalid certificate thumbprint' }
    $cert = Get-Item -LiteralPath "Cert:\CurrentUser\My\$SigningThumbprint"
    if (!$cert.HasPrivateKey) { throw 'No signing key available' }
    $identity.Publisher = $cert.Subject
}
$stage = Join-Path $OutputDirectory ([guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory("$stage\Assets")
$manifest.Save("$stage\AppxManifest.xml")
Add-Type -AssemblyName System.Drawing
$icon = [System.Drawing.Icon]::new("$PSScriptRoot\app.ico", 150, 150)
try {
    $bitmap = $icon.ToBitmap()
    try { $bitmap.Save("$stage\Assets\Menu.png", [System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $bitmap.Dispose() }
} finally { $icon.Dispose() }
# The MSI owns the executable and DLL, resolved via Add-AppxPackage -ExternalLocation.
$package = Join-Path $OutputDirectory "FerryNative.Menu-$($identity.Version)-x64.msix"
& "$sdk\makeappx.exe" pack /o /d $stage /nv /p $package
if ($SigningThumbprint) {
    & "$sdk\signtool.exe" sign /fd SHA256 /sha1 $SigningThumbprint /s My $package
} else {
    Write-Warning 'Build only. Sign the MSIX before deployment.'
}
