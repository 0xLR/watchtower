# ADR 0009: Hide configured discovery results and offer explicit clones

Accepted 2026-12-30.

Discovery should offer cameras that can be added, rather than listing existing
tiles again. Filter scan results against saved configurations in the backend.
Reuse normalized MAC, endpoint UUID, and serial comparisons from the identity
matcher. Matching stable identity hides a device even if its address changed.
Fall back to normalized host equality when no comparable identity contradicts
the match. Ignore blank identity values. Discovery describes physical devices,
so a different advertised service port alone does not make a device new.
Conflicting devices remain visible; manual add remains available for alternate
streams. Preserve the full scan internally for identity capture before filtering
the add-new results. Do not change recovery discovery.

Add Clone to the Cameras list and the existing camera edit form. The command
accepts only a saved camera UUID and returns a new UUID. Copy the persisted
configuration, engine override, main/sub paths, and identity; never copy unsaved
form edits. Generate a distinct, UTF-8-safe name within the existing 120-byte
limit, using `(copy)`, `(copy 2)`, etc., and append the tile to the saved order.

Read credentials only inside the backend and copy them to a new OS credential
entry keyed by the clone UUID. Do not return credentials or a source URL across
IPC. Write credentials before the transactional database save; on failure attempt
to remove only the new entry. A failed credential read/write creates no camera.
The operation lock serializes this with edits, deletion, and address recovery.
Copies can be renamed, edited, and removed independently of their source.

Cloning reuses an already saved configuration and requires no new connection
probe or discovery scan. This is an explicit duplicate action rather than an
untested new address: subsequent edits still require the existing tested-save
receipt. Keep a successfully persisted clone if media is temporarily unavailable,
matching existing save semantics. The media facade shares matching source URLs,
so an extra tile need not create another upstream RTSP connection.

No schema migration, new dependency, or license exception is needed.

Verified API references:

- [Tauri commands](https://v2.tauri.app/develop/calling-rust/) support managed
  state, asynchronous commands, and typed serializable results. The clone request
  carries only its camera ID.
- [keyring 3.6.3 Entry](https://docs.rs/keyring/3.6.3/keyring/struct.Entry.html)
  supports get/set/delete on a service/user entry. Existing SecretStore wrappers
  remain the only credential access path; no attributes or secrets go to the UI.
