# Locally use a unique per-user product. Only the disposable hosted runner installs the real MSI.
param([switch]$HostedRunner, [string]$PreviousClient)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
if ($HostedRunner -and ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true')) {
    throw 'The production identity requires a clean GitHub-hosted runner'
}
$id = 'TeroQA' + [guid]::NewGuid().ToString('N')
$name = if ($HostedRunner) {'Tero'} else {$id}
$stage = (New-Item -ItemType Directory -Path "target/$id").FullName
$program = Join-Path $env:LOCALAPPDATA "Programs\$name"
$data = Join-Path $env:LOCALAPPDATA $name
$reg = "HKCU:\Software\$name"
$link = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
foreach ($path in $program,$data,$reg,$link) {
    if (Test-Path -LiteralPath $path) {throw "Refusing to overwrite $path"}
}
$source = Get-Content packaging/Tero.wxs -Raw
if (!$HostedRunner) {
    $source = $source.Replace('Name="Tero"', "Name=""$name""").Replace('Software\Tero', "Software\$name")
    $source = $source.Replace('D41BEF71-8C5F-43A1-9F3F-4005F257F56A',[guid]::NewGuid().ToString())
    $source = $source.Replace('16CE9536-31FA-465C-B7B6-79895F3E402E',[guid]::NewGuid().ToString())
    if ($source -match 'Name="Tero"|Software\\Tero"|D41BEF71|16CE9536' -or
        ([regex]::Matches($source, $name)).Count -ne 4) {throw 'Expected isolated MSI identity'}
}
$upgradeCode = '{' + ([xml]$source).Wix.Package.UpgradeCode.ToUpperInvariant() + '}'
$installer = New-Object -ComObject WindowsInstaller.Installer
function Get-TeroProductCount {
    $related = $installer.GetType().InvokeMember('RelatedProducts', 'GetProperty', $null, $installer, @($upgradeCode))
    $related.GetType().InvokeMember('Count', 'GetProperty', $null, $related, $null)
}
if ((Get-TeroProductCount) -ne 0) {throw 'Product already installed'}
function Build-TeroTestInstaller($label, $xml) {
    $xml | Set-Content -LiteralPath "$stage/$label.wxs" -Encoding utf8
    & target/wix/wix.exe build "$stage/$label.wxs" -arch x64 -o "$stage/$label.msi" -intermediateFolder "$stage/$label" -pdbtype none
    if ($LASTEXITCODE) {throw "Cannot build $label installer"}
}
function Invoke-TeroInstaller($operation,$package,$step) {
    $process = Start-Process msiexec.exe -WindowStyle Hidden -Wait -PassThru -ArgumentList @(
        $operation, """$package""", '/qn', '/norestart', '/l*v', """$stage\$step.log""")
    if ($process.ExitCode) {throw "Windows Installer $step failed ($($process.ExitCode)). See $stage\$step.log"}
}
function Test-TeroPayload($folder, $oldClient) {
    $files = @(Get-ChildItem -LiteralPath dist/Tero -File)
    if (Compare-Object @($files.Name) @(Get-ChildItem -LiteralPath $folder -Force -Name)) {throw 'Unexpected file list'}
    foreach ($f in $files) {
        $reference = if ($oldClient -and $f.Name -eq 'Tero.exe') {$oldClient} else {$f.FullName}
        if ((Get-FileHash $reference).Hash -ne (Get-FileHash (Join-Path $folder $f.Name)).Hash) {throw "Mismatch in $($f.Name)"}
    }
}
$sums = @(Get-Content dist/SHA256SUMS | Sort-Object -Unique)
if ($sums.Count -ne 2) {throw 'Expected checksums for both desktop packages'}
foreach ($line in $sums) {
    if ($line -notmatch '^([a-f0-9]{64})  (Tero-windows-x64\.(msi|zip))$' -or
        (Get-FileHash -LiteralPath "dist/$($Matches[2])").Hash -ne $Matches[1]) {throw 'Checksum mismatch'}
}
Expand-Archive dist/Tero-windows-x64.zip "$stage/unpacked"
Test-TeroPayload "$stage/unpacked/Tero"
$old = $source
if ($PreviousClient) {
    Copy-Item -LiteralPath $PreviousClient -Destination "$stage/Tero.exe"
    $old = $source.Replace('dist\Tero\Tero.exe', "target\$id\Tero.exe")
}
Build-TeroTestInstaller previous ($old -replace 'Version="[0-9.]+"','Version="0.0.9"')
Build-TeroTestInstaller rebuild $old
$final = (Resolve-Path 'dist/Tero-windows-x64.msi').Path
if (!$HostedRunner) {
    Build-TeroTestInstaller final $source
    $final = "$stage\final.msi"
}
$installed = $null
New-Item -ItemType Directory -Path $data | Out-Null
$db = Join-Path $data 'tero.db'
try {
    python -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('create table marker as select 42 as value'); c.commit(); c.close()" $db
    if ($LASTEXITCODE) {throw 'Could not create disposable catalog'}
    $before = (Get-FileHash $db).Hash
    foreach ($step in 'previous','rebuild','final') {
        $path = if ($step -eq 'final') {$final} else {"$stage\$step.msi"}
        Invoke-TeroInstaller /i $path $step
        $installed = $path
        if (!(Test-Path -LiteralPath $link) -or (Get-ItemPropertyValue $reg Installed) -ne 1) {throw "Missing shortcut or marker after $step"}
        $oldClient = if ($step -ne 'final') {$PreviousClient}
        Test-TeroPayload $program $oldClient
        if ((Get-TeroProductCount) -ne 1) {throw "Expected one registered product after $step"}
        if ((Get-FileHash $db).Hash -ne $before) {throw "Catalog changed after $step"}
        "$step installation OK"
    }
} finally {
    if ($installed) {Invoke-TeroInstaller /x $installed uninstall}
}
if ((Get-TeroProductCount) -ne 0 -or (Test-Path -LiteralPath $program) -or (Test-Path -LiteralPath $link) -or
    (Get-ItemProperty -LiteralPath $reg -Name Installed -ErrorAction SilentlyContinue) -or
    (Get-FileHash $db).Hash -ne $before) {throw 'Unexpected state after uninstall'}
Remove-Item -LiteralPath $db
[IO.Directory]::Delete($data, $false)
'Uninstall and disposable catalog preservation OK'
