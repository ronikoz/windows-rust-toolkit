# Operator interface preview

Local development after Network Viewer RC1. The public download guides describe the released builds.

## A quick investigation

1. Open Network Viewer and choose **Listeners**. Search for **L:8443** or your ticket's port. Counts reflect the same search across all views. **All** includes other states, so the counts need not add up.
2. Press **Enter** from the search field to inspect results. **Esc** there clears just the text. **Clear** resets the view as well. **F5** refreshes while keeping the view and search.
3. In Service Viewer, try **Auto + stopped**. It is a subset of **Stopped**. A delayed start or an idle service can be normal. Confirm timing in the System log before escalating.
4. In Firewall Viewer use **Esc** in either search field to clear that field alone. **Enter** moves to the results. In Event Viewer, Enter still runs the search and F8 still finds the next similar record.
5. Press **F1** inside any viewer to read its shortcuts. Closing the help window returns to the app. Use **System colors** for native Windows rendering.

## Design decisions

- [RustyFiles](https://github.com/gelenmedya/rustyfiles#under-the-hood) documents keyboard actions alongside familiar workflows. Keep search, refresh and help reachable from the keyboard.
- [bottom](https://github.com/ClementTsang/bottom/blob/main/src/constants.rs) exposes search in the process view. Keep the active search visible when switching views.
- [bandwhich](https://github.com/imsnif/bandwhich) offers focused network tables. Present common investigations as one-click views of the local snapshot.
- [Zed](https://github.com/zed-industries/zed/blob/main/docs/src/getting-started.md) makes commands discoverable through a palette. For the smaller set here, a short per-tool F1 guide fits without a second search surface.

No new UI packages, collection APIs, permissions or persistent settings. Native controls retain their input behavior. Dark styling is disabled in Windows high contrast.

## Validation

The four release builds passed formatting, Clippy, Rust tests and the existing GUI suites locally. Network and Service automation also checks view counts, empty searches and Clear. Run scripts/test-keyboard-help.ps1 -Bin with a directory containing all four GUI executables to check F1 dialog creation and dismissal. The help test waits for the dialog handle to close because last-active popup history is unreliable immediately after dismissal.

Still to check on other PCs: screen reader announcements, high contrast, scaling and keyboard focus after remote desktop reconnects.
