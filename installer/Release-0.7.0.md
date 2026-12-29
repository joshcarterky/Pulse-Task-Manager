## Pulse 0.7.0

- Save app history encrypted for your Windows account. Previously saved files may still contain readable data.
- Use Monitor only mode to limit actions that change system state.
- Start Pulse without elevation prompts. Live per-app traffic can use an optional on-demand service that sends only process IDs and byte counts.
- Update checks disable cookies and automatic Windows sign-in.

Save any history you need before restarting. In Pulse, open Settings and check for updates. Setup updates the desktop app. The [protected network service](https://github.com/joshcarterky/Pulse-Task-Manager/blob/v0.7.0/installer/README.md#optional-network-service) requires separate administrator setup or maintenance. Without permission, Pulse still shows network totals and connections.

**Windows may show Unknown publisher.** This installer has no Authenticode certificate. The built-in updater independently verifies the signed update manifest and the installer SHA-256 digest.

[Code signing policy](https://github.com/joshcarterky/Pulse-Task-Manager/blob/v0.7.0/CODE_SIGNING.md) · [Privacy policy](https://github.com/joshcarterky/Pulse-Task-Manager/blob/v0.7.0/PRIVACY.md)
