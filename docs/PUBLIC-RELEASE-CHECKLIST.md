# Public release and testing checklist

The GitHub repository became public on 2026-12-16. Firewall Viewer RC1 and Event Viewer RC4 are unsigned evaluation builds. The remaining checks concern broader testing and distribution. Company deployment approval is separate.

- [ ] Test the extracted ZIP on a second PC with a standard account, including launch policy and local permissions. Use [the portable test guide](TEST-ON-WINDOWS.txt).
- [ ] Verify display scaling, high contrast, Narrator, keyboard navigation and long channel names. Record Windows versions and any clipped labels.
- [ ] Repeat long live sessions on a busy log. Compare ordered record IDs and timestamps to Get-WinEvent. Record memory use, buffer aging, resets and any gaps.
- [ ] Resolve or document the decision to retain the development-only dependencies flagged in RC4. Bench uses zbus_names, zvariant and zvariant_derive transitively. The GPUI experiment includes paste and ttf-parser. Consider removing unused experiments from the public distribution.
- [ ] Review all branches, tags, historical artifacts, issues, workflow logs, screenshots and author metadata for confidential information and redistribution rights. Automated secret scans cover only part of this review.
- [ ] Confirm the private reporting path in SECURITY.md, licenses, third-party notices and contributor guidance. Recheck a clean build, tests, dependency advisories, manifest and downloadable checksums for the chosen revision.
- [x] Distribute unsigned prereleases with checksums and revisit signing later. Never ask testers to bypass Windows policy.
- [x] The owner approved public GitHub visibility. Forgejo and external announcements are outside this change.
