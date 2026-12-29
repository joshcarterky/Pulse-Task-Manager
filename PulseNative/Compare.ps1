param([int]$Seconds=60,[string]$Candidate='../release/Pulse.exe',[int]$ResumeTestId=0)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory work -Force |Out-Null
$windows=Get-Process Taskmgr -ErrorAction SilentlyContinue|Select-Object -First 1
if(!$windows){$windows=Start-Process "$env:SystemRoot/System32/Taskmgr.exe" -PassThru -WindowStyle Normal}
$envs=@{LOCALAPPDATA=(Join-Path $PSScriptRoot 'work/bench04')}
$exe=(Resolve-Path $Candidate).Path
$before=@(Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($exe)) -ErrorAction SilentlyContinue|ForEach-Object Id)
if($ResumeTestId){$new=Get-Process -Id $ResumeTestId; if($new.Path -ne $exe){throw 'Wrong test program'};$before=@($before|Where-Object {$_ -ne $ResumeTestId -and (Get-Process -Id $_).StartTime -lt $new.StartTime})}else{$new=Start-Process -FilePath $exe -WindowStyle Normal -PassThru -ArgumentList '--check-network' -Environment $envs}
$old=$null
try{
 $watch=[Diagnostics.Stopwatch]::StartNew()
 while($watch.Elapsed.TotalSeconds -lt 900){
  $new.Refresh()
  if($new.HasExited){throw 'New window exited'}
  if($new.MainWindowTitle -like '*verified*'){break}
  if($new.MainWindowTitle -like '*error*'){throw $new.MainWindowTitle}
  Start-Sleep -Milliseconds 500
 }
 $new.Refresh()
 if($new.MainWindowTitle -notlike '*verified*'){throw "No verified rates ($($new.MainWindowTitle))"}
 "Verified rates in UI PID $($new.Id)"
 $helper=@(Get-Process -Name $new.ProcessName|Where-Object {$_.Id -notin $before -and $_.Id -ne $new.Id -and $_.MainWindowHandle -eq [IntPtr]::Zero})
 if($helper.Count -ne 1){throw "Expected one meter on this host. Got $($helper.Count)"}
 $old=Start-Process -FilePath (Resolve-Path ../release/rollback-v03/Pulse.exe).Path -WindowStyle Normal -PassThru -Environment $envs
 $targets=@{Overview=$new;Meter=$helper[0];Previous=$old;Windows=$windows}
 Start-Sleep -Seconds 10
 $clock=[Diagnostics.Stopwatch]::StartNew()
 $samples=foreach($i in 0..$Seconds){
  foreach($key in $targets.Keys){
   $p=$targets[$key];$p.Refresh()
   if($null -eq $p.CPU -or $p.WorkingSet64 -le 0){throw "Process unavailable $key"}
   [pscustomobject]@{App=$key;PID=$p.Id;Time=$clock.Elapsed.TotalSeconds;CPU=$p.CPU;MiB=$p.WorkingSet64/1MB;Private=$p.PrivateMemorySize64/1MB;LogicalProcessors=[Environment]::ProcessorCount}
  }
  if($i -lt $Seconds){Start-Sleep -Milliseconds 1000}
 }
 $samples|Export-Csv work/v04-measurements.csv -NoTypeInformation
 foreach($p in @($new,$old,$windows)){if(!$p.Responding){throw "Unresponsive window $($p.Id)"}}
 python Summarize.py
}finally{
 foreach($p in @($new,$old)){if($p -and !$p.HasExited){$null=$p.CloseMainWindow()}}
}
Start-Sleep -Seconds 3
if(Get-Process -Id $helper[0].Id -ErrorAction SilentlyContinue){throw 'Helper did not exit'}
'Helper exited'
