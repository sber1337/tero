param([switch]$TestVaultInstaller)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
if (!(Test-Path target/wix/wix.exe)) {
    dotnet tool install wix --version 4.0.6 --tool-path target/wix
    if ($LASTEXITCODE) {throw 'Could not install local WiX'}
}
$client = cargo pkgid --locked -p tero-app
if ($LASTEXITCODE) {throw 'Cannot resolve tero-app'}
$appOut = cargo build --locked --release --workspace --message-format=json-render-diagnostics |
    ForEach-Object {
        if ($_ -match '"build-script-executed"') {
            $build = $_ | ConvertFrom-Json
            if ($build.package_id -eq $client) {
                $build.out_dir
            }
        }
    }
if ($LASTEXITCODE) {throw 'Build failed'}
if (!$appOut) {throw 'Missing tero-app build output directory'}
$icon = Join-Path $appOut 'Tero.ico'
if ($TestVaultInstaller) {
    $bundle = Join-Path $appOut 'vault.tar.gz'
    if (!(Test-Path -LiteralPath $bundle -PathType Leaf)) {throw "Missing Vault bundle: $bundle"}
    python tests/vault_installer.py $bundle
    if ($LASTEXITCODE) {throw 'Vault installer tests failed'}
}
New-Item -ItemType Directory -Force -Path dist/Tero | Out-Null
Copy-Item -LiteralPath $icon -Destination dist/Tero.ico
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$payload = "$target/release/Tero.exe","$target/release/tero-mcp.exe",'config/tiles.lua','LICENSE','docs/PLATFORM.md'
Copy-Item -LiteralPath $payload -Destination dist/Tero
foreach ($language in '', '.ru') {
    foreach ($name in 'LUA-AGENTS','MCP','PLUGINS') {
        Copy-Item -LiteralPath "docs/$name$language.md" -Destination dist/Tero
    }
    $guide = Get-Content -LiteralPath "docs/GUIDE$language.md" -Raw -Encoding utf8
    $guide = $guide.Replace('(../PROFILES', '(PROFILES').Replace('(GUIDE.md)', '(README.md)').Replace('(GUIDE.ru.md)', '(README.ru.md)')
    Set-Content -LiteralPath "dist/Tero/README$language.md" -Value $guide -NoNewline -Encoding utf8
    $profiles = (Get-Content -LiteralPath "PROFILES$language.md" -Raw -Encoding utf8).Replace('(docs/LUA-AGENTS', '(LUA-AGENTS')
    Set-Content -LiteralPath "dist/Tero/PROFILES$language.md" -Value $profiles -NoNewline -Encoding utf8
}
$notices = 'assets/brands/Devicon-LICENSE','assets/brands/SimpleIcons-LICENSE.md','assets/brands/SimpleIcons-DISCLAIMER.md','assets/brands/Papirus-LICENSE','assets/flags/LICENSE','assets/icons/Tabler-LICENSE','assets/brands/sources.json'
$licenseLines = foreach ($file in $notices) {
    "=== $file ==="
    Get-Content -LiteralPath $file -Raw
}
$licenseLines | Set-Content -Encoding utf8 -LiteralPath dist/Tero/NOTICE.txt
$expected = @($payload | ForEach-Object { Split-Path $_ -Leaf }) + @('NOTICE.txt')
foreach ($language in '', '.ru') {
    foreach ($name in 'README','PROFILES','LUA-AGENTS','MCP','PLUGINS') {
        $expected += "$name$language.md"
    }
}
if (Compare-Object $expected @(Get-ChildItem -LiteralPath dist/Tero -Force -Name)) {
    throw 'Unexpected files in dist/Tero. Build the client in a clean checkout.'
}
Compress-Archive -LiteralPath dist/Tero -DestinationPath dist/Tero-windows-x64.zip -Force
target/wix/wix.exe build packaging/Tero.wxs -arch x64 -o dist/Tero-windows-x64.msi -intermediateFolder target/installer -pdbtype none
if ($LASTEXITCODE) {throw 'Installer build failed'}
Get-FileHash -LiteralPath dist/Tero-windows-x64.msi,dist/Tero-windows-x64.zip -Algorithm SHA256 | ForEach-Object {"$($_.Hash)  $(Split-Path $_.Path -Leaf)"} | Set-Content -Encoding ascii dist/SHA256SUMS
