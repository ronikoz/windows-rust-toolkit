# Overview and Advanced

Local Windows x64 preview by Ron Kozach. The published four-tool bundle uses the earlier interface.

Open a viewer and select a row. Start in **Overview** for a quick check. Choose **Advanced** on the left to inspect the same evidence. Press **Ctrl+M** to switch back, or press **Ctrl+K** and type **Use Overview** or **Use Advanced**. The switch keeps the current query, selection and ticket draft. A running query or live subscription can still deliver new records.

The view changes what you see. It never grants permissions or redacts a ticket or export. Check names, messages, addresses and paths before sharing. Both views use the same read-only local collectors.

To start in Advanced for one PowerShell session, run `$env:WRT_DEFAULT_VIEW = 'advanced'` and launch the executable from that shell. Use `Remove-Item Env:WRT_DEFAULT_VIEW` to undo this setting. The apps do not write a settings file.

## Walkthrough

Each pair shows the same selected record with synthetic data. Open a picture for full size.

### Event Viewer · Did the same error happen again?

**Overview** — Select a result and read its provider, event ID and message. F8 finds the next match. The count covers loaded rows only.

![Event Viewer in Overview with example data](guide/views/event-overview.png)

**Advanced** — Review the channel and record ID, refine the filters or inspect XML. Live summaries may require reopening history.

![Event Viewer in Advanced with example data](guide/views/event-advanced.png)

### Firewall Viewer · Which rule mentions this port?

**Overview** — Search for the program or filter by local port. Read the direction, action and enabled status.

![Firewall Viewer in Overview with example data](guide/views/firewall-overview.png)

**Advanced** — Compare the address and interface restrictions with the active profile. A matching rule alone cannot establish reachability.

![Firewall Viewer in Advanced with example data](guide/views/firewall-advanced.png)

### Service Viewer · Should this service be running?

**Overview** — Look up a service, compare state with startup type and read the suggested check. A stopped manual service can be normal.

![Service Viewer in Overview with example data](guide/views/service-overview.png)

**Advanced** — Check the service name, PID and dependencies. Correlate failures with Service Control Manager events.

![Service Viewer in Advanced with example data](guide/views/service-advanced.png)

### Network Viewer · Which application owns these endpoints?

**Overview** — Select an endpoint to see the application and PID counts across the snapshot. Each endpoint keeps its own row.

![Network Viewer in Overview with example data](guide/views/network-overview.png)

**Advanced** — Compare the local and remote addresses, state and capture timing. A listener alone cannot prove external access.

![Network Viewer in Advanced with example data](guide/views/network-advanced.png)

### Resource Viewer · Is this process still busy?

**Overview** — Press F5 several times. Read the trend from left to right. CPU uses a fixed scale and RAM scales to the displayed peak. Each point represents a refresh, so spacing does not measure elapsed time.

![Resource Viewer in Overview with example data](guide/views/resource-overview.png)

**Advanced** — Inspect the parent PID, creation time, I/O interval and whole-PC disk rates. Process I/O includes non-disk traffic. History keeps up to 20 points for up to 1,024 identities in memory. A missing process or changed creation time breaks continuity.

![Resource Viewer in Advanced with example data](guide/views/resource-advanced.png)
