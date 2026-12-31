#requires -Version 7.4
# Release checks run on the build PC only. No telemetry or scanning in the app.
function Assert-PulseAdvisories($Reply,$Queries){
 if($Reply -isnot [Collections.IDictionary] -or $Reply.results -isnot [array] -or !$Queries.Count -or $Reply.results.Count -ne $Queries.Count -or $Reply.Keys.Count -ne 1){throw 'Incomplete OSV response'}
 for($i=0;$i -lt $Queries.Count;$i++){
  $row=$Reply.results[$i]
  if($row -isnot [Collections.IDictionary]){throw 'Missing OSV result'}
  if($row.Count -and !($row.Count -eq 1 -and $row.vulns -is [array] -and $row.vulns.Count -eq 0)){
   throw "Advisory or unexpected response for $($Queries[$i].package.name) $($Queries[$i].version) $($row.vulns.id -join ',')"
  }
 }
}
function Test-PulseDependencies {
 $graph=cargo metadata --locked --format-version 1 | ConvertFrom-Json -AsHashtable
 if($LASTEXITCODE -or !$graph.resolve.root){throw 'Cannot enumerate locked dependencies'}
 $queries=@(foreach($pkg in $graph.packages){
   if($pkg.id -eq $graph.resolve.root){continue}
   if($pkg.source -cne 'registry+https://github.com/rust-lang/crates.io-index'){throw 'Unreviewed dependency source'}
   @{package=@{ecosystem='crates.io';name=$pkg.name};version=$pkg.version}
 })
 if(!$queries.Count){throw 'Empty dependency list'}
 $body=@{queries=$queries}|ConvertTo-Json -Depth 6 -Compress
 $reply=Invoke-WebRequest -Uri https://api.osv.dev/v1/querybatch -MaximumRedirection 0 -TimeoutSec 30 -ContentType application/json -Method Post -Body $body
 if($reply.StatusCode -ne 200){throw 'Advisory service unavailable'}
 Assert-PulseAdvisories ($reply.Content|ConvertFrom-Json -AsHashtable) $queries
 Write-Host "OSV checked $($queries.Count) locked public crate versions"
}
function Test-PulseSource {
 $paths=git ls-files --full-name -- ':/'
 if($LASTEXITCODE -or !$paths -or ($paths -match '(?i)(^|/)(\.env($|\.)|.*\.(key|pem|pfx|p12|dmp|etl|evtx)$)')){throw 'Check tracked files for sensitive content'}
 $pattern='-----BEGIN ([A-Z0-9 ]+ )?PRIVATE KEY-----|github_pat_[A-Za-z0-9_]{30,}|gh[pousr]_[A-Za-z0-9]{30,}|AKIA[0-9A-Z]{16}'
 $PSNativeCommandUseErrorActionPreference=$false
 $null=git -C .. grep -IlE -e $pattern -- .
 if($LASTEXITCODE -ne 1){throw 'Potential tracked credential or source scan failure'}
 $PSNativeCommandUseErrorActionPreference=$true
 $tests=cargo test --locked --release -- --list
 if($LASTEXITCODE){throw 'Test discovery failed'}
 foreach($test in 'inspector::local_file_only','inspector::windows_publisher','insights::tests::growth_requires_sustained_samples','insights::tests::memory_jump_and_transfer_peaks','insights::tests::bounded_history_survives_exit_without_pid_aliasing','integration::tests::desktop_round_trip','integration::tests::preserve_foreign_entry','shortcut::tests::exact_shortcut','shortcut::tests::escape_only_once','shortcut::tests::isolated_startup_round_trip','draw::pulse_brand_sizes','archive::private_session_round_trip','updates::tests::reject_tampering','meter::counts_only','tests::monitor_only_limits_actions','tests::close_guard','network::byte_accounting','network::local_transfer','tests::elevated_integration','updates::tests::signed_artifact'){
  if("$test"+': test' -notin $tests){throw "Missing mandatory test $test"}
 }
}
function Assert-PulseReview($Pull,$Reviews,$Commit){
 if(!$Pull.merged_at -or $Pull.merge_commit_sha -cne $Commit -or $Pull.base.ref -cne 'main' -or !$Pull.head.sha -or !$Pull.user.login){throw 'No matching merged review'}
 $decisions=@{}
 foreach($r in $Reviews){
  if($r.user.login -and $r.user.login -ne $Pull.user.login -and $r.state -in 'APPROVED','CHANGES_REQUESTED','DISMISSED'){
   $decisions[$r.user.login]=$r
  }
 }
 if($decisions.Values|Where-Object {$_.state -eq 'CHANGES_REQUESTED'}){throw 'Unresolved change request'}
 if(!($decisions.Values|Where-Object {$_.state -eq 'APPROVED' -and $_.commit_id -ceq $Pull.head.sha -and $_.author_association -in 'MEMBER','OWNER','COLLABORATOR' -and $_.user.type -eq 'User' -and $_.submitted_at -and [datetimeoffset]$_.submitted_at -le [datetimeoffset]$Pull.merged_at})){throw 'Independent approval required on the final PR revision'}
}
function Test-PulseReview($Repo,$Commit){
 $pulls=gh api "repos/$Repo/commits/$Commit/pulls" | ConvertFrom-Json
 $pull=@($pulls|Where-Object {$_.merge_commit_sha -ceq $Commit -and $_.base.ref -ceq 'main'})
 if($pull.Count -ne 1){throw 'A single reviewed pull request must match the release commit'}
 $reviews=gh api "repos/$Repo/pulls/$($pull[0].number)/reviews?per_page=100" | ConvertFrom-Json
 if($reviews.Count -ge 100){throw 'Review history may be incomplete'}
 Assert-PulseReview $pull[0] $reviews $Commit
}
function Get-PulseSigner {
 if($env:PULSE_SIGNING_THUMBPRINT -notmatch '^[A-Fa-f0-9]{40}$'){throw 'Set PULSE_SIGNING_THUMBPRINT for the Windows signing certificate'}
 $cert=Get-ChildItem Cert:/CurrentUser/My -CodeSigningCert | Where-Object {$_.Thumbprint -eq $env:PULSE_SIGNING_THUMBPRINT -and $_.NotBefore -lt (Get-Date) -and $_.NotAfter -gt (Get-Date) -and $_.HasPrivateKey}
 if(!$cert){throw 'No matching current Windows code-signing certificate'}
 $tool=Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/signtool.exe"|Sort-Object FullName -Descending|Select-Object -First 1
 if(!$tool -or (Get-AuthenticodeSignature $tool.FullName).Status -ne 'Valid'){throw 'Trusted Windows SDK SignTool required'}
 $tool.FullName
}
function Protect-PulseFile($Tool,$Path){
 & $Tool sign /sha1 $env:PULSE_SIGNING_THUMBPRINT /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $Path
 if($LASTEXITCODE){throw 'Authenticode signing failed'}
 & $Tool verify /pa /tw $Path
 if($LASTEXITCODE){throw 'Authenticode verification failed'}
 Assert-PulseSignature $Path
}
function Assert-PulseSignature($Path){
 $sig=Get-AuthenticodeSignature -LiteralPath $Path
 if($sig.Status -ne 'Valid' -or !$sig.TimeStamperCertificate -or $sig.SignerCertificate.Thumbprint -ne $env:PULSE_SIGNING_THUMBPRINT){throw 'Unexpected signer or timestamp'}
}

