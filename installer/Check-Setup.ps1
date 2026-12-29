$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$version=([regex]::Match((Get-Content ./Pulse.iss -Raw),'#define Version "([0-9.]+)"')).Groups[1].Value
$setup=(Resolve-Path "../release/Pulse-Task-Manager-$version-Setup.exe").Path
$work=(New-Item -ItemType Directory -Force ../PulseNative/work).FullName
$dir=Join-Path $work ("test-install-"+[guid]::NewGuid().ToString('N'))
if(Test-Path -LiteralPath $dir){throw 'Test path already exists'}
$expected=(Get-FileHash ../release/Pulse.exe).Hash
$meterHash=(Get-FileHash ../release/pulse_meter.exe).Hash
foreach($phase in 'Install','Reinstall'){
    $p=Start-Process -FilePath $setup -WindowStyle Hidden -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /PULSETEST=1 /TASKS=desktopicon /DIR=""$dir""" -Wait -PassThru
    if((Get-FileHash "$dir/pulse_meter.exe").Hash -ne $meterHash -or $p.ExitCode -ne 0 -or (Get-FileHash "$dir/Pulse.exe").Hash -ne $expected){throw "$phase failed with exit code $($p.ExitCode)"}
    if((Get-FileHash "$dir/Pulse.ico").Hash -ne (Get-FileHash ../assets/Pulse.ico).Hash){throw 'Icon mismatch'}
    $shell=New-Object -ComObject WScript.Shell
    foreach($name in 'Start test','Desktop test'){
        $link=$shell.CreateShortcut("$dir\$name.lnk")
        if($link.TargetPath -ne "$dir\Pulse.exe" -or ($link.IconLocation -replace ',\s*0$','') -ne "$dir\Pulse.ico"){throw "Invalid $name shortcut $($link.IconLocation)"}
    }
    "$phase verified $expected"
}
$p=Start-Process -FilePath "$dir/Pulse.exe" -ArgumentList '--smoke' -WorkingDirectory $dir -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode -ne 0){throw "Smoke test failed $($p.ExitCode)"}
'Installed smoke check passed'
if((Resolve-Path -LiteralPath $dir).Path -ne $dir -or (Split-Path $dir) -ne $work){throw 'Unexpected directory'}
$p=Start-Process -FilePath "$dir/unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode -ne 0 -or (Test-Path -LiteralPath "$dir/pulse_meter.exe") -or (Test-Path -LiteralPath "$dir/Pulse.exe")){throw 'Test uninstall failed'}
'Test uninstall passed'
