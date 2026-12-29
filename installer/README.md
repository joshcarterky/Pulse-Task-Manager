# Pulse Task Manager setup

Use Inno Setup 6 on Windows. Build from this directory after checking the release executable against the known working version.

    & "$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" Pulse.iss
    ./Check-Setup.ps1

The installer packages the executable, guide and XML parser license. It creates a Start menu entry, offers a desktop shortcut and registers the app in Installed apps. The default destination is the current user’s Local AppData Programs folder. Close Pulse before upgrading. The uninstaller leaves preferences, reports and personal history untouched. No Windows Task Manager shortcuts or startup entries are changed.

The check uses the same installer twice in a new test directory. It disables shortcuts and uninstall registration only for this isolated test, verifies executable hashes, runs the installed application in smoke mode and invokes that test installation’s uninstaller. Normal interactive setup is unaffected. Setup and the application are unsigned.

## Publish a new stable version

Use PowerShell 7.4 or newer. Install the Rust tools, GitHub CLI and Inno Setup 6. The release maintainer needs a signed-in GitHub CLI with write access and the original non-exportable Windows CNG key under the signing account.

1. Update the version in PulseNative/Cargo.toml and installer/Pulse.iss. Refresh Cargo.lock and update the guide. Use a higher three-part version.
2. Review, commit and push to main. The repository must be clean. Do not publish personal settings, application data or diagnostic files.
3. From the repository root, run the release script on the signing PC.

       ./installer/Publish-Release.ps1 -Publish

Every -Publish run must pass the live benchmark before packaging, signing or uploading. Use the standard desktop account and keep Task Manager open on Processes at normal refresh. Approve the Windows counter helper prompt. Pulse must show its first window within 500 ms and verify bidirectional local traffic. After warm-up, the Pulse window and helper together must average less CPU, working set and private commit than Task Manager in each of two 60-second intervals. Missing measurements, a tie, an unresponsive window or a helper that fails to exit stops publication. The installer checks verify that the installed executable matches the measured build. Local measurements stay in the ignored work directory.

Without -Publish this builds and checks the installer locally. With -Publish the script also checks the published commit, signs the version and setup digest, tests the signed artifact and publishes a GitHub release containing setup and pulse-update.bin. The installed updater only accepts a newer version with a valid signature from the pinned public key. To check what GitHub serves, run the matching release build with --verify-release and check its exit code. Zero means both downloaded files verified.

Sign-Release.ps1 -Initialize is only for initial key generation on a new project. Do not regenerate or replace the public key for a normal update. If the Windows account or key is lost, existing installations cannot verify releases signed by a replacement key. Plan a manual reinstall or distribute a key transition signed with the original key before retiring the signing PC. Release manifest signing does not provide Windows Authenticode publisher verification.
