# Taking Windows Rust Toolkit public

Planning only. Ron decides when to change repository visibility and approves each external post. The first audience is desktop support and systems staff who need to gather evidence without changing the PC. Start with a practical ticket they can reproduce.

## Before announcing

1. After the next tools have a working build, review the [public checklist](PUBLIC-RELEASE-CHECKLIST.md). Review old releases, tags, commit metadata, CI logs and images before exposing history. Confirm redistribution rights, security reporting, support capacity, licensing and whether to sign releases.
2. Recruit a small group of consenting testers across managed and unmanaged Windows PCs. Give each the ZIP and one ticket scenario. Ask them to identify the active profile, separate a disabled rule from an enabled one and prepare a redacted ticket without coaching. Record blockers, time to the right record and confusing labels. Do not collect raw logs.
3. Require successful Windows CI, reproducible release binaries, checksums and an accessibility pass. Close any disclosure or data-loss issue. Make sure an independent reader can choose the right asset. Decide whether both tools qualify for promotion.
4. After explicit approval, publish only the approved repository. Verify every download and README image while signed out. Check that the contact for private security reports works. Do not send traffic to a private download.

## Rollout and draft copy

**Week 1 · Ron's website and directory.** Put the tutorial on the website first. Link each directory entry to the tutorial and the exact ZIP. Include architecture, release date, unsigned status, checksums, a screenshot with sample data and a link to known limitations. Keep the website as the canonical page. Replace bracketed links only after verification.

> **Windows Rust Toolkit — two portable tools for the first ten minutes of a support ticket**
>
> A user says sync broke after a firewall change. Before you touch the policy, check which profile is active, whether the rule is enabled and when the application started failing. I built Firewall Viewer and Event Viewer for that first investigation. Both run locally on Windows x64. Follow the [illustrated walkthrough] and try the [Windows downloads]. — Ron Kozach

**Directory listing**

> Windows Rust Toolkit | Windows x64 | IT operations | MIT or Apache-2.0
>
> Inspect firewall profiles, search local rules, compare recurring Windows events and draft a support ticket. Portable, read-only, unsigned evaluation builds. [Guide] · [Download] · [Source]

**Week 2 · Windows practitioners.** Look for a currently permitted [r/sysadmin tools thread](https://www.reddit.com/r/sysadmin/comments/1mqtcwq). This link is an example from the archive. Check current rules before posting. If self-promotion is not allowed, skip the channel. Ask support teams for a specific workflow critique.

> I’m Ron, the author. I keep seeing tickets where a disabled block rule gets blamed for an outage. I built a read-only Windows viewer that puts Enabled, Action and Profiles side by side. The port filter excludes wildcard and named ports, and the Windows API can omit dynamic rules. Here’s a [walkthrough with fictional records]. What would you want in the ticket before escalating to networking?

**Week 3 · Rust developers.** Use the current equivalent of the [r/rust weekly project thread](https://www.reddit.com/r/rust/comments/1u6bsz1/whats_everyone_working_on_this_week_252026/). Consider [Show HN](https://news.ycombinator.com/showhn.html) only when readers can run the software themselves. Share technical tradeoffs and invite review.

> **Show HN: Two read-only Windows troubleshooting tools in Rust**
>
> I used native Win32 controls, a virtual table and a worker thread that keeps COM objects off the UI thread. One surprise was that the Firewall COM collection and PowerShell ActiveStore returned different rule counts. I wrote a comparison that preserves duplicates and reports coverage differences. [Source and tests] · [Portable binaries]. I’d especially appreciate feedback on managed Windows environments and accessibility.

**Week 4 · Product Hunt.** Prepare a gallery in the same order as the README. Start with the profile cards, then show the two candidate rules, repeated events and ticket draft. Follow [Product Hunt’s launch guidance](https://help.producthunt.com/en/articles/17734384-5-how-to-promote-your-launch-and-what-to-avoid). Ask for feedback, never votes.

- Name — Windows Rust Toolkit
- Tagline — Investigate Windows errors and firewall rules without changing the PC
- Maker comment — “I’m Ron Kozach. I built this for support staff who need to explain what Windows recorded before changing anything. Try the fictional sync ticket in the guide. Which step took you the longest, and what would make the evidence easier to hand off?”

## Measure and respond

Use aggregate GitHub release downloads by asset, voluntary feedback and issue labels. Keep telemetry out of the binaries. Compare feedback after 7 and 30 days. Prioritize failed launches, misunderstood results and accessibility before adding features. Pause promotion for credible security or data exposure reports. Withdraw affected binaries, document impact and link the last verified version. Never silently replace a released ZIP.
