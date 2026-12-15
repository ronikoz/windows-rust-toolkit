# Before making the repository public

RC4 is a private evaluation release. A visibility change requires a separate owner decision. Company deployment approval is also separate.

- [ ] Test the extracted ZIP on a second PC with a standard account, including launch policy and local permissions. Use [the portable test guide](TEST-ON-WINDOWS.txt).
- [ ] Verify display scaling, high contrast, Narrator, keyboard navigation and long channel names. Record Windows versions and any clipped labels.
- [ ] Repeat long live sessions on a busy log. Compare ordered record IDs and timestamps to Get-WinEvent. Record memory use, buffer aging, resets and any gaps.
- [ ] Resolve or document the decision to retain the development-only dependencies flagged in RC4. Bench uses zbus_names, zvariant and zvariant_derive transitively. The GPUI experiment includes paste and ttf-parser. Consider removing unused experiments from the public distribution.
- [ ] Review all branches, tags, historical artifacts, issues, workflow logs, screenshots and author metadata for confidential information and redistribution rights. Automated secret scans cover only part of this review.
- [ ] Confirm the private reporting path in SECURITY.md, licenses, third-party notices and contributor guidance. Recheck a clean build, tests, dependency advisories, manifest and downloadable checksums for the chosen revision.
- [ ] Decide how to distribute unsigned builds and whether to obtain publisher signing later. Never ask testers to bypass Windows policy.
- [ ] Obtain explicit approval of the host and visibility change before making anything public.
