# Privacy policy

Pulse Task Manager reads Windows process and system counters locally. App names, paths, resource usage and process IDs may be visible to someone viewing the screen. Network monitoring uses Windows events to calculate traffic totals by process. Pulse does not send monitoring results to its maintainer.

Insights keeps spike history and memory trends in memory for this session. Connection views can display remote IP addresses and ports using local Windows tables. Pulse does not save peer addresses to app history or look up domain names. Opening Inspector requests an on-demand embedded signature check with cached trust information.

If you enable Ctrl+Shift+Esc, a per-user helper runs at sign-in, even when the Pulse window is closed. Windows sends it keyboard events. It checks for Escape with the exact shortcut modifiers and does not record or transmit keystrokes. Turn the option off in Settings to stop the helper and remove its sign-in entry.

Settings are stored in your Windows profile. Saving a session creates a local record of activity. A process dump may contain private documents, access tokens or passwords. Keep these files private and remove them when no longer needed.

When automatic updates are enabled, Pulse checks GitHub at launch and periodically for a signed update manifest. Turn off automatic checks in Settings to use manual checks. Fetching a release contacts GitHub and its download hosts over HTTPS. They receive standard request information including your IP address and the Pulse user agent. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

There are no advertising or analytics integrations. Signing a build is a development activity. Running Pulse does not require a SignPath account.

Use [private security reporting](SECURITY.md) for privacy concerns.