function Test-PulseAdminIntegration {
 $metadata=cargo test --locked --release --bin pulse_native --no-run --message-format=json
 $tests=@($metadata|ForEach-Object {$_|ConvertFrom-Json}|Where-Object {$_.target.name -eq 'pulse_native' -and $_.profile.test -and $_.executable})
 if($tests.Count -ne 1){throw 'Expected one test executable'}
 # Both tests own the same per-process ETW session name.
 $p=Start-Process -FilePath $tests[0].executable -Verb RunAs -ArgumentList '--exact tests::elevated_integration network::local_transfer --ignored --test-threads=1' -Wait -PassThru -WindowStyle Hidden -ErrorAction Stop
 if($p.ExitCode -ne 0){throw 'Elevated network and startup integration failed'}
}

# The maintainer approved exactly one installer for update-manifest signing
# without a Windows publisher certificate. Rebuilds must use the normal policy.
function Assert-PulseReviewedSetup070($Version,$Digest){
 if($Version -cne '0.7.0' -or $Digest -cne '280745A28E1B3FCA4FF908001816FAB9E45BD76FD1EF883F580199DAE0662F81'){
  throw 'Installer does not match the reviewed 0.7.0 build'
 }
}

function Assert-PulseReviewedSetup071($Version,$Digest){
 if($Version -cne '0.7.1' -or $Digest -cne '68847159AF51DDDEB2083A806B55592EE40B1559C89EF06AB9F9043D35DC74C0'){
  throw 'Installer does not match the reviewed 0.7.1 build'
 }
}

function Assert-PulseReviewedSetup072($Version,$Digest){
 if($Version -cne '0.7.2' -or $Digest -cne '09C5820AB4E1A1466D215D9038143EC5E05D1F5B60B953BDAAF5F46DC2E9A63D'){
  throw 'Installer does not match the reviewed 0.7.2 build'
 }
}

function Assert-PulseReviewedSetup073($Version,$Digest){
 if($Version -cne '0.7.3' -or $Digest -cne 'CD8AACFB876EF232E84B79DC9F9245A747707BE2D637C9771B770CEF50756DB5'){
  throw 'Installer does not match the reviewed 0.7.3 build'
 }
}

function Assert-PulseReviewedSetup074($Version,$Digest){
 if($Version -cne '0.7.4' -or $Digest -cne 'F8FE14C89ABD180A1D80DCBD26CE09F59A6716414F41F69319D06F24B8E52AF6'){
  throw 'Installer does not match the reviewed 0.7.4 build'
 }
}

function Assert-PulseReviewedSetup080($Version,$Digest){
 if($Version -cne '0.8.0' -or $Digest -cne '9AEC72B40E2BF86C5958ADBB4385F8649DFA52B6DE1C91E9D911227F21C940BA'){
  throw 'Installer does not match the reviewed 0.8.0 build'
 }
}
