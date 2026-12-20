# Investigate a Windows incident

[Get the viewers](../README.md#download-for-windows-x64) · [Network](#network-viewer) · [Services](#service-viewer) · [Firewall](#firewall-viewer) · [Events](#event-viewer)

The walkthroughs use fictional data.

## Follow a finding across viewers

1. Select a row. The details pane shows the evidence behind it. Drag the divider to make more room. Status text stays visible alongside color cues.
2. Press **Ctrl+K** or use the left rail. Type part of an action, use the arrow keys and press **Enter**. **Esc** closes the menu. In the development build, try **reload**, **find**, **shortcuts** or **expand details**. Enter leaves the palette open when nothing matches. Search for **inspector** to adjust or reset its size without a mouse.

![Network Viewer command menu with actions and shortcuts](guide/palette.png)

3. Try **Network Viewer → Firewall Viewer** on a listener. For local port 8443, check that the prompt shows the expected executable in your extracted folder and `L:8443`. Approve only if you trust both. The new window checks local policy. Review profiles and direction before drawing conclusions.

![Network listeners with extra space for selected endpoint details](guide/inspector.png)

**A match is a lead.** Service and Network can search by PID. In Event Viewer, choose the channel and time range, then run the prefilled query. `PID:4132` matches the process that wrote an event. It may differ from the affected application. Windows reuses PIDs, so compare names and timestamps too.

The tools pass a search term on the command line, visible to local process inspection. With no useful hint the destination can open unfiltered. For missing companions, extract the complete toolkit in a fresh folder. [Read how handoffs work](WORKSPACE.md).

## Network Viewer

![Network Viewer with synthetic data](guide/network-viewer.png)

**Read the timing before comparing results.** Each refresh reads TCP and UDP for IPv4 and IPv6 in succession. The details and ticket draft show the total time for those four reads in microseconds. A port can close and reopen under the same process ID. Press **F5** to recheck and compare creation times in Windows before reporting a missing endpoint. [How we test snapshots](ENDPOINTS.md)

**A user cannot reach Atlas Sync on TCP port 8443. Is anything listening?**

1. Open Network Viewer **on the PC running the service**. Press **Ctrl+F** and enter **TCP Listen L:8443**. Use the port from your ticket.
2. Read **Local endpoint**, **PID** and **Process** together. In this example AtlasSync.exe owns PID 4132. The first row shows a listener on all local IPv4 addresses. The second shows a separate established connection. The picture shows the full list before filtering.

![Fictional Atlas Sync TCP listener and established connection on 8443, plus Atlas Queue IPv6 and UDP endpoints.](guide/network.png)

3. Press **F5** to take a new snapshot. If the listener is missing, clear the search and check the [service](#service-viewer). If present, inspect [inbound firewall rules](#firewall-viewer). A listener alone cannot prove a remote PC can connect.
4. Select **Ticket draft**, press **Ctrl+C** and review addresses, process names and timestamps before sharing.

| Search | Meaning |
|---|---|
| <code>L:8443</code> | Exact local port |
| <code>TCP R:443</code> | TCP connections with remote port 443 |
| <code>PID:4132</code> | Rows attributed to that numeric process ID in this snapshot |
| <code>UDP IPv6</code> | IPv6 UDP bindings. Windows does not supply a peer for these rows |

A dash means no peer is shown. **Unavailable** means the app could not establish a process name. PIDs can be reused. [Read the technical limits and CLI examples](NETWORK-VIEWER.md).

---

## Service Viewer

![Service Viewer with synthetic data](guide/service-viewer.png)

**The sync job stopped. Is its service running?** Open Service Viewer, press **Ctrl+F** and type the service name from the incident. Try **EventLog** for a local example. Press **F5** for a fresh snapshot.

![Fictional Atlas Sync service stopped with automatic startup. Its dependency Atlas Queue is running.](guide/services.png)

In this fictional example, Atlas Sync is **Stopped** and its dependency Atlas Queue is **Running**. Automatic startup alone does not tell you why it stopped. Check the incident time in **Event Viewer → System** and look for **Service Control Manager** events. Select **Ticket draft**, press **Ctrl+C** and add the verified times and record IDs before sharing.

Windows can hide entire services or individual fields. A dash under PID means no reliable process ID was available. Several services can share a PID. [CLI and field reference](SERVICE-SNAPSHOT.md).

---

## Firewall Viewer

![Firewall Viewer with synthetic data](guide/firewall-viewer.png)

**Is there a rule for this service?**

A teammate reports that the Atlas sync service stopped working. It receives connections on TCP port 8443. Start on the PC running that service. **All screenshots below use fictional records.** Use your own service name and port when following along.

### 1. Find the active profile

Open Firewall Viewer. Look for **Active** in the three cards at the top. Here, **Private** is active. **On** means the firewall is enabled for that profile. **In** and **Out** show the defaults. A default alone cannot tell you what happened to the sync request.

![Three firewall profile cards above the rule list. Private is active and the default inbound action is Block.](guide/profiles.png)

### 2. Narrow the list and check both rows

Choose **Inbound** because this PC receives the connection. Press **Ctrl+F**, type `L:8443` in **Explicit port**. Look at **Enabled**, **Profiles** and **Local port** together.

![Two inbound Atlas rules mention 8443. The Private allow rule is enabled and the Public block rule is disabled.](guide/port.png)

The block rule is disabled and belongs to Public. The enabled allow rule mentions Private. Select it and scroll **Rule details** to check program, service and address restrictions. You have identified a candidate rule. You still need traffic evidence to explain the failure.

**No results?** Clear the port first. Try **L:8443** to match local ports only or **R:8443** for remote ports. A bare number matches explicit TCP or UDP ports and ranges on either end. It skips wildcards and named ports. Use **Clear** to reset the view, then **F5** to refresh. Some dynamic rules are absent from this Windows API.

### 3. Hand off the finding

Choose **Ticket draft**, press **Ctrl+C**, then paste into your ticket editor. Verify the host, describe the impact and add what you observed. Review the rule name before sharing. Nothing is submitted automatically.

![Selected Firewall Viewer draft with placeholders for the affected host, impact and observed behavior.](guide/ticket.png)

---

## Event Viewer

![Event Viewer with synthetic data](guide/event-viewer.png)

**Did the same error happen twice?**

Open Event Viewer and choose **Recent errors** for the Application log. If the problem is a Windows service or driver, start with **System** instead. Select a row and read the message below the table.

![Application errors with Atlas Sync event 4201 selected. The message and original XML appear below.](guide/errors.png)

Press **F8** or choose **Next similar**. In this example the selection moves from record **8042** to **8041**. They share a channel, provider and event ID, but have different times and record IDs. The ticket draft counts matching rows in this view, including your selection. Include both times in the ticket. The timestamps establish when the errors happened. Check the messages before drawing conclusions about their cause. Choose **Ticket draft** to copy the selected record’s details.

![Next similar selects record 8041. Ticket draft prepares the second occurrence for copying.](guide/repeat.png)

- **Page complete** pauses after 500 matches. Choose **Next 500** for another page. The severity buttons and F8 navigate only the displayed rows.
- **Search complete** means Windows returned no more results for that query. **Partial** means collection stopped early. Try a narrower time range.
- **Go live** shows new events. Wait for **Future events only** before reproducing the issue. Use history for earlier activity. **Pause** freezes the display while collection continues.
- **Export loaded** saves the visible collection, including a paused snapshot. Use CSV for a spreadsheet or JSONL for exact strings. Live exports contain metadata only. Review messages and XML before sharing historical exports.

---
