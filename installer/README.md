# Pulse Task Manager setup

After an in-app update, setup relaunches Pulse with `--after-update`. Pulse restores a hidden or minimized window and requests foreground focus once. If Windows denies activation, the taskbar button flashes. Normal launches keep their existing behavior.

After building a local installer, run `./Check-Foreground.ps1` from this folder on an unlocked Windows desktop. Leave focus alone during the test. It uses a disposable installation and profile, checks the new window after setup exits, then closes and uninstalls only the test copy.

Use Inno Setup 6 on Windows. Build from this directory after checking the release executable against the known working version.

    & "$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" Pulse.iss
    ./Check-Setup.ps1

The installer packages the executable, guide and XML parser license. It creates a Start menu entry, offers a desktop shortcut and registers the app in Installed apps. The default destination is the current user’s Local AppData Programs folder. Close Pulse before upgrading. The uninstaller leaves preferences, reports and personal history untouched. No Windows Task Manager shortcuts or startup entries are changed.

The check uses the same installer twice in a new test directory. It disables shortcuts and uninstall registration only for this isolated test, verifies executable hashes, runs the installed application in smoke mode and invokes that test installation’s uninstaller. Normal interactive setup is unaffected. Local builds are unsigned. Publishing requires timestamped Windows signatures on both executables and setup.

## Publish a new stable version

Use PowerShell 7.4 or newer. Install the Rust tools, GitHub CLI and Inno Setup 6. The release maintainer needs a signed-in GitHub CLI with write access and the original non-exportable Windows CNG key under the signing account.

1. Update the version in PulseNative/Cargo.toml and installer/Pulse.iss. Refresh Cargo.lock and update the guide. Use a higher three-part version.
2. Merge a pull request independently approved on its final revision by a human collaborator. The repository must be clean. Do not publish personal settings, application data or diagnostic files.
3. From the repository root, run the release script on the signing PC.

       ./installer/Publish-Release.ps1 -Publish

Every -Publish run must pass the live benchmark before packaging, signing or uploading. Use the standard desktop account and keep Task Manager open on Processes at normal refresh. First run the same script locally without -Publish and install its matching service from release/pulse_meter.exe. Use the same checkout and toolchain when publishing. The benchmark requires service-backed traffic and checks the installed service hash. Pulse must show its first window within 500 ms and verify bidirectional local traffic. After warm-up, Pulse and any required helper together must average less CPU, working set and private commit than Task Manager in each of two 60-second intervals. Missing measurements, a tie, an unresponsive window or a helper that fails to exit stops publication. The installer checks verify that the installed executable matches the measured build. Local measurements stay in the ignored work directory.

Without -Publish this builds and checks the installer locally. With -Publish the script also checks the published commit, signs the version and setup digest, tests the signed artifact and publishes a GitHub release containing setup and pulse-update.bin. The installed updater only accepts a newer version with a valid signature from the pinned public key. To check what GitHub serves, run the matching release build with --verify-release and check its exit code. Zero means both downloaded files verified.

Sign-Release.ps1 -Initialize is only for initial key generation on a new project. Do not regenerate or replace the public key for a normal update. If the Windows account or key is lost, existing installations cannot verify releases signed by a replacement key. Plan a manual reinstall or distribute a key transition signed with the original key before retiring the signing PC. The updater manifest and Windows publisher signatures use separate keys.

## Security gates

Use the release script for every publication. Run it under the normal desktop account. The script checks GitHub review history, scans tracked paths and common credential patterns, checks every public locked crate name and version against OSV, and rejects failures and incomplete answers. It requires integration tests, service-backed performance checks, a setup round trip and the signed update tamper test. Set PULSE_SIGNING_THUMBPRINT to a trusted code signing certificate in CurrentUser\My. The Windows SDK signing utility uses SHA-256 with an RFC 3161 timestamp. No certificate or secret belongs in this repository. Local script checks cannot restrict manual uploads by repository administrators.

## Optional network service

Setup stages pulse_meter.exe alongside the UI. It never starts a privileged copy from a user-writable folder. To install the protected copy, review Network-Service.ps1 and use an elevated PowerShell session under the same account. Check the signed release binary with Get-AuthenticodeSignature and independently verify its SHA-256 before installing. Use the reviewed build hash for local testing.

    $reader=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    ./Network-Service.ps1 -Binary $absolutePath -ExpectedHash $verifiedSha256 -Reader $reader

The service has manual start, accepts one local reader, and uses LocalService with only change-notify privilege. The normal user can start and query it. The service script does not modify provider permissions. Close monitoring before removal or replacement. From elevated PowerShell run the following, then repeat setup for a replacement.

    ./Network-Service.ps1 -Remove

App updates and uninstall leave this protected service alone. Remove it separately when retiring Pulse. The installer and service do not revoke any tracing rights you previously granted to your account.
