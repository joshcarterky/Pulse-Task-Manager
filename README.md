# Pulse Task Manager

A lightweight Windows x64 task manager written in Rust. Pulse shows per-process network speeds alongside CPU, RAM, GPU and I/O. Open a process tree, inspect an earlier CPU spike, compare individual cores or check which apps use bandwidth.

**[Download the latest release](https://github.com/joshcarterky/Pulse-Task-Manager/releases/latest)** · [User guide](PulseNative/README.md) · [Build and release](installer/README.md)

## Install

Download the setup executable from Releases. The installer runs for your Windows account and offers a desktop shortcut. Windows Task Manager stays available. The installer does not have a Windows Authenticode certificate.

Windows may ask you to approve a separate counter helper when Pulse starts. It measures bytes per process and exits with Pulse. Declining the prompt leaves the other monitoring features available. To stop the startup prompt, disable **Show app speeds at launch** in Settings.

## Updates

Pulse checks GitHub for stable releases at startup and daily. Settings lets you turn off automatic checks, check manually or install an available update. The updater verifies an ECDSA P-256 signature on the version and SHA-256 digest, checks the downloaded setup file and asks before restarting. Only the public key is in this repository. Updates are published releases. Pushing a development commit does not distribute it to users.

## Privacy and safety

Monitoring data stays on the PC. Update checks contact GitHub over HTTPS. Saving history and writing process dumps are explicit local actions. Memory dumps can contain sensitive information. Do not upload them to public issues. Force closing apps or signing users out can lose unsaved work.

## Build

Use a Windows x64 Rust toolchain. This project was tested with Rust 1.101.0 and the x86_64-pc-windows-gnu target. Install Inno Setup 6 for packaging. From the PulseNative directory run the following commands.

    cargo build --release --locked
    cargo test --release --locked
    cargo clippy --locked --all-targets -- -D warnings

The release binary is target/release/pulse_native.exe. See the user guide for feature limits and test details.
