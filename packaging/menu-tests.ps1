# Run under Windows PowerShell 5.1. No app registration, elevation, or trust changes.
$ErrorActionPreference='Stop'
$env:FERRY_MENU_OPERATION='verify'
$env:FERRY_INSTALL_DIR=$PSScriptRoot
function Test-Path { param($LiteralPath,$PathType)
    if ($LiteralPath -like '*.dll') {return $true}
    if ($LiteralPath -like 'Cert:*') {return $script:trusted}
    if ($LiteralPath -like 'HKLM:*') {return $script:owned}
    throw 'Unexpected path'
}
function Get-AppxPackage { param($Name)
    if ($script:active) { [pscustomobject]@{PackageFamilyName=$family; Version=[version]'0.2.2.0'; Status='Ok'; PackageFullName='fixture'} }
}
function Add-AppxPackage { param($Path,$ExternalLocation)
    if (!$script:trusted -or $ExternalLocation -ne $PSScriptRoot) {throw 'Bad registration'}
    $script:events += 'register'
    if ($script:fail) {throw 'Registration failed'}
    $script:active=$true
}
function Remove-AppxPackage { param($Package)
    if ($Package -ne 'fixture') {throw 'Bad package'}
    $script:events += 'unregister'
    $script:active=$false
}
function Start-Process {
    param($FilePath,$Verb,$ArgumentList,$WorkingDirectory,$WindowStyle,[switch]$Wait,[switch]$PassThru)
    if ($Verb -ne 'RunAs' -or $ArgumentList -notmatch ' -Command "([^"]+)"$') {throw 'Unexpected elevation'}
    [void][scriptblock]::Create($Matches[1])
    if ($ArgumentList -match "} add '([a-zA-Z0-9+/=]+)'") {
        $pub=[Security.Cryptography.X509Certificates.X509Certificate2]::new([Convert]::FromBase64String($Matches[1]))
        if ($pub.HasPrivateKey -or $pub.Thumbprint -ne $thumb) {throw 'Wrong certificate'}
        $script:events += 'trust'
        if ($script:cancel) { throw 'UAC declined' }
        $script:trusted=$true
        $script:owned=$true
    } elseif ($ArgumentList -match "} remove ''") {
        $script:events += 'cleanup'
        $script:trusted=$false
        $script:owned=$false
    } else { throw 'Bad action' }
    [pscustomobject]@{ExitCode=0}
}
function Assert-Events($wanted) {
    if (($script:events -join ',') -ne $wanted) { throw "Expected $wanted, got $script:events" }
    $script:events=@()
}
$script:events=@()
. "$PSScriptRoot\menu-install.ps1"
$signer = (Get-AuthenticodeSignature -LiteralPath "$PSScriptRoot\FerryNative.Menu.msix").SignerCertificate
function Get-AuthenticodeSignature { param($LiteralPath)
    [pscustomobject]@{SignerCertificate=$signer; Status=if($script:trusted){'Valid'}else{'NotTrusted'}}
}
$mode='install'
$script:cancel=$true
try {Install-Menu; throw 'Expected refusal'} catch {if ($_.Exception.Message -ne 'UAC declined') {throw}}
Assert-Events 'trust'
$script:cancel=$false
$script:fail=$true
try {Install-Menu; throw 'Expected failure'} catch {if ($_.Exception.Message -ne 'Registration failed') {throw}}
Assert-Events 'trust,register,cleanup'
$script:fail=$false
Install-Menu
Install-Menu
Assert-Events 'trust,register'
$mode='remove'
Remove-Menu
Assert-Events 'unregister,cleanup'
$script:trusted=$true
$mode='install'
Install-Menu
$mode='remove'
Remove-Menu
Assert-Events 'register,unregister'
$script:trusted=$false
$mode='install'
Install-Menu
$mode='quiet'
Remove-Menu
Assert-Events 'trust,register,unregister'
'Menu lifecycle tests passed'
