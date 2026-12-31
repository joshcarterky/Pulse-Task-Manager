#requires -Version 7.4
# Run interactively with an unlocked desktop. Uses a disposable app directory.
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$version=([regex]::Match((Get-Content "$PSScriptRoot/Pulse.iss" -Raw),'#define Version "([0-9.]+)"')).Groups[1].Value
$setup=(Resolve-Path "$PSScriptRoot/../release/Pulse-Task-Manager-$version-Setup.exe").Path
$work=(New-Item -ItemType Directory -Force "$PSScriptRoot/../PulseNative/work").FullName
$root=New-Item -ItemType Directory (Join-Path $work ([guid]::NewGuid().ToString('N')))
$dir=Join-Path $root 'app'
$settings=New-Item -ItemType Directory -Force "$root/profile/Desktop Foundry/Pulse Native"
Set-Content "$settings/settings.txt" '1 0 0 0 0 1'
$envForTest=@{LOCALAPPDATA="$root/profile"}
$argsForTest="/SUPPRESSMSGBOXES /NORESTART /PULSETEST=1 /DIR=""$dir"""
$app=$null
try {
    $first=Start-Process $setup -ArgumentList "/VERYSILENT $argsForTest" -Environment $envForTest -PassThru -Wait
    if($first.ExitCode -ne 0){throw 'Test setup failed'}
    $update=Start-Process $setup -ArgumentList "/SILENT /PULSEUPDATE=1 $argsForTest" -Environment $envForTest -PassThru
    # Mirror the activation hand-off in updates.rs for this setup process only.
    if(-not ('PulseTest.PulseSetupFocus' -as [type])){
        Add-Type -Name PulseSetupFocus -Namespace PulseTest -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool AllowSetForegroundWindow(uint pid);'
    }
    $allowed=[PulseTest.PulseSetupFocus]::AllowSetForegroundWindow($update.Id)
    if(!$allowed){Write-Warning "Windows declined activation permission from the test host."}
    if(!$update.WaitForExit(30000) -or $update.ExitCode -ne 0){throw 'Test update failed'}
    $deadline=[datetime]::UtcNow.AddSeconds(10)
    do {
        Start-Sleep -Milliseconds 200
        $app=Get-Process -Name Pulse -ErrorAction SilentlyContinue | Where-Object Path -eq "$dir\Pulse.exe"
        if(@($app).Count -gt 1){throw 'Multiple app instances after update'}
    } until($app.MainWindowHandle -or [datetime]::UtcNow -gt $deadline)
    if(!$app.MainWindowHandle -or !$app.Responding){throw 'Update did not reopen Pulse'}
    $process=Get-CimInstance Win32_Process -Filter "ProcessId=$($app.Id)"
    if($process.CommandLine -notmatch '\s--after-update\s*$'){throw 'Missing update activation argument'}
    if((Get-FileHash "$dir/Pulse.exe").Hash -ne (Get-FileHash "$PSScriptRoot/../release/Pulse.exe").Hash){throw 'Unexpected executable'}
    $previous=$env:PULSE_FOREGROUND_TEST_PID
    Push-Location "$PSScriptRoot/../PulseNative"
    try {
        $env:PULSE_FOREGROUND_TEST_PID=$app.Id
        cargo test --release --locked --bin pulse_native -- --exact tests::update_foreground --ignored | Tee-Object -Variable result
        if(!($result -match 'test tests::update_foreground ... ok')){throw 'Foreground test did not run'}
    } finally { Pop-Location; $env:PULSE_FOREGROUND_TEST_PID=$previous }
    $second=Start-Process "$dir/Pulse.exe" -ArgumentList '--pulse-desktop' -Environment $envForTest -PassThru
    if(!$second.WaitForExit(5000) -or $second.ExitCode -ne 0 -or $app.HasExited){
        if(!$second.HasExited){$null=$second.CloseMainWindow()}
        throw 'Desktop menu failed to reuse the existing Pulse window'
    }
    'Desktop menu activation reused the installed window'

} finally {
    if($app -and $app.Path -eq "$dir\Pulse.exe"){
        $null=$app.CloseMainWindow()
        if(!$app.WaitForExit(5000)){throw 'Test app still running'}
    }
    if(Test-Path "$dir/unins000.exe"){
        $remove=Start-Process "$dir/unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Environment $envForTest -PassThru -Wait
        if($remove.ExitCode -or (Test-Path "$dir/Pulse.exe")){throw 'Test uninstall failed'}
    }
}
