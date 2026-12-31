# Pulse Native 0.8 for Windows x64

Open Pulse Task Manager from Start or use the shortcut you configured in Settings. The interface and monitoring engine use Rust.

## Insights and Inspector

**Insights → Right now** shows the leading process for each reading. System CPU, memory, GPU and disk activity are highlighted at 85%. Process I/O can include devices other than disk. A high reading is a clue, not a diagnosis.

**Spikes** keeps 120 events in memory, including processes that exited. It tracks the leading process at each sample for CPU (25%), GPU (70%), I/O (50 MiB/s), network (50 Mbps) and private memory gain (128 MiB since the previous sample). Readings for the same process and metric within 15 seconds are combined, retaining the highest reading and its time. Shorter bursts between samples can be missed.

**Memory growth** flags an increase of at least 128 MiB and 20% over ten roughly one-minute intervals, with increases over 1 MiB in at least eight. Long gaps reset the trend. Caches and active work can also cause growth. Recheck when the app is idle. Pulse never closes an app automatically.

Select a live row in Insights, Details or Network, or choose **Inspect process** in Apps. Escape goes back. Descriptions are based on common filenames. Check the path and signature before relying on the name. Pulse checks the current file on disk. Windows catalog signatures and online revocation are outside this check.

**Network** shows receive and send speeds in Mbps and the combined tracked amount in MiB for each running process. Inspector splits the totals and shows up to 64 current TCP peer addresses and ports. A connection does not mean data is moving. UDP ports have no peer listed. App history contains aggregated app totals. Resetting session totals clears spikes and growth history too.

The window title shows your installed version. The green Live indicator shows how often the statistics refresh. Change the interval in Settings.

## Dashboard

Overview shows the first 20 apps by the active sort column. Open Apps for the complete list. Expand a group to inspect an individual process. Groups use verified parent links within one session and executable path. CPU, working sets, I/O and network rates are summed. GPU shows the highest member reading. Searching shows individual processes. Tree view shows parent links across executables.

Use Columns to hide metrics, reset widths or switch grouping and shading off. Drag the dividers between headers to resize. Shading uses fixed reference levels of 50% CPU, 25% of physical RAM, 50 MB/s I/O, 80% GPU and 100 Mbps. These are visual guides. Select a process to see its most prominent reading and a suggestion.

Choose Compact on Overview or press Ctrl+M. Escape or Full view restores the previous size. History and Performance compare sample averages across the two halves of the displayed time span and identify the peak. Performance → GPU shows current temperature and fan target percentage for NVIDIA device 0 when the installed driver supports them.

## Security and privacy

Settings → Monitor only blocks Pulse management commands, including ending processes, changing startup entries or services, signing out users, starting new tasks and writing diagnostic dumps. Turn it off with confirmation to use those commands. This is a guard against accidental changes in Pulse. It does not restrict other programs or protect against someone who controls your account.

New app history saves use Windows Data Protection for the current account. Other software running as that user may still read the data. Existing TSV history is readable and remains unencrypted. Diagnostic dumps are separate, may contain secrets and should never be posted publicly.

Update requests disable cookies and automatic Windows authentication. The updater keeps verifying the signed manifest and installer hash. Use the built-in updater for upgrades.

## Signed updates

Open Settings → Check for updates, or leave Check automatically enabled to check GitHub at startup and once every 24 hours while Pulse runs. These checks request a small release manifest over HTTPS. The updater sends no application statistics. GitHub receives ordinary connection metadata. Disable Auto-check in Settings to check only on demand.

An Update ready button appears when a newer stable release is available. Save any session totals you want to keep, then choose Install update and confirm the restart. Pulse verifies the release signature with its built-in public key and checks the installer digest before launching Setup. A rejected file is never launched. The installer updates the Windows installation. If using a standalone executable, the updater installs a separate managed copy. The old standalone file remains unchanged.

## Which app is using the network?

Overview and Apps show a sortable Network column with download and upload combined in megabits per second for each process. Click Network above the numbers to put the busiest processes first. The sidebar Network view separates receive and send rates, established TCP connections, loopback TCP and bound UDP ports. A connection can be idle.

Speed tracking starts automatically without a Windows prompt. Pulse first tries the on-demand PulseNetwork service, then direct monitoring with existing permissions. If neither is available, connection counts remain visible. Only a manual request to enable rates can launch a helper that asks for administrator approval. A dash means unavailable and 0 Mbps means measured idle.

The optional service runs as LocalService and stops after the reader disconnects. A single local reader under the configured account receives PID and byte counts. Other programs under that account could also read those totals. Pulse does not persist raw events. Installing the service leaves existing Windows tracing permissions in place. A separate administrator must maintain the protected copy under Program Files. See installer/README.md.

Settings → Show app speeds at launch controls future launches. Network → Stop network counts ends this session's tracking. The --no-network flag skips automatic tracking for one launch. The previous three-field settings file remains readable. When you change a preference, a fourth field stores the startup toggle.

Rates use real-time Windows network events and may be bursty, particularly at refresh periods under a second. Local traffic, short-lived processes, virtual adapters, event delays and differing measurement layers can affect comparisons with adapter totals. Pulse keeps byte counts and live TCP peer addresses in memory. It saves no packet contents, addresses or network event files. The Windows data usage button opens system history.

## Controls

