# Pulse Task Manager

A lightweight Windows x64 task manager written in Rust. Pulse shows per-process network speeds alongside CPU, RAM, GPU and I/O. Open a process tree, inspect an earlier CPU spike, compare individual cores or check which apps use bandwidth.

**[Download the latest release](https://github.com/joshcarterky/Pulse-Task-Manager/releases/latest)** · [User guide](PulseNative/README.md) · [Build and release](installer/README.md)

[![Windows build](https://github.com/joshcarterky/Pulse-Task-Manager/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/joshcarterky/Pulse-Task-Manager/actions/workflows/windows.yml) · [MIT license](LICENSE) · [Privacy](PRIVACY.md) · [Report a vulnerability](SECURITY.md)

## Code signing policy

Read the [code signing policy](CODE_SIGNING.md) before installing. The current installer has no Authenticode signature. GitHub Actions builds are for testing. Use Releases for installation.

## Install

Download the setup executable from Releases. The installer runs for your Windows account and offers a desktop shortcut. Windows Task Manager stays available.

Pulse starts without an administrator prompt. Live app speeds use the optional [on-demand service](installer/README.md#optional-network-service) or existing Windows permissions. Without either, Pulse still shows total traffic and connections. Manually enabling app speeds can request administrator approval. Installing or updating the protected service is a separate administrator action.

## Updates

Pulse checks GitHub for stable releases at startup and daily. Settings lets you turn off automatic checks, check manually or install an available update. The updater verifies an ECDSA P-256 signature on the version and SHA-256 digest, checks the downloaded setup file and asks before restarting. Only the public key is in this repository. Updates are published releases. Pushing a development commit does not distribute it to users.

## Privacy and safety

Monitoring data stays on the PC. Update checks contact GitHub over HTTPS. Saving history and writing process dumps are explicit local actions. Memory dumps can contain sensitive information. Do not upload them to public issues. Force closing apps or signing users out can lose unsaved work.

## Build

Install the Windows SDK and .NET Framework 4.x for icon resources. Use a Windows x64 Rust toolchain. This project was tested with Rust 1.101.0 and the x86_64-pc-windows-gnu target. Install Inno Setup 6 for packaging. From the PulseNative directory run the following commands.

    cargo build --release --locked
    cargo test --release --locked
    cargo clippy --locked --all-targets -- -D warnings

The release binary is target/release/pulse_native.exe. See the user guide for feature limits and test details.

## Reproduce the Windows build

Run `./installer/Build-Candidate.ps1` from the repository root in PowerShell 7.4 or newer with the Windows SDK and .NET Framework 4.x installed. The script embeds and checks Windows version information and launches an isolated smoke test. The unsigned output is under PulseNative/target/candidate.

## License

Pulse is available under the [MIT license](LICENSE). Third-party components retain their own licenses, including [roxmltree](PulseNative/roxmltree-LICENSE-MIT.txt).
