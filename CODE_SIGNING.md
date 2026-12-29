# Code signing policy

## Current status

The published 0.6.0 installer is unsigned by Windows Authenticode. Pulse verifies in-app updates with a separate ECDSA P-256 signature over the version and installer SHA-256 digest. A valid update signature does not establish a Windows publisher identity.

## Responsibilities

[@joshcarterky](https://github.com/joshcarterky) maintains the repository, reviews outside contributions and approves release signing requests. Review source, build scripts, dependencies and changes to signing permissions before approval. Keep multi-factor authentication enabled on all accounts with signing or repository write access.

## Proposed SignPath process

Pulse has no active SignPath sponsorship. If accepted, the attribution for covered builds will be “Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).”

Only request signing for Pulse binaries built by the [Windows workflow](.github/workflows/windows.yml) from a reviewed main commit. Check the commit, build run and immutable artifact ID. Require a human to approve each request. Restrict files to the expected names, product name Pulse Task Manager and a common product version. Reject unexpected files and mismatches.

Verify the returned executable signatures before packaging. Sign the final setup separately, verify its timestamp and publisher, then compute the signed update digest over that exact installer. Keep private keys outside the repository. Complete the local security, installation and performance checks before publishing. The CI workflow cannot publish a release or access the updater key.

[Privacy policy](PRIVACY.md) · [Report a security issue](SECURITY.md)
