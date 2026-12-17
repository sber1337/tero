param(
    [Parameter(Mandatory)][string]$PostgresBin,
    [string]$Server = "target/release/tero-server.exe",
    [string]$Site = "admin/dist",
    [string]$SyncClient = 'target/debug/examples/roundtrip.exe',
    [string]$Chrome = "",
    [string]$NatsServer = "",
    [ValidateScript({$_ -eq 0 -or ($_ -ge 2 -and $_ -le 250)})][int]$LoadHosts = 0,
    [ValidateRange(0,4320)][int]$SoakMinutes = 0,
    [switch]$DockerRecovery,
    [switch]$DatabaseTls,
    [switch]$ClickHouse
)
$ErrorActionPreference = 'Stop'
if ($SoakMinutes -and $LoadHosts -lt 2) {throw 'Use -LoadHosts 2 or more for a soak test'}
Set-Location (Split-Path $PSScriptRoot -Parent)
$bin = (Resolve-Path -LiteralPath $PostgresBin).Path
$binary = (Resolve-Path -LiteralPath $Server).Path
$env:TERO_ADMIN = (Resolve-Path -LiteralPath $Site).Path
$env:TERO_TEST_CHROME = $Chrome
$env:TERO_TEST_NATS = ''
$env:TERO_TEST_DOCKER = if ($DockerRecovery) { '1' } else { '' }
$env:TERO_TEST_LOAD_HOSTS = "$LoadHosts"
$env:TERO_TEST_SOAK_MINUTES = "$SoakMinutes"
$env:TERO_TEST_CLICKHOUSE = ''
$env:TERO_TEST_SYNC = (Resolve-Path -LiteralPath $SyncClient).Path
foreach ($port in 55391, 58422) {
    $test = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,$port)
    try { $test.Start() } finally { $test.Stop() }
}
$root = (Resolve-Path -LiteralPath target).Path
$stage = Join-Path $root ('test-platform-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
$db = Join-Path $stage 'db'
$running = $false
$broker = $null
$archive = $null
try {
    if ($ClickHouse) {
        $env:CLICKHOUSE_PASSWORD = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
        $id = docker run --detach --rm --cpus=2 --memory=2g -p 127.0.0.1::8123 -e CLICKHOUSE_USER=tero -e CLICKHOUSE_PASSWORD clickhouse/clickhouse-server:25.8
        if ($LASTEXITCODE -or $id -notmatch '^[a-f0-9]{64}$') { throw 'ClickHouse container did not start' }
        $archive = $id
        $address = docker port $archive 8123/tcp
        if ($address -notmatch '^127\.0\.0\.1:[0-9]+$') { throw 'Expected a local ClickHouse instance' }
        $env:TERO_TEST_CLICKHOUSE = "http://$address"
        $ready = $false
        for ($i=0; $i -lt 60; $i++) {
            try {
                $reply = Invoke-WebRequest "$env:TERO_TEST_CLICKHOUSE/ping" -TimeoutSec 2
                if ($reply.StatusCode -eq 200) { $ready=$true; break }
            } catch {}
            Start-Sleep -Milliseconds 500
        }
        if (!$ready) { throw 'ClickHouse did not become ready' }
    }
    $env:TERO_TEST_DB_PASSWORD = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
    $pwfile = Join-Path $stage 'initdb.password'
    Set-Content -LiteralPath $pwfile -Encoding ascii -Value $env:TERO_TEST_DB_PASSWORD
    & "$bin/initdb.exe" -D $db -U tero -A scram-sha-256 "--pwfile=$pwfile" --no-locale -E UTF8
    Remove-Item -LiteralPath $pwfile
    if ($LASTEXITCODE) {throw 'Could not initialize the test database'}
    $env:TERO_DB_CA = $null
    if ($DatabaseTls) {
        $rsa = [System.Security.Cryptography.RSA]::Create(2048)
        $req = [System.Security.Cryptography.X509Certificates.CertificateRequest]::new(
            'CN=localhost', $rsa, [Security.Cryptography.HashAlgorithmName]::SHA256,
            [Security.Cryptography.RSASignaturePadding]::Pkcs1)
        $san = [System.Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new()
        $san.AddDnsName('localhost')
        $san.AddIpAddress([Net.IPAddress]::Loopback)
        $req.CertificateExtensions.Add($san.Build())
        $cert = $req.CreateSelfSigned([DateTimeOffset]::UtcNow.AddMinutes(-5), [DateTimeOffset]::UtcNow.AddMinutes(60 + $SoakMinutes))
        $env:TERO_DB_CA = Join-Path $db 'server.crt'
        Set-Content -LiteralPath $env:TERO_DB_CA -Value $cert.ExportCertificatePem() -Encoding ascii
        Set-Content -LiteralPath "$db/server.key" -Value $rsa.ExportPkcs8PrivateKeyPem() -Encoding ascii
        $rsa.Dispose()
        $cert.Dispose()
        Add-Content -LiteralPath "$db/postgresql.conf" -Value 'ssl=on'
    }
    & "$bin/pg_ctl.exe" -D $db -l "$stage/postgres.log" -o "-h 127.0.0.1 -p 55391" -w start
    if ($LASTEXITCODE) {throw 'Could not start the test database'}
    $running = $true
    if ($NatsServer) {
        $env:TERO_TEST_NATS_PASS = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(24))
        $broker = Start-Process -FilePath (Resolve-Path -LiteralPath $NatsServer).Path -WindowStyle Hidden -WorkingDirectory $stage -ArgumentList @('--addr','127.0.0.1','-p','58422','-js','-sd','stream','--user','worker','--pass',$env:TERO_TEST_NATS_PASS) -PassThru
        Start-Sleep -Seconds 1
        if ($broker.HasExited) {throw "Local NATS did not start"}
        $env:TERO_TEST_NATS = '1'
    }
    python tests/loopback.py node admin/integration.cjs $binary
    if ($LASTEXITCODE) {throw 'Platform integration failed'}
    if ($broker) {
        $streams = Get-ChildItem -LiteralPath "$stage/stream" -Recurse -Directory -Filter 'TERO_INCIDENTS'
        if (!$streams) {throw 'JetStream was not used. Build tero-server with --features organization.'}
        'JetStream incident stream OK'
    }
} finally {
    $env:TERO_TEST_DB_PASSWORD = ''
    if ($archive) {
        docker stop --time 5 $archive | Out-Null
        $env:CLICKHOUSE_PASSWORD = ''
    }
    if ($broker -and !$broker.HasExited) {
        Stop-Process -Id $broker.Id
        $broker.WaitForExit()
    }
    if ($running) {
        & "$bin/pg_ctl.exe" -D $db -m fast -w stop
        if ($LASTEXITCODE) {throw 'Could not stop the test database'}
    }
    $resolved = (Resolve-Path -LiteralPath $stage).Path
    if ($resolved -eq $stage -and (Split-Path $resolved -Parent) -eq $root -and
        (Split-Path $resolved -Leaf) -match '^test-platform-[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
