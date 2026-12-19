# Embedded in the Rust client. Only the fixed certificate operation below is elevated.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$family = 'llleixx.FerryNative.Menu_zyh009a1r8n7g'
$packageName = 'llleixx.FerryNative.Menu'
$expectedPackage = 'DB32583ED1977F3975D180D31359E01F6D22702A7C2067972859516CB09C3A95'
$thumb = 'ED9AF37A0F66F0CF4D80F6EA96FB1F082B7F2EC6'
$storePath = "Cert:\LocalMachine\TrustedPeople\$thumb"
$marker = "HKLM:\SOFTWARE\FerryNative\MenuCertificates\$thumb"
$mode = $env:FERRY_MENU_OPERATION
$root = $env:FERRY_INSTALL_DIR

function Get-MenuPackage {
    Get-AppxPackage -Name $packageName | Where-Object { $_.PackageFamilyName -eq $family }
}

function Set-MenuTrust([bool]$add, [string]$publicData) {
    # Neither the install directory nor a command supplied by the MSI crosses UAC.
    # Recheck the exact DER digest in the elevated process before changing trust.
    $operation = {
        param($action, $data)
        $ErrorActionPreference = 'Stop'
        $id = 'ED9AF37A0F66F0CF4D80F6EA96FB1F082B7F2EC6'
        $sha = 'B5B313D21666388AFC994B19671532A63D7CA9CFF5985AE9D8630DF00A46F72F'
        $path = 'SOFTWARE\FerryNative\MenuCertificates\' + $id
        $machine = [Microsoft.Win32.Registry]::LocalMachine
        $store = [Security.Cryptography.X509Certificates.X509Store]::new('TrustedPeople','LocalMachine')
        $store.Open('ReadWrite')
        try {
            $matchesById = $store.Certificates.Find('FindByThumbprint',$id,$false)
            if ($action -eq 'add') {
                if ($matchesById.Count) { exit 0 }
                $cert = [Security.Cryptography.X509Certificates.X509Certificate2]::new([Convert]::FromBase64String($data))
            } else {
                $key = $machine.OpenSubKey($path)
                if (!$key -or $key.GetValue('Owner') -ne $sha) { exit 0 }
                $key.Close()
                if (Get-AppxPackage -AllUsers -Name 'llleixx.FerryNative.Menu' |
                    Where-Object { $_.PackageFamilyName -eq 'llleixx.FerryNative.Menu_zyh009a1r8n7g' -and
                        ($_.PackageUserInformation.InstallState -contains 'Installed') }) { exit 0 }
                if (!$matchesById.Count) { $machine.DeleteSubKey($path,$false); exit 0 }
                $cert = $matchesById[0]
            }
            $hash = [Security.Cryptography.SHA256]::Create().ComputeHash($cert.RawData)
            if ($cert.HasPrivateKey -or $cert.Thumbprint -ne $id -or [BitConverter]::ToString($hash).Replace('-','') -ne $sha) { exit 2 }
            if ($action -eq 'add') {
                $key = $machine.CreateSubKey($path)
                try { $key.SetValue('Owner',$sha) } finally { $key.Close() }
                try { $store.Add($cert) } catch { $machine.DeleteSubKey($path,$false); throw }
            } else {
                $store.Remove($cert)
                $machine.DeleteSubKey($path,$false)
            }
        } finally { $store.Close() }
        exit 0
    }
    $verb = if ($add) { 'add' } else { 'remove' }
    if ($publicData -notmatch '^[a-zA-Z0-9+/=]*$') { throw 'Invalid signer data' }
    $cmd = '-NoLogo -NoProfile -NonInteractive -Command "& {' + $operation.ToString() + '} ' + $verb + " '$publicData'" + '"'
    $proc = Start-Process -FilePath "$PSHOME\powershell.exe" -Verb RunAs -ArgumentList $cmd -WorkingDirectory ([Environment]::SystemDirectory) -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode -ne 0) { throw 'Certificate change failed' }
}

function Remove-Menu {
    $installed = Get-MenuPackage
    if (!$installed) { return }
    if ([version]$installed.Version -gt [version]'0.2.2.0') { throw 'A newer menu is installed' }
    Remove-AppxPackage -Package $installed.PackageFullName
    if ($mode -ne 'quiet' -and (Test-Path -LiteralPath $marker) -and (Test-Path -LiteralPath $storePath)) {
        Set-MenuTrust $false ''
    }
}

function Install-Menu {
    $file = Join-Path $root 'FerryNative.Menu.msix'
    $hash = [Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($file))
    if ([BitConverter]::ToString($hash).Replace('-','') -ne $expectedPackage) { throw 'Wrong menu package' }
    if (!(Test-Path -LiteralPath (Join-Path $root 'FerryNative.Menu.0.2.2.dll') -PathType Leaf)) { throw 'Missing menu DLL' }
    $signature = Get-AuthenticodeSignature -LiteralPath $file
    if ($signature.SignerCertificate.Thumbprint -ne $thumb) { throw 'Unexpected signer' }
    if ($mode -eq 'verify') { return }
    $installed = Get-MenuPackage
    $added = $false
    if (!(Test-Path -LiteralPath $storePath)) {
        Set-MenuTrust $true ([Convert]::ToBase64String($signature.SignerCertificate.RawData))
        $added = $true
    }
    try {
        if ((Get-AuthenticodeSignature -LiteralPath $file).Status -ne 'Valid') { throw 'Invalid signature' }
        if (!$installed -or $installed.Status -ne 'Ok' -or [version]$installed.Version -lt [version]'0.2.2.0') {
            Add-AppxPackage -Path $file -ExternalLocation $root
        }
        if ((Get-MenuPackage).Status -ne 'Ok') { throw 'Registration failed' }
    } catch {
        if ($added -and !$installed) { Set-MenuTrust $false '' }
        throw
    }
}

switch ($mode) {
    'install' { Install-Menu }
    'verify'  { Install-Menu }
    'remove'  { Remove-Menu }
    'quiet'   { Remove-Menu }
    default   { throw 'Unknown operation' }
}
