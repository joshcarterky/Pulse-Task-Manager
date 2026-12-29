# Security policy

Use the latest stable [GitHub release](https://github.com/joshcarterky/Pulse-Task-Manager/releases/latest). Security fixes target the current stable line. Older versions receive no separate fixes.

## Report a vulnerability

[Open a private security report](https://github.com/joshcarterky/Pulse-Task-Manager/security/advisories/new). Include the Pulse version, Windows version, expected behavior, observed behavior and a minimal reproduction with fictional data. Avoid posting details publicly while the issue is under investigation.

Never attach process dumps, session archives, credentials, personal file paths or unredacted screenshots. The maintainer will investigate privately, coordinate a fix and publish guidance when ready.

## Verify the source

Use the repository's Releases page. CI artifacts are unsigned developer builds. The built-in updater checks the release manifest signature and installer digest before installation. Cancel any unexpected permission request and report unexpected changes in publisher identity or update behavior.

See the [code signing policy](CODE_SIGNING.md) and [privacy policy](PRIVACY.md).
