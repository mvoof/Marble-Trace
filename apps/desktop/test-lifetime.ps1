$ErrorActionPreference = 'Stop'
$start = [System.Diagnostics.ProcessStartInfo]::new()
$start.FileName = (Resolve-Path "$PSScriptRoot/../../src-tauri/target/debug/mt-desktop.exe").Path
$start.Arguments = '0 default live'
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true

$desktop = [System.Diagnostics.Process]::Start($start)
try {
    if ($desktop.WaitForExit(18000)) {
        throw "HUD exited before the quit command (code $($desktop.ExitCode))"
    }

    $desktop.StandardInput.WriteLine('q')
    if (!$desktop.WaitForExit(5000)) {
        throw 'HUD did not exit after q'
    }
    if ($desktop.ExitCode -ne 0) {
        throw "HUD failed with code $($desktop.ExitCode)"
    }
} finally {
    if (!$desktop.HasExited) {
        $desktop.Kill()
        $desktop.WaitForExit()
    }
    $desktop.Dispose()
}
