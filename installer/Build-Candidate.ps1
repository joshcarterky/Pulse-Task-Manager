#requires -Version 7.4
# Non-publishing Windows build. Never opens the release key or requests a signature.
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Push-Location "$PSScriptRoot/../PulseNative"
try {
    $package=(cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0]
    $version=$package.version
    if($version -notmatch '^\d+\.\d+\.\d+$' -or (Get-Content "$PSScriptRoot/Pulse.iss" -First 1) -ne "#define Version ""$version"""){throw 'Version mismatch'}
    $rc=Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    $convert="$env:SystemRoot/Microsoft.NET/Framework64/v4.0.30319/cvtres.exe"
    if(!$rc -or !(Test-Path $convert)){throw 'Windows SDK and .NET Framework 4.x required'}
    $build=(New-Item -ItemType Directory -Force target/candidate).FullName
    $out=New-Item -ItemType Directory "$build/$([guid]::NewGuid())"
    $bins=@{pulse_native='Pulse.exe'}
    if($package.targets.name -contains 'pulse_meter'){$bins.pulse_meter='pulse_meter.exe'}
    foreach($name in $bins.Keys){
        $file=$bins[$name]
        $numeric=$version.Replace('.',',')+',0'
        @"
1 VERSIONINFO
FILEVERSION $numeric
PRODUCTVERSION $numeric
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "Pulse Task Manager\0"
      VALUE "ProductVersion", "$version.0\0"
      VALUE "FileVersion", "$version.0\0"
      VALUE "FileDescription", "Pulse Task Manager - $name\0"
      VALUE "OriginalFilename", "$file\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"@ | Set-Content "$build/$name.rc" -Encoding ascii
        & $rc.FullName /nologo /fo "$build/$name.res" "$build/$name.rc"
        & $convert /nologo /machine:x64 "/out:$build/$name.obj" "$build/$name.res"
        cargo rustc --release --locked --bin $name -- -C "link-arg=$build/$name.obj"
        Copy-Item "target/release/$name.exe" "$out/$file"
        $info=(Get-Item "$out/$file").VersionInfo
        if($info.ProductName -cne 'Pulse Task Manager' -or $info.ProductVersion -cne "$version.0" -or $info.OriginalFilename -cne $file){throw 'PE metadata mismatch'}
    }
    Copy-Item ../LICENSE,roxmltree-LICENSE-MIT.txt $out
    $smoke=Start-Process "$out/Pulse.exe" -ArgumentList '--smoke' -WindowStyle Hidden -PassThru -Wait
    if($smoke.ExitCode -ne 0){throw 'Candidate smoke test failed'}
    Get-FileHash "$out/*.exe"
    if($env:GITHUB_OUTPUT){"directory=$out" >> $env:GITHUB_OUTPUT}
} finally {Pop-Location}
