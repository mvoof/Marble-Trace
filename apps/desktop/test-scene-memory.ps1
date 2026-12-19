# Windows release smoke test for retained DirectX atlas tiles in the five-widget demo.
$ErrorActionPreference = 'Stop'
$start = [System.Diagnostics.ProcessStartInfo]::new()
$start.FileName = (Resolve-Path "$PSScriptRoot/../../src-tauri/target/release/mt-desktop.exe").Path
$start.Arguments = '0 scene live'
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true

$desktop = [System.Diagnostics.Process]::Start($start)
try {
    $desktop.BeginOutputReadLine()
    $samples = foreach ($cycle in 1..6) {
        if ($desktop.WaitForExit(4000)) {
            throw "HUD exited before cycle $cycle"
        }
        $desktop.Refresh()
        [math]::Round($desktop.PrivateMemorySize64 / 1MB, 1)
    }
    Write-Output "Private MiB at four-second intervals: $samples"
    # The failing build gained 683 MiB over five loops at 96 DPI.
    if ($samples[-1] - $samples[0] -gt 300) {
        throw 'Private memory grew by more than 300 MiB over five loops'
    }
    $desktop.StandardInput.WriteLine('q')
    if (!$desktop.WaitForExit(5000) -or $desktop.ExitCode -ne 0) {
        throw 'HUD did not exit cleanly'
    }
} finally {
    if (!$desktop.HasExited) {
        $desktop.Kill()
        $desktop.WaitForExit()
    }
    $desktop.Dispose()
}
