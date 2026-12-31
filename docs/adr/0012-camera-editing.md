# ADR 0012: Camera editing and independent name saves

Accepted 2026-12-31 for user-requested M9, after M10–M12. M8 remains queued.

Make Edit visible on live tiles and label camera-list actions Edit settings with
unique accessible names. Keep the existing editor fields and their masked RTSP
address/password behavior. Show the saved host/port separately, without any
userinfo, so a user can identify the connection while the editable URL is masked.
Organize name and connection settings and explain the two save operations.

Save name (also Enter in the existing camera name field) changes only the name.
It must work offline and with a locked credential store. Validate names in pure
core logic: trimmed non-empty text, at most 120 UTF-8 bytes, no control characters
or URL schemes. Use the same rule during connection parsing. The store performs a
single conditional UPDATE of name, matching ID and previous saved name. Check
rows_affected to reject stale/deleted targets; never rewrite connection data,
identity, location, credentials, sort order or timestamps. No migration required.
The desktop operation lock serializes updates and invalidates old connection-test
receipts for that camera. Broadcast a metadata refresh without restarting players
or probing ONVIF. Stream player keys/load callbacks exclude camera names.

Save camera retains the existing successful-test receipt requirement and expiry,
source/configuration freshness checks and keychain rollback. Changing address,
credentials, paths, media engine or ONVIF override invalidates the UI receipt.
Null password preserves the saved value; explicit empty-password selection sends
an empty value; replacement remains transient until a successful tested save.
Save name does not apply or erase connection drafts. Clone copies the saved
configuration and keeps its own ID/keychain entry; later edits are independent.

Existing-camera connection/name drafts trigger an in-app discard/keep-editing
choice on Cancel, Close or Escape. The safe keep-editing choice receives focus.
Closing is disabled during an active test/save operation. Location settings remain
independently saved, as in ADR 0011. This is a drawer guard, not a native app-exit
unsaved-changes hook.

API checked against current SQLx docs (rows_affected -> u64), and verified with
the pinned 0.8.6 compile/integration tests:
https://docs.rs/sqlx/latest/sqlx/sqlite/struct.SqliteQueryResult.html

Tauri command arguments use the documented default camelCase mapping
(`previousName` in IPC, `previous_name` in Rust):
https://v2.tauri.app/develop/calling-rust/

No new dependencies or recording, view-group or perimeter features are added.


User clarification: the primary Save camera button must support name-only edits,
not require users to discover a separate action. Enable it when only the name
changed and route that save through the metadata-only rename command. Mixed or
connection-only edits still need a successful receipt. Save name remains available
for deliberately saving only a name while retaining a separate connection draft.
