# Security

## Reporting a vulnerability

Please do not open a public issue. Use [Report a vulnerability](https://github.com/ntbang0901/apivo/security/advisories/new) in the Security tab, which only the maintainer can read.

Include the version, your operating system, the steps to reproduce the problem and what an attacker could gain. Remove real tokens, passwords and addresses first.

## Supported versions

apivo is in beta. Fixes go into the latest release only, so please update before reporting.

## How releases are protected

- Every update is signed, and the app refuses an update whose signature or version does not match. The signing key is kept outside GitHub.
- Each release lists the SHA-256 checksum of its files in `SHA256SUMS.txt`. The install scripts stop when a download does not match.
- Builds use a locked set of dependencies, and GitHub Actions are pinned to exact commits.
