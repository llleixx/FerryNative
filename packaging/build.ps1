# Run in PowerShell 7 on Windows x64. Build output and intermediate files stay under dist/.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $repo 'dist'
$build = Join-Path $dist ([guid]::NewGuid().ToString('N').Substring(0,8))
$payload = Join-Path $build 'payload'
$upstream = Join-Path $build 'pasteferry'
$tag = 'v0.2.3'
$rev = '15653cb7841d4519bd912a9071be520d372c3307'
$msi = Join-Path $dist "FerryNative-$tag-windows-x64.msi"
$src = Join-Path $dist "FerryNative-$tag-backend-source.zip"
[void][IO.Directory]::CreateDirectory($payload)
Push-Location $repo
try {
    if (!$env:RC) {
        $env:RC = (Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe' |
            Sort-Object FullName -Descending | Select-Object -First 1).FullName
    }
    $env:CGO_ENABLED = '0'
    $env:GOWORK = 'off'
    if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $build 'target' }
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$repo=/source", "--remap-path-prefix=$cargoHome=/cargo", "--remap-path-prefix=$env:CARGO_TARGET_DIR=/target") -join [char]31
    cargo test --workspace --release --locked
    & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -File "$PSScriptRoot\menu-tests.ps1"
    cargo build --workspace --locked --release
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\ferry-native.exe" -Destination "$payload\FerryNative.exe"

    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\ferry_explorer.dll" -Destination "$payload\FerryNative.Menu.0.2.2.dll"
    git -c core.autocrlf=false clone --quiet --branch v2.17.0 --depth 1 https://github.com/baiyuze/pasteferry.git $upstream
    if ((git -C $upstream rev-parse HEAD) -ne $rev) { throw 'Unexpected upstream commit' }
    git -C $upstream apply --index "$PSScriptRoot\pasteferry.patch"
    Copy-Item -LiteralPath "$PSScriptRoot\ferrynative_test.go" -Destination "$upstream\client-core\internal\config"
    git -C $upstream add client-core/internal/config/ferrynative_test.go
    $tree = git -C $upstream write-tree
    git -C $upstream archive --format=zip --prefix=PasteFerry-core/ --output=$src $tree -- client-core proto server LICENSE LICENSING.md
    Set-Location "$upstream\client-core"
    go test -mod=readonly -run '^TestFerryNativeDesktopDefaults$' ./internal/config
    go build -mod=readonly -trimpath -buildvcs=false -ldflags '-s -w -H=windowsgui -X main.version=2.17.0' -o "$payload\FerryNative.Service.exe" ./cmd/pasteferryd
    Set-Location $repo
    python packaging/notices.py $payload $upstream
    Set-Location $build
    wix extension add WixToolset.UI.wixext/5.0.2
    wix build "$PSScriptRoot\FerryNative.wxs" -arch x64 -culture zh-CN -ext WixToolset.UI.wixext -d "Source=$PSScriptRoot" -d "Payload=$payload" -intermediateFolder "$build\obj" -pdbtype none -o $msi
    Get-FileHash -LiteralPath $msi,$src -Algorithm SHA256 | ForEach-Object {
        $_.Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($_.Path)
    } | Set-Content -LiteralPath "$dist\SHA256SUMS.txt" -Encoding ascii
} finally {
    Pop-Location
}
