#requires -Version 7.4
param([Parameter(Mandatory)][string]$Candidate,[ValidateRange(10,3600)][int]$Seconds=60,[ValidateRange(1,10)][int]$Runs=2)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path $Candidate).Path
$name=[IO.Path]::GetFileNameWithoutExtension($exe)
$dir=Join-Path $PSScriptRoot ("work/compare-"+[Guid]::NewGuid())
$cfg=New-Item -ItemType Directory -Force "$dir/Desktop Foundry/Pulse Native"
Set-Content "$cfg/settings.txt" '1 0 0 1 0'
"Benchmark directory $dir"
$windows=Get-Process Taskmgr -ErrorAction SilentlyContinue|Select-Object -First 1
$timer=[Diagnostics.Stopwatch]::StartNew()
if($windows -and $windows.MainWindowHandle -eq [intptr]::Zero){throw 'Restore the Task Manager window before benchmarking.'}
if(!$windows){
 $null=Start-Process "$env:SystemRoot/System32/Taskmgr.exe" -PassThru -WindowStyle Normal
 do{
 $windows=Get-Process Taskmgr -ErrorAction SilentlyContinue|Where-Object {$_.MainWindowHandle -ne [intptr]::Zero}|Select-Object -First 1
 if($timer.Elapsed.TotalSeconds -gt 45){throw 'No Task Manager window'}
 }until($windows)
 "Task Manager window detected $($timer.ElapsedMilliseconds) ms"
}
$windows|Format-Table Id,MainWindowTitle,CPU,WS
$before=@(Get-Process -Name $name -ErrorAction SilentlyContinue|ForEach-Object Id)
$timer.Restart()
$app=Start-Process $exe -PassThru -WindowStyle Normal -ArgumentList '--check-network' -Environment @{LOCALAPPDATA=$dir}
try{
 $seen=$false
 do{
 $app.Refresh()
 if(!$seen -and $app.MainWindowHandle -ne [intptr]::Zero){
   $launchMs=$timer.ElapsedMilliseconds
   $seen=$true
   "Pulse first window detected in $launchMs ms"
  }
 if($app.HasExited -or $timer.Elapsed.TotalSeconds -gt 300 -or $app.MainWindowTitle -like '*error*'){throw "Network check failed $($app.MainWindowTitle)"}
 if($seen){Start-Sleep -Milliseconds 250}else{Start-Sleep -Milliseconds 10}
 }until($app.MainWindowTitle -like '*verified*')
 if(!$seen -or $launchMs -gt 500){throw 'Pulse failed the 500 ms first-window limit.'}
 $meter=@(Get-Process -Name $name|Where-Object {$_.Id -notin $before -and $_.Id -ne $app.Id -and $_.MainWindowHandle -eq [intptr]::Zero})
 if($meter.Count -ne 1){throw 'Expected one separate helper'}
 "Verified traffic. Measuring UI $($app.Id) plus helper $($meter[0].Id) against Windows $($windows.Id)"
 Start-Sleep -Seconds 10
 $clock=[Diagnostics.Stopwatch]::StartNew()
 $data=[Collections.Generic.List[object]]::new()
 $passes=$true
 for($i=0;$i -le $Seconds*$Runs;$i++){
  $t=$clock.Elapsed.TotalSeconds
  foreach($p in @($app,$meter[0],$windows)){
   $p.Refresh()
   if($p.HasExited -or $null -eq $p.CPU -or $p.WorkingSet64 -le 0 -or $p.PrivateMemorySize64 -le 0){throw "Missing process $($p.Id)"}
   $data.Add([pscustomobject]@{Sample=$i;Seconds=$t;Name=$p.ProcessName;Id=$p.Id;Cpu=$p.CPU;Ram=$p.WorkingSet64/1MB;Private=$p.PrivateMemorySize64/1MB})
  }
  if($i%$Seconds -eq 0 -and $i -gt 0){
   $data|Export-Csv "$dir/samples.csv" -NoTypeInformation
   foreach($key in @($name,'Taskmgr')){
    $rows=@($data|Where-Object {$_.Name -eq $key -and ($_.Sample -ge ($i-$Seconds)) -and ($_.Sample -le $i)})
    $n=if($key -eq $name){2}else{1}
    $delta=($rows[-$n..-1].Cpu|Measure-Object -Sum).Sum-($rows[0..($n-1)].Cpu|Measure-Object -Sum).Sum
    if($rows.Count -ne ($Seconds+1)*$n -or $delta -le 0){throw "Missing samples or inactive monitor: $key"}
    $cpu=100*$delta/($rows[-1].Seconds-$rows[0].Seconds)/[Environment]::ProcessorCount
    $ws=($rows.Ram|Measure-Object -Average).Average*$n
    $pm=($rows.Private|Measure-Object -Average).Average*$n
    if($key -eq $name){$candidateCpu=$cpu;$candidateWs=$ws;$candidatePrivate=$pm}
    elseif($candidateCpu -ge $cpu -or $candidateWs -ge $ws -or $candidatePrivate -ge $pm){$passes=$false}
    '{0}s {1} CPU {2:F4}% WS {3:F2} MiB Private {4:F2} MiB' -f $i,$key,$cpu,$ws,$pm
   }
   if(!$app.Responding -or !$windows.Responding -or $app.MainWindowTitle -notlike '*verified*'){throw "Window unresponsive"}
  }
  if($i -lt $Seconds*$Runs){Start-Sleep -Milliseconds ([Math]::Max(0,1000*($i+1)-$clock.ElapsedMilliseconds))}
 }
}finally{
 if(!$app.HasExited){
  $null=$app.CloseMainWindow()
  if(!$app.WaitForExit(5000)){throw 'Benchmark window did not exit.'}
 }
}
Start-Sleep 2
if(Get-Process -Id $meter[0].Id -ErrorAction SilentlyContinue){throw 'Helper still active'}
'Helper exited'
if(!$passes){throw 'Pulse did not use less CPU, working set and private commit in every interval. Check samples.csv.'}
'Pulse used less CPU, working set and private commit in every interval.'
