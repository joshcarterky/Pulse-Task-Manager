#Requires -RunAsAdministrator
[CmdletBinding(DefaultParameterSetName='Install')]
param(
 [Parameter(Mandatory,ParameterSetName='Install')][string]$Binary,
 [Parameter(Mandatory,ParameterSetName='Install')][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ExpectedHash,
 [Parameter(Mandatory,ParameterSetName='Install')][ValidatePattern('^S-1-5-21-\d+-\d+-\d+-\d+$')][string]$Reader,
 [Parameter(Mandatory,ParameterSetName='Remove')][switch]$Remove
)
$ErrorActionPreference='Stop'
$dir=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Pulse Network'
$exe=Join-Path $dir 'pulse_meter.exe'
function Invoke-PulseSc {
 & "$env:SystemRoot/System32/sc.exe" @args
 if($LASTEXITCODE){throw "Service configuration failed ($LASTEXITCODE)"}
}
if($Remove){
 $svc=Get-CimInstance Win32_Service -Filter "Name='PulseNetwork'"
 if(!$svc -or !$svc.PathName.StartsWith('"'+$exe+'" S-1-5-21-') -or ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unexpected service path'}
 Stop-Service PulseNetwork
 Invoke-PulseSc delete PulseNetwork
 Remove-Item -LiteralPath $exe
 [IO.Directory]::Delete($dir)
 return
}
if($Reader -ne [Security.Principal.WindowsIdentity]::GetCurrent().User.Value){throw 'Run setup as the intended reader'}
if((Test-Path -LiteralPath $dir) -or (Get-Service PulseNetwork -ErrorAction SilentlyContinue)){throw 'Existing installation. Remove the previous service first.'}
$null=New-Item -ItemType Directory -Path $dir
$created=$false
try{
 [IO.File]::Copy($Binary,$exe,$false)
 if((Get-FileHash -LiteralPath $exe).Hash -ne $ExpectedHash){throw 'Service hash mismatch'}
 $image='"'+$exe+'" '+$Reader
 if($PSVersionTable.PSVersion.Major -lt 7){$image=$image.Replace('"','\"')}
 Invoke-PulseSc create PulseNetwork binPath= $image start= demand obj= 'NT AUTHORITY\LocalService' DisplayName= 'Pulse network counters'
 $created=$true
 Invoke-PulseSc privs PulseNetwork SeChangeNotifyPrivilege
 Invoke-PulseSc sdset PulseNetwork "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;LCRP;;;$Reader)"
 $svc=Get-CimInstance Win32_Service -Filter "Name='PulseNetwork'"
 if($svc.PathName -ne ('"'+$exe+'" '+$Reader) -or $svc.StartMode -ne 'Manual' -or $svc.StartName -ne 'NT AUTHORITY\LocalService'){throw 'Unexpected service configuration'}
}catch{
 if($created){Invoke-PulseSc delete PulseNetwork}
 if(Test-Path -LiteralPath $exe){Remove-Item -LiteralPath $exe}
 [IO.Directory]::Delete($dir)
 throw
}
