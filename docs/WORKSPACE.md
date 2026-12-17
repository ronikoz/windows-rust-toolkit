# Operator workspace

The four viewers share native controls and keep collection independent. Open Ctrl+K to search actions or use the labeled rail. Resize the inspector with its divider or the size commands. Use the written status when colors are difficult to distinguish.

## What travels with a selection

- Network, Service and Event prefer a nonzero PID where available. Event uses System/Execution ProcessID when present. Summary rows can lack this information.
- Network and Firewall can receive a local port. Firewall supplies a port only when a single explicit value is available.
- A name or executable basename can provide a text search. Inspect the proposed filter. With no hint, start a fresh investigation.
- In Event Viewer, review the default Application channel and time range before running a query. Check the process lifetime separately. A shared PID can refer to several services.

## Launch boundary

The target is a fixed sibling executable. The prompt defaults to declining. Only confirm trusted files and arguments. There is no signature check. A search hint can appear in process auditing. No raw evidence row is passed. Each viewer reads its own local data at a different instant.

## Testing

Use the [contributor guide](../CONTRIBUTING.md) for private desktop checks. The [illustrations](../README.md) show separate synthetic examples. For a manual check, select a listener, decline a Firewall handoff, then retry and confirm the port in the destination. Compare with an independent local snapshot.
