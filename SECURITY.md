# Security policy

## Companion trust

Extract the verified bundle to a new directory protected against untrusted writes. A companion launch uses a fixed sibling filename and asks for confirmation. It does not authenticate the executable. Decline unexpected paths or sensitive search terms. Other local software may record process arguments.

Resource Viewer, Network Viewer, Service Viewer, Firewall Viewer, Event Viewer and their command-line tools are evaluation builds. The Windows security workflow audits the five viewer lockfiles and both Remote Manager lockfiles with RustSec warnings denied. Remote Manager is interactive. Test only against authorized systems, verify SSH host fingerprints independently and review destinations before entering credentials. The Mac client uses an SSH-only worker. The combined engine tests still report a descriptor registration warning in the RDP dependency chain. The completed renderer experiments are [archived](docs/ENDPOINTS.md). No version has company deployment approval.

[Report a suspected vulnerability privately on GitHub](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new) or contact your organization’s security team. If a private channel is unavailable, request one without posting sensitive details. Keep network addresses, endpoint snapshots, raw events, archives, exports, crash dumps, account names and credentials out of issues and pull requests.

Include the commit, executable SHA-256, Windows build, privilege level, component, expected behavior and sanitized observations. Prefer synthetic data. If you suspect data exposure, stop sharing the affected output and follow your organization's incident process.

For current findings, package scope and approval requirements, see the [G4c review](docs/G4C.md) and [original assessment](docs/SECURITY-REVIEW.md). Repeat the review after changes to dependencies, build scripts, Windows API boundaries, export handling or release artifacts.
