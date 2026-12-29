#requires -Version 7.4
[CmdletBinding()]
param([switch]$Publish)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
. "$PSScriptRoot/Security.ps1"
$repo='joshcarterky/Pulse-Task-Manager'
$savedFlags=$env:CARGO_ENCODED_RUSTFLAGS
$remap="--remap-path-prefix=$env:USERPROFILE=/profile"
$env:CARGO_ENCODED_RUSTFLAGS=if($savedFlags){$savedFlags+[char]31+$remap}else{$remap}
Push-Location "$PSScriptRoot/../PulseNative"
try {
    if($Publish){
        if((git branch --show-current) -ne 'main' -or (git status --porcelain)){throw 'Commit and review the release on a clean main branch first.'}
        $tool=Get-PulseSigner
        $commit=git rev-parse HEAD
        Test-PulseReview $repo $commit
        $remote=gh api "repos/$repo/commits/main" --jq .sha
        if($remote -ne $commit){throw 'Push the reviewed commit to main before publishing.'}
    }
    $version=(cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
    if($version -notmatch '^\d+\.\d+\.\d+$' -or (Get-Content ../installer/Pulse.iss -First 1) -ne "#define Version ""$version"""){throw 'Cargo and installer versions must match.'}
    & "$PSScriptRoot/Test-Security.ps1"
    Test-PulseDependencies
    Test-PulseSource
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked --release
    if($Publish){Test-PulseAdminIntegration}
    cargo build --locked --release
    $app=(Resolve-Path target/release/pulse_native.exe).Path
    $service=(Resolve-Path target/release/pulse_meter.exe).Path
    $serviceHash=(Get-FileHash $service).Hash
    $smoke=Start-Process -FilePath $app -ArgumentList '--smoke' -PassThru -Wait -WindowStyle Hidden
    if($smoke.ExitCode){throw 'Smoke test failed'}
    $dest=(New-Item -ItemType Directory -Force ../release).FullName
    $testedHash=(Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash
    if($Publish){
        & "$PSScriptRoot/../PulseNative/Measure-Pulse.ps1" -Candidate $app -Seconds 60 -Runs 2 -RequireService
    }
    Copy-Item $app "$dest/Pulse.exe"
    if((Get-FileHash "$dest/Pulse.exe").Hash -ne $testedHash){throw 'Executable changed during verification.'}
    Copy-Item $service "$dest/pulse_meter.exe"
    if((Get-FileHash "$dest/pulse_meter.exe").Hash -ne $serviceHash){throw 'Service changed during verification'}
    if($Publish){
        Protect-PulseFile $tool "$dest/Pulse.exe"
        Protect-PulseFile $tool "$dest/pulse_meter.exe"
    }
    $testedHash=(Get-FileHash "$dest/Pulse.exe").Hash
    $serviceHash=(Get-FileHash "$dest/pulse_meter.exe").Hash
    $compiler=@("$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe","${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe")|Where-Object {Test-Path $_}|Select-Object -First 1
    if(!$compiler){throw 'Install Inno Setup 6 first.'}
    & $compiler "$PSScriptRoot/Pulse.iss"
    $setup="$dest/Pulse-Task-Manager-$version-Setup.exe"
    if($Publish){Protect-PulseFile $tool $setup}
    $setupHash=(Get-FileHash -LiteralPath $setup).Hash
    Push-Location
    try { & "$PSScriptRoot/Check-Setup.ps1" } finally { Pop-Location }
    if($Publish){
        if((Get-FileHash "$dest/pulse_meter.exe").Hash -ne $serviceHash -or (Get-FileHash "$dest/Pulse.exe").Hash -ne $testedHash -or (Get-FileHash $setup).Hash -ne $setupHash){throw 'Installer or application changed after verification.'}
        & "$PSScriptRoot/Sign-Release.ps1" -Version $version
        cargo test --release --locked updates::tests::signed_artifact -- --ignored
        if((git status --porcelain) -or (git rev-parse HEAD) -ne $commit){throw 'Source changed during build.'}
        if((Get-FileHash $setup).Hash -ne $setupHash){throw 'Setup changed after signing'}
        gh release create "v$version" "$dest/Pulse-Task-Manager-$version-Setup.exe" "$dest/pulse-update.bin" --repo $repo --target $commit --title "Pulse Task Manager $version" --generate-notes --latest
    }
} finally { Pop-Location; $env:CARGO_ENCODED_RUSTFLAGS=$savedFlags }
