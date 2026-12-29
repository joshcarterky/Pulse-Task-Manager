param([string]$Exe)
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot ("work/launch-"+[Guid]::NewGuid())
$cfg=New-Item -ItemType Directory -Force "$dir/Desktop Foundry/Pulse Native"
Set-Content "$cfg/settings.txt" '1 0 0 1 0'
foreach($run in 1..3){
 $timer=[Diagnostics.Stopwatch]::StartNew()
 $p=Start-Process $Exe -PassThru -WindowStyle Normal -ArgumentList '--no-network' -Environment @{LOCALAPPDATA=$dir}
 try{
 do{$p.Refresh();if($p.HasExited -or $timer.Elapsed.TotalSeconds -gt 15){throw 'No main window'};if($p.MainWindowHandle -ne [intptr]::Zero){break};Start-Sleep -Milliseconds 10}while($true)
 "Window $($timer.ElapsedMilliseconds) ms"
 if($run -lt 3){Start-Sleep -Milliseconds 1200;continue}
 Start-Sleep -Seconds 8
 $p.Refresh();$c=$p.CPU;$timer.Restart()
 $ws=foreach($i in 1..30){Start-Sleep -Milliseconds 1000;$p.Refresh();$p.WorkingSet64/1MB}
 "CPU $((100*($p.CPU-$c)/$timer.Elapsed.TotalSeconds/[Environment]::ProcessorCount))% WS $(($ws|Measure-Object -Average).Average)"
 }finally{if(!$p.HasExited){$null=$p.CloseMainWindow();$null=$p.WaitForExit(4000)}}
}
