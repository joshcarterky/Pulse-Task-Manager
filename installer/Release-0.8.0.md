## Find out what slowed down your PC

Open **Insights** to see which processes are using the most CPU, memory, GPU, I/O and network bandwidth.

- **Spikes** keeps up to 120 events in memory for this session, even after an app closes.
- **Memory growth** flags sustained increases over about ten minutes. Caching can also cause growth, so treat a flag as a reason to investigate.
- **Process Inspector** shows the executable path, resource use and a local check of its embedded signature. It does not check catalog signatures or online revocation.
- **Network** adds session transfer totals. Select a process for received and sent data and up to 64 current TCP peer addresses and ports. Pulse does not save those addresses to app history.

Save any monitoring history you want to keep, then open **Settings → Check for updates** and choose **Install update…** and confirm the restart. The network service is unchanged.

Windows may show **Unknown publisher**. The installer has no Authenticode signature. The built-in updater verifies the signed manifest and installer digest.

[Code signing policy](https://github.com/joshcarterky/Pulse-Task-Manager/blob/v0.8.0/CODE_SIGNING.md) · [Privacy policy](https://github.com/joshcarterky/Pulse-Task-Manager/blob/v0.8.0/PRIVACY.md)
