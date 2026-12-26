# Run in a separate PowerShell process after build.ps1.
$ErrorActionPreference='Stop'
if (Get-Process webdav-agent,webdav-ui -ErrorAction SilentlyContinue) {throw 'Close Drive 3 before this isolated test'}
$version=(Get-Content "$PSScriptRoot/../package.json" -Raw | ConvertFrom-Json).version
$dir=Join-Path ([IO.Path]::GetTempPath()) "WebDAVDrive-$version-$([guid]::NewGuid())"
Expand-Archive "$PSScriptRoot/../release/WebDAVDrive-$version-x64.zip" $dir
$agent=Join-Path $dir webdav-agent.exe
$ui=Join-Path $dir webdav-ui.exe
foreach ($name in 'webdav-agent.exe','webdav-ui.exe') {
    if ((Get-FileHash "$dir/$name").Hash -ne (Get-FileHash "$PSScriptRoot/../target/release/$name").Hash) {throw "ZIP mismatch $name"}
}
$env:LOCALAPPDATA="$dir\local"
$env:WEBVIEW2_USER_DATA_FOLDER="$dir\view"
New-Item -ItemType Directory $env:LOCALAPPDATA | Out-Null
function Wait-DriveWindow {
    for ($i=0;$i -lt 80;$i++) {
        Start-Sleep -Milliseconds 150
        $window=Get-Process webdav-ui -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ui -and $_.MainWindowHandle }
        if ($window) {return $window}
    }
    throw 'UI did not open'
}
function Stop-DriveTest {
    $helper=Start-Process -FilePath $agent -ArgumentList '--shutdown-installed' -WindowStyle Hidden -PassThru -Wait
    if ($helper.ExitCode) {throw 'Shutdown failed'}
}
$process=Start-Process -FilePath $agent -WindowStyle Hidden -PassThru
try {
    $window=Wait-DriveWindow
    Start-Sleep -Seconds 2
    if (!$window.CloseMainWindow() -or !$window.WaitForExit(6000)) {throw 'UI did not exit'}
    Start-Sleep -Milliseconds 500
    $process.Refresh()
    if ($process.HasExited) {throw 'Agent stopped unexpectedly'}
    Write-Output "PASS close to tray, agent private bytes $($process.PrivateMemorySize64)"
    Start-Process -FilePath $ui -WindowStyle Hidden -Wait
    $second=Wait-DriveWindow
    Write-Output "Reopened UI $($second.Id) $($second.MainWindowTitle)"
    if ($second.Id -eq $window.Id) {throw 'UI did not restart'}
    Start-Sleep -Seconds 2
    Stop-DriveTest
    if (!$process.WaitForExit(2000) -or !$second.WaitForExit(2000)) {throw 'Agent or UI still running'}
    Write-Output 'PASS reopen via UI shortcut, shutdown with window open'
} finally {
    if (!$process.HasExited) {
        Write-Output "Test agent $($process.Id) still running"
    }
    Write-Output "Test folder $dir"
}
