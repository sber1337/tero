param([string]$Binary = "target/release/Tero.exe", [int]$Seconds = 12, [switch]$WithAI)
$ErrorActionPreference = 'Stop'
if (!$env:TERO_TEST_PORTS) {throw 'Use python tests/loopback.py pwsh -File tests/memory.ps1'}
foreach ($tabs in 0,5) {
    $env:TERO_TEST_TABS = "$tabs"
    $arguments = @('--demo','--bench-loopback')
    if ($WithAI) { $arguments += '--bench-ai' }
    $process = Start-Process -FilePath $Binary -ArgumentList $arguments -WindowStyle Hidden -PassThru
    try {
        $marker = Join-Path $env:TEMP "tero-bench-$($process.Id).ready"
        for ($i=0; $i -lt 100 -and !(Test-Path -LiteralPath $marker); $i++) {
            Start-Sleep -Milliseconds 250
            if ($process.HasExited) {throw 'Tero exited early'}
        }
        if (!(Test-Path -LiteralPath $marker)) {throw 'Session startup failed'}
        Start-Sleep -Seconds $Seconds
        $samples = foreach ($i in 1..5) {
            $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
            if (!$perf) { throw 'Private working set unavailable' }
            $perf.WorkingSetPrivate
            Start-Sleep -Milliseconds 1000
        }
        $median = ($samples | Sort-Object)[2] / 1MB
        "20 hosts, $tabs live PTYs, private working set median: $([math]::Round($median,2)) MiB"
        if ($median -gt $(if ($tabs) {120} else {60})) {throw 'Memory budget exceeded'}
    } finally {
        if (!$process.HasExited) {Stop-Process -Id $process.Id}
        if (Test-Path -LiteralPath $marker) {Remove-Item -LiteralPath $marker}
    }
}