- Apps and Overview support sorting and filtering. Clear the search field for Tree view. Use the plus or minus controls to show children. The I/O column includes more than disk access. Process memory is working set and can include shared pages.
- Select an eligible app and choose Force close to terminate it after confirmation. Unsaved work can be lost. Right-click for Request close, which lets the app handle the request. Pulse rechecks the PID and creation time. It restricts actions on itself, unidentified paths, system sessions and Windows processes. A grey button indicates an unavailable action.
- Right-click for Switch to where available, file properties, location, process details, related services, priority and affinity controls. Efficiency mode combines idle priority and EcoQoS. Turning it off restores saved policy in the same session or defaults when unavailable.
- Analyze wait chain inspects blocking relationships. Diagnostic minidumps and full app dumps are local files under %LOCALAPPDATA%\Desktop Foundry\Pulse Native\Diagnostics. They may contain sensitive information. Full dumps can be very large.
- History keeps up to an hour of samples and the five busiest measured processes at each point. Select a point to inspect it. Pauses create gaps in time.
- Performance offers CPU, memory, GPU, disk and network graphs. Select a metric for logical processors, memory split, dedicated and shared GPU memory, individual disks or upload and download. Extra charts retain 60 samples. Available counters depend on hardware and drivers.
- App history estimates CPU time, I/O, peak working set and measured network totals. Save session writes local app names and totals to %LOCALAPPDATA%\Desktop Foundry\Pulse Native\App history. Saving again updates that session. Saved sessions groups the last 30 days of saved files by executable name. Older files stay on disk until manually removed. Reset history clears current in-memory totals and begins a new session.
- Startup apps covers common Run entries and Startup folders. Select an entry to change its Windows startup approval after confirmation. Manage startup apps opens Settings for additional items. Read sign-in log offers an administrator window when access is limited. A log rating uses CPU and disk data matched by executable path in the latest accessible Windows startup XML for the user. An estimate uses observed process CPU and total I/O at age 8 to 12 seconds, including manual launches. Unmatched items can show Not measured. Ratings can differ from Task Manager.
- Users lists sessions and process totals. Select a user to filter Details. Right-click for disconnect or sign-out. Unsaved work may be lost.
- Details and Services link by exact PID. Reselect a page to remove a filter. Service changes require confirmation and Windows privileges. Restart waits for a stopped state before requesting a start. A failed restart may leave a service stopped.
- Settings controls initial page, refresh interval and always on top. Preferences live under %LOCALAPPDATA%\Desktop Foundry\Pulse Native. Ctrl+F focuses search, F5 refreshes and Ctrl+1 through Ctrl+9 use the original page shortcuts.

## Build and test

Rust 1.101.0 x86_64-pc-windows-gnu, windows-sys 0.59.0 and roxmltree 0.20.0 are used in this build. Cargo.lock pins dependencies.

    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked --release -- --nocapture
    cargo build --locked --release
    & ./target/release/pulse_native.exe --smoke | Out-Null

The offscreen smoke check cycles through 12 views. Render tests use sample data. The Icons test uses local executable icons. The isolated diagnostics test creates and terminates its own child. The separate privileged network test runs with the test executable and --exact network::local_transfer --ignored --nocapture.

For the current build, use PowerShell 7.4 or newer from a standard Windows desktop account. Keep Task Manager on Processes at normal refresh, with both apps visible and idle. Run this from the PulseNative folder.

    ./Measure-Pulse.ps1 -Candidate ./target/release/pulse_native.exe

The test uses isolated one-second Overview settings and verifies loopback traffic before sampling. After a ten-second warm-up it logs two consecutive 60-second intervals to work/compare-*/samples.csv. Each interval must use less total CPU, average working set and private commit than Task Manager. When Windows allows direct monitoring, the test verifies the in-process network provider. With -RequireService the comparison requires the matching service, includes its resources and checks that it exits. Shared memory may be counted twice. Set the candidate path to the exact binary being checked. This is a local workload check, not a general speed guarantee. Measure-Launch.ps1 -Exe takes an absolute binary path and isolates launch timing without the network prompt.

For the older comparison, run Compare.ps1 in PowerShell 7.4 or later with Python available. It expects ../release/rollback-v03/Pulse.exe and ../release/Pulse.exe, Windows Task Manager and a normal desktop session that requires the helper. The --check-network flag generates 100 UDP packets of 1,200 bytes to loopback during warm-up. Pulse verifies the sortable column, positive send and receive rates for its own process, and at least 240,000 bytes in App history. The script uses temporary settings so both Pulse windows use the same default update rate. It checks helper exit and measures CPU and working set including the helper. Working set totals can count shared pages twice. CPU is divided by all logical processors. Results reflect this workload and Windows settings.

## Limits

Pulse does not duplicate all Windows commands, counters, protected process access, packaged startup entries or historical system accounting. Windows Task Manager remains available. The Windows snapshot layout and startup log format can change. Live startup writes, service actions, user session changes, long sessions, physical multi-monitor transitions, accessibility, other Windows builds and independent review remain unverified.

## Windows Integration

Open **Settings → Windows Integration**. Choose Pulse or Windows for Ctrl+Shift+Esc. Pulse uses a per-user helper at sign-in. Closing the window leaves the helper running. If the helper stops, select Pulse again and check Startup apps. Elevated or secure desktops can restrict shortcut handling.

To add a desktop command, check **Show Pulse Task Manager on the desktop menu**. Right-click empty desktop space and choose **Show more options** on Windows 11. The command opens Pulse or brings the current window forward.

**Restore Windows defaults** stops the shortcut helper and removes both integrations without changing other preferences. Uninstalling removes this installation’s entries. Windows Task Manager remains accessible from the taskbar, Ctrl+Alt+Delete and the button in Windows Integration. These per-user options do not redirect the system executable.
