$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
npm.cmd ci --prefix admin
if ($LASTEXITCODE) {throw 'Could not install the web admin dependencies'}
npm.cmd run build --prefix admin
if ($LASTEXITCODE) {throw 'Could not build the web admin'}
cargo build --release --locked -p tero-server --features organization
if ($LASTEXITCODE) {throw 'Could not build Tero Server'}

# Package only the compiled site. Local environment files stay outside the archive.
$stage = Join-Path (Get-Location) ("target/tero-package-" + [guid]::NewGuid().ToString('N'))
$root = Join-Path $stage 'Tero-server'
New-Item -ItemType Directory -Path "$root/admin" -Force | Out-Null
New-Item -ItemType Directory -Path dist -Force | Out-Null
Copy-Item -LiteralPath 'admin/dist' -Destination "$root/admin" -Recurse
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
Copy-Item -LiteralPath "$target/release/tero-server.exe",'deploy/permissions.yaml','docs/PLATFORM.md','LICENSE' -Destination $root
$zip = 'dist/Tero-server-windows-x64.zip'
Compress-Archive -LiteralPath $root -DestinationPath $zip -Force
Get-FileHash -LiteralPath $zip -Algorithm SHA256 | ForEach-Object {"$($_.Hash)  $(Split-Path $_.Path -Leaf)"} | Set-Content -Encoding ascii "$zip.sha256"
