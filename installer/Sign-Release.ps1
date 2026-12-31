#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
 [Parameter(Mandatory,ParameterSetName='Init')][switch]$Initialize,
 [Parameter(Mandatory,ParameterSetName='Sign')][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
 [Parameter(ParameterSetName='Sign')][string]$Directory="$PSScriptRoot/../release"
)
$ErrorActionPreference='Stop'
$name='PulseTaskManager.Release.v1'
$public=Join-Path $PSScriptRoot '../PulseNative/release-public.blob'
$provider=[System.Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
$format=[System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob
if($Initialize){
 if(Test-Path -LiteralPath $public){throw 'The public key is already pinned.'}
 if([System.Security.Cryptography.CngKey]::Exists($name,$provider)){throw 'A signing key already exists. Do not replace it.'}
 $params=[System.Security.Cryptography.CngKeyCreationParameters]::new()
 $params.Provider=$provider
 $params.KeyUsage=[System.Security.Cryptography.CngKeyUsages]::Signing
 $params.ExportPolicy=[System.Security.Cryptography.CngExportPolicies]::None
 $key=[System.Security.Cryptography.CngKey]::Create([System.Security.Cryptography.CngAlgorithm]::ECDsaP256,$name,$params)
 try{[IO.File]::WriteAllBytes($public,$key.Export($format))}finally{$key.Dispose()}
 return
}
. "$PSScriptRoot/Security.ps1"
$file=Join-Path $Directory "Pulse-Task-Manager-$Version-Setup.exe"
$stream=[IO.File]::OpenRead($file)
try{
 $digest=(Get-FileHash -Algorithm SHA256 -InputStream $stream).Hash
 if($Version -ceq '0.7.0' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup070 $Version $digest
 }elseif($Version -ceq '0.7.1' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup071 $Version $digest
 }elseif($Version -ceq '0.7.2' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup072 $Version $digest
 }elseif($Version -ceq '0.7.3' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup073 $Version $digest
 }elseif($Version -ceq '0.7.4' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup074 $Version $digest
 }elseif($Version -ceq '0.8.0' -and (Get-AuthenticodeSignature -LiteralPath $file).Status -eq 'NotSigned'){
  Assert-PulseReviewedSetup080 $Version $digest
 }else{
  Assert-PulseSignature $file
 }
$key=[System.Security.Cryptography.CngKey]::Open($name,$provider)
try{
 if([Convert]::ToHexString($key.Export($format)) -cne [Convert]::ToHexString([IO.File]::ReadAllBytes($public))){throw 'Wrong signing key'}
 $signer=[System.Security.Cryptography.ECDsaCng]::new($key)
 $message=[Text.Encoding]::ASCII.GetBytes("Pulse-Task-Manager-v1"+[char]10+$Version+[char]10+$digest+[char]10)
 $sig=$signer.SignData($message,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)
 if(!$signer.VerifyData($message,$sig,[Security.Cryptography.HashAlgorithmName]::SHA256)){throw 'Verification failed'}
 [IO.File]::WriteAllBytes((Join-Path $Directory 'pulse-update.bin'),[byte[]]($message+$sig))
}finally{if($signer){$signer.Dispose()};$key.Dispose()}
}finally{$stream.Dispose()}
