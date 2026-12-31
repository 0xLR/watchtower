# Validation report

Initial implementation/verification date: 2026-11-09; selectable-engine follow-up
2026-11-10. Host: Windows x64, Node 22,
stable Rust, WebView2. Camera fixtures were synthetic localhost RTSP sources;
synthetic-media tests used no physical camera credentials or LAN configuration changes. A separate, explicitly selected-interface discovery probe is recorded below.

| Check | Evidence |
| --- | --- |
| `pnpm test` | Vitest shell/layout/fallback logic and Rust workspace tests pass |
| `pnpm lint` | Strict TypeScript, ESLint, cargo fmt and Clippy with warnings denied pass |
| Real sidecar integration | RTSP video probe, MSE binary delivery/producer bytes, blocked gateway management routes, forced crash/restart and registration replay pass |
| Real camera-service integration | Connection receipt required; one-use/stale receipt guards; credentials excluded from snapshots; locked keychain creates no camera; crash between test and save preserves one camera and restores playback |
| Persistence/security | SQLite reopen/settings/order/identity/delete checks pass; database bytes and redacted logs contain no test password or full credential URL |
| Native Windows credential store | Temporary OS keychain write/read/delete round trip passes |
| Identity recovery | Swapped-IP, UUID/serial fallback, conflicting identity, ambiguity/proxy ARP and backoff tests pass; fake-network persistence/change notification integration passes |
| Physical discovery | Explicit physical Wi-Fi interface, ONVIF/mDNS only: one device advertised model C530WS in 5,149 ms with zero warnings; no credentials or configuration changes |
| Discovery | Namespaced WS-Discovery identity, sender-address checks, MAC parsing, scan caps and DNS-SD parser/pointer bounds pass |
| UI with real media | Nine consumers receive advancing video; expansion renders 1280×720 main rather than 640×360 sub; Escape, reorder, layout and hidden-window pause pass |
| Forced HLS fallback | With WebRTC and MSE signalling disabled, fragmented-MP4 HLS renders through hls.js; no uncaught browser errors |
| Setup/discovery UI | Test-before-save, invalidation after edits, explicit interface selection and preservation of discovered RTSP port/name pass |
| Main-only edit regression | Opening an existing camera with no substream preserves the empty path |
| Production assets | Vite production build passes; hls.js is lazy loaded. Its 599 kB fallback chunk produces an informational size warning |
| Packaging | Windows MSI and per-user NSIS installers built, with the verified sidecar, application MIT license, go2rtc license and third-party notices in the bundle manifest |

Real-media checks are reproducible using `pnpm test:media` with FFmpeg/FFprobe and
the fetched sidecar. Ordinary tests intentionally skip OS-keychain and external
fixture checks; they were run explicitly here. The headless IPC harness uses
Tauri's official mocks for frontend command responses. The actual Rust service,
SQLite/keychain and go2rtc code have separate integration tests; the harness is
excluded from production assets.

Native M1 playback was observed in the Tauri window through MSE before the later
workflow changes. Further native computer-use inspection was stopped with the
physical Escape key; no more native UI input was issued. Subsequent UI checks
used the repository's headless test runner, including real video from go2rtc.

## Open acceptance checks

- CI execution: the workspace has no Git repository/remote, so configured GitHub
  workflows have not run. Local Windows checks do not establish a passing matrix.
- Native macOS and Linux launch, lifecycle, keychain and playback, especially
  Linux/WebKitGTK codec/transport behavior. Chromium results do not prove these.
- Add/play the discovered physical C530WS using its camera account, and verify recovery from a real DHCP move. Discovery itself completed in 5.1 seconds.
- Hardware decoding/performance and clean-machine installer usability review.
- Windows signing and macOS notarization: no signing identity was available;
  generated Windows installers are unsigned.
- IPv6 multicast discovery/NDP recovery is not implemented; manual IPv6 RTSP
  addressing is accepted, and unavailable tracking is shown in the camera list.

The user approved Tauri's five transitive MPL-2.0 dependencies with notices and
source links. The exception is recorded in ADR 0004; the resolved
license inventory and generated original notices are included in the repository.
No release, package name, account, repository or installer has been published.

## Review artifacts

- `target/release/bundle/nsis/Watchtower_0.2.0_x64-setup.exe` —
  current-user NSIS installer; Authenticode status `NotSigned`.
- `target/release/bundle/msi/Watchtower_0.2.0_x64_en-US.msi` —
  Authenticode status `NotSigned`.
- `target/release/bundle/SHA256SUMS.txt` — checksums for both final installers.

The installer manifest includes go2rtc and MediaMTX executables and all four
license resources. Synthetic camera processes and the test gateway were stopped;
the temporary playback-capability JSON file was removed. First-launch and live
grid screenshots were visually inspected after rendering.

## RTSP follow-up

Full URLs now test only the supplied stream instead of inferring `/stream2`.
Explicit substream failures identify the successful main stream and explain how
to clear the optional substream. Probe failures expose fixed diagnostic messages,
with bounded upstream bodies kept only in memory. Literal percent sequences in
credentials survive URL reconstruction. Regression checks cover these changes,
including a real RTSP server rejecting a missing stream and a successful retry
after clearing a failing substream. The reported physical-camera failure still
requires a retry with the updated build; its cause has not been confirmed.

The 0.1.1 follow-up disables unnecessary ONVIF talkback negotiation for all
source registrations, including restarts and playback reconciliation. A
socket-level RTSP fixture rejecting talkback and subsequent connections failed
with the previous defaults and passes with receive-only registration on the
first connection. Rejected requests now identify the allowlisted RTSP stage
(DESCRIBE, SETUP, or OPTIONS) without returning upstream text or credentials.

## C530WS diagnostic follow-up

A read-only probe on the selected Wi-Fi interface discovered one C530WS. An
unauthenticated DESCRIBE for `/stream1` returned 401 with Basic and Digest
challenges. Separate credential prompts supplied credentials in memory only;
authenticated Basic and Digest DESCRIBE probes both returned RTSP 406. No
PLAY or SETUP requests were sent by these diagnostics. At the connection-count
check, this Windows host had no established TCP connections to remote port 554.
The Digest calculation passed the standard reference vector. These observations
do not establish whether the camera currently refuses every new RTSP session
or only this request pattern; a fresh VLC comparison is still required.

The diagnostic is a development helper, not bundled application code. Build
`cargo build -p watchtower-discovery --example rtsp_status`, then run
`powershell.exe -NoProfile -STA -File scripts/diagnose-camera.ps1` on Windows.
It currently selects Wi-Fi and requires exactly one discovered C530WS. It never
writes credentials to arguments, files, or tool output. Cancel the native prompt
to stop. Run its pure Digest reference check with `-SelfTest`.

## Selectable engines, 0.2.0

- Native Retina 0.4.20 plus webrtc-rs 0.14.0, go2rtc 1.9.15, and MediaMTX 1.21.3
  are selectable globally and through nullable camera overrides.
- `pnpm test` and `pnpm lint` pass. Migration tests cover old JSON settings and
  existing cameras with no saved preferences, preserving go2rtc in both cases.
- The real-media suite passes 22 browser checks across the three engines,
  with explicit skips for unsupported transports and the separate saved-source
  test. It covers nine advancing videos, quality switching, expansion, reorder,
  pause/resume, preference persistence, override invalidation and explicit WHEP
  playback. Supported HLS fallbacks are forced separately.
- Additional Rust checks pass for native viewer sharing/idle cleanup, native
  playback with both executable paths absent, runtime config privacy, source
  alias sharing, adapter switching, and MediaMTX crash/replay.
- A proxy allowing only one RTSP connection confirms that testing an already-live
  Retina source receives fresh frames without opening a second camera connection.
- With user authorization, three saved cameras were read without changing their
  configuration. They resolve to one distinct credential-free RTSP source. A
  real three-tile grid passed against each engine, with advancing video and
  screenshots in `docs/screenshots/saved-{retina,go2rtc,mediamtx}.png`.
- Source aliases share one physical registration per engine, preventing duplicate
  upstream connections for repeated URLs. Removing an alias preserves other
  viewers; releasing the last alias removes the physical registration.
- All 899 resolved dependency versions have regenerated notices. The five
  approved Tauri MPL dependencies remain the only copyleft exceptions. MediaMTX
  archives and its MIT license are verified from the official release digests.
- The final Windows 0.2.0 release build was checked in its native WebView2 UI.
  All three saved tiles displayed live 1280×720 WebRTC video with Retina selected.
  Saving the global default and restarting preserved Retina and restored all
  three live tiles. Process/socket inspection confirmed no media sidecars and
  one shared upstream RTSP connection. The app remains open for user review.
- Unsigned NSIS and MSI installers were built under `target/release/bundle`,
  with final artifact digests recorded in `SHA256SUMS.txt` in that directory.

Retina currently supports H.264 video over WebRTC without transcoding or audio.
Other codecs require another engine. These Windows/Chromium checks do not
establish macOS or Linux runtime compatibility. No physical C530WS connection
success, signing, clean-machine installation, or CI execution is claimed.

## Retina-only packaging, 2026-11-12

- Standard `pnpm package` succeeds without fetching sidecars. The Windows NSIS
  installer is 7.11 MiB and the MSI is 10.75 MiB (previously 36.57/46.16 MiB).
- Read-only inspection of the resulting MSI File table confirms its only app
  executable is `watchtower-desktop.exe`. The other payload files are the app MIT
  license, vendored go2rtc browser-player MIT license, and dependency notices.
  Neither media executable nor the MediaMTX license is present. The generated
  NSIS installation script likewise lists no media sidecars.
- Four packaging-profile tests pass. Desktop engine capability/fallback tests
  pass with no features and with both optional features enabled. `cargo test
  --workspace`, frontend tests (8), frontend lint, formatting, and workspace
  Clippy all pass. A focused Playwright test confirms the native-only picker,
  disabled explanation for an omitted saved engine, and saving Retina.
- Optional Tauri overlays pair Cargo capabilities with the exact requested
  external binaries. Optional installer profiles were not rebuilt in this
  follow-up. Their adapters retain the prior real-stream verification above.
- Notices were regenerated for the same 899 dependency versions; only the
  profile-dependent sidecar description changed. No dependencies were added.
  Installers remain unsigned; no installation or publication was performed.

## Native freeze recovery and quiet discovery, 2026-12-30

- Regression proxies reproduce both an RTSP socket closing and a socket staying
  open without supplying data. Both tests fail against the previous reader and
  pass after the fix, with the existing broadcast subscriber receiving frames
  again. All four native lifecycle tests pass, including viewer sharing/idle
  cleanup and probing a live stream without opening a second connection.
- A nine-tile Chromium Retina grid runs for sixty seconds after playback starts.
  Every tile's video frame count advances at each ten-second checkpoint, every
  connected peer receives RTCP sender reports, and no extra WHEP negotiation is
  needed during healthy playback.
- A three-tile regression stops one track and simulates a frozen frame counter,
  an advancing media clock, and low readyState. That tile automatically negotiates
  once more and resumes decoded frames without a page reload; the other tiles do
  not reconnect. The check passes in 31.7 seconds, including the existing bounded
  reconnect delay. Pure watchdog tests cover these conditions and clock fallback.
- `cargo test --workspace`, eleven frontend tests, frontend lint, workspace Clippy,
  formatting, and all four packaging checks pass. The recovery integration test
  also verifies that rediscovery at the saved address emits no additional commit
  or address-change event. The routine same-IP notification and listener were
  removed; actual address-change notifications remain.
- The Retina-only Windows executable and installers were rebuilt at the existing
  release paths. No dependencies, credentials, or camera settings were changed;
  notices were regenerated for the same 899 resolved dependency versions.
- Direct native-window verification was unavailable: the Computer Use native
  pipe could not be connected after the documented retry/reset sequence. These
  automated results use synthetic RTSP cameras and Chromium; the user's actual
  home cameras and Windows WebView2 still require a retry in the rebuilt app.

## Discovery filtering and camera cloning, 2026-12-30

- Five pure matching tests cover saved addresses, moved MAC/UUID/serial identities,
  service-port differences, unknown/conflicting devices, canonical hostnames and
  IPv6, and blank identity values. The existing identity/recovery suite still
  passes, including quiet rediscovery at the saved address.
- Three pure clone tests verify copied connection/identity data, fresh IDs,
  append order, distinct names, case-insensitive collisions, and the 120-byte
  UTF-8 name limit. Four backend tests use in-memory secrets and SQLite to verify
  independent credentials, offline cloning, missing sources, credential-store
  failure, credential-free copies, sanitized snapshots, and new-secret cleanup
  after database failure.
- Four focused Playwright checks pass for hidden discovery results, Clone from
  Cameras, Clone from editing the saved camera rather than unsaved values,
  repeated clone names, independent removal, and actionable clone errors. The
  previous advertised-name/port discovery setup check also passes.
- The Clone/remove browser flow also passes with the real synthetic Retina
  gateway: both videos advance, and removing the copy leaves the original tile.
  Camera management in this browser harness uses mock IPC; credential copying
  and persistence are covered separately by the Rust backend tests above.
- Workspace Rust tests, eleven frontend tests, TypeScript/ESLint, workspace
  Clippy, formatting, and whitespace checks pass. No dependencies or migrations
  were added; the standard build remains Retina-only.
- The running executable was preserved as a timestamped `before-clone` backup
  before rebuilding the usual release path. No user camera configurations or
  real keychain entries were changed by verification. Loading the new backend
  requires fully closing the old app and reopening the rebuilt executable.

## M7 optional PTZ, 2026-12-31

- Pure tests verify IPC direction vectors, XML/profile parsing and deduplication,
  bounded duration/range handling, safe same-camera service endpoints, and stale
  target/credential invalidation. Profile tokens, service URLs and passwords do
  not cross IPC; generated types expose only opaque IDs and capability flags.
- Three local HTTP ONVIF simulator tests pass. Capability discovery is read-only;
  each valid nudge sends ContinuousMove with a supported timeout no greater than
  one second, then Stop. A move fault still triggers Stop, unsupported/auth-failed
  cameras never move, and raw response details/passwords are absent from returned
  errors and cleartext requests respectively. No real camera is actuated by tests.
- Four Playwright PTZ checks pass for opt-in controls, Stop during a move, zoom
  support, unsupported/auth states, required multi-profile selection, port
  validation/invalidation, and releasing late capability results after collapse.
  The same checks pass alongside a real synthetic Retina WebRTC video. PTZ IPC
  is mocked in this browser harness; SOAP networking is covered by the Rust
  simulator tests. `docs/screenshots/ptz-controls.png` uses synthetic footage.
- Workspace Rust tests, eleven frontend tests, TypeScript/ESLint, workspace
  Clippy, formatting, whitespace, and the four packaging checks pass. No new
  dependencies or schema migrations were introduced; notices remain at 899
  dependency versions. The standard package remains Retina-only.
- Windows app/installers are rebuilt at the existing release paths. Native
  WebView2/physical-camera movement remains a user check: expand the PTZ camera,
  open PTZ controls, Check controls, then try a short nudge and Stop. No claim of
  physical-camera compatibility, macOS/Linux PTZ validation, or signing is made.
- `plan.md` records the requested M7–M13 feature order. M8–M13 remain planned;
  camera renaming/connection editing already has a baseline implementation and
  is scheduled for a later discoverability/polish audit.

### PTZ sidebar refinement, 2026-12-31

The expanded view now places an always-visible PTZ panel to the right of video.
It automatically checks capabilities once per expansion (including under React
StrictMode), and leaves unsupported, pending, or failed controls disabled rather
than hiding them. Stop remains enabled during a supported move. At 850px and
below the panel stacks below video without horizontal overflow.

Five focused browser checks pass for the right-side layout, automatic check,
disabled unsupported/auth-failed controls, Stop during motion, profile/port
handling, late-response cleanup, and the narrow-window layout. TypeScript and
ESLint pass. The previous manual-open/manual-check workflow above is historical;
expanding a camera now reveals and checks controls automatically.

The desktop/narrow layout checks also pass alongside live synthetic Retina video;
the sidebar screenshot was refreshed and visually inspected. Eleven frontend
tests pass, and the Retina-only Windows executable/installers were rebuilt.


### ONVIF camera settings refinement, 2026-12-31

ONVIF port overrides and Check controls now live in camera settings. Save/clone
starts a bounded read-only background probe; detected port and compatible PTZ
availability persist in migration 0003. An override takes precedence over automatic
candidates. Existing rows default to automatic discovery. Settings checks use the
saved target and never create a movement session; stale results are rejected.
The expanded sidebar contains only status, profile selection and movement controls.

Workspace tests, strict Clippy, TypeScript/ESLint and 11 frontend tests pass.
Ten focused Playwright checks pass, including saved override validation, settings
checks, clone preservation and the existing PTZ/discovery regression checks.
The two sidebar layout tests also pass with live synthetic Retina WebRTC video;
the refreshed screenshot was visually inspected. ONVIF simulator tests confirm
read-only discovery retains the detected port even for non-PTZ cameras. Store
round trips retain port/support metadata without altering MAC identity or storing
credentials. Home cameras were not moved by these checks.

The Retina-only Windows executable, NSIS installer and MSI rebuilt successfully;
installer SHA256 checksums were refreshed. Default bundles retain no optional
go2rtc/MediaMTX sidecar executables.


## M10–M12 camera locations and maps, 2026-12-31

The user explicitly prioritized M10–M12 after PTZ, ahead of M8–M9, and selected
providers requiring no account/API key. M10, then M11, then M12 were implemented
and verified in order; M13 remains planned.

- Coordinate tests were written first and confirm inclusive latitude/longitude
  bounds plus rejection of NaN/infinity. Migration 0004 adds optional per-camera
  coordinates with foreign-key cleanup. Store tests verify restart persistence,
  removal, invalid/missing-camera rejection, legacy defaults and map preferences.
- Three pure frontend tests cover empty/identical points, polar display clamping,
  ordinary framing and the shortest span across the date line.
- Four focused browser tests cover click/manual assignment, validation, independent
  save/removal, opt-in tile requests, street/imagery switching, attribution,
  tile-failure fallback, persisted preferences, marker selection, map-to-expanded
  camera navigation, duplicate coordinates through list selection, edit/removal
  consistency, unassigned/empty states and the 800px layout.
- Public OSM and USGS world-tile probes each returned HTTP 200 image responses
  using Watchtower's identifiable User-Agent. No home-camera coordinates were
  read or sent. Public map tests use synthetic coordinates and camera names.
- Leaflet 1.9.4 is BSD-2-Clause; its TypeScript/GeoJSON types are MIT. Notices were
  regenerated. Basemap service/data attribution and usage decisions are in ADR
  0011. No provider key, remote scripts, perimeter tools or saved views are added.

Cross-platform native map behavior, public tile availability over time and detailed
imagery outside the U.S. remain limitations. Offline mode is a coordinate grid,
not a downloaded geographical map. Webview HTTP caching is standard provider-
controlled caching, not an offline tile-package feature. Native macOS/Linux map
and existing optional-engine user-agent behavior still need platform review.


Workspace tests, strict Clippy, frontend lint and all 14 frontend tests pass.
The browser suite passed 20 checks with five fixture-only checks skipped; one
older discovery wording assertion was updated and passed its focused re-run,
for 21 passing browser checks in total. The global map selection/open/edit/remove
flow also passes with a live synthetic Retina WebRTC stream. The global map
screenshot was refreshed and visually inspected after token-based theme fixes.

The Retina-only Windows executable and both NSIS/MSI installers rebuilt
successfully with M10–M12. Bundle SHA256 checksums were refreshed. Default release
artifacts retain no go2rtc/MediaMTX sidecar executables.


### Offline map overview fix, 2026-12-31

The user reported a blank offline map. The previous fallback had no geographical
base and only fixed 30-degree lines, invisible at camera-level zoom. Natural Earth
v5.1.2 public-domain land polygons now ship locally, with adjacent-world copies
for date-line views. Offline auto-framing uses overview zoom, a World overview
action is available, and bounded adaptive lines/labels remain at close zooms.
Online tiles continue above the bundled layer; the grid hides while online tiles
work. Street and satellite detail still require online imagery.

Sixteen frontend tests and TypeScript/ESLint pass. Map browser regressions pass,
including a new check that blocks all external requests, verifies bundled
geography and attribution, then zooms in and checks grid strokes/labels. Dataset
source, exact SHA-256 and public-domain terms are documented with the asset and
in ADR 0011; notices generation includes it. No Rust or storage schema changes.

Offline/world-overview screenshot was visually inspected. The Retina-only
Windows executable and both installers rebuilt successfully; installer checksums
were refreshed. The running previous executable was preserved as a release-folder
backup so cameras were not interrupted during the rebuild.


## M9 camera editing polish, 2026-12-31

Visible Edit/Edit settings actions lead to the existing editor. Save name/Enter
in the existing name field is independent of connection tests and credentials;
connection changes retain the current test/receipt requirements. Draft connection
changes survive a name save and are guarded on drawer dismissal. Passwords and
pasted URLs remain masked, with a separate safe saved-host/port readout.

- Tests-first pure name validation covers trimming, Unicode byte limits, empty
  text, URL schemes and control characters. The same rule is used by parsing.
- Backend tests confirm name-only updates work with unavailable media and locked
  credential reads/writes, retain identity/location/connection fields and cloned
  cameras, reject stale names and invalidate outstanding receipts.
- Saved-edit receipt tests confirm password preservation, replacement and explicit
  empty-password behavior, without changing a clone's separate keychain entry.
  All fixtures use memory credentials and no physical camera commands.
- Eighteen frontend tests, workspace tests, TypeScript/ESLint and strict Clippy
  pass. The complete browser suite passes 26 checks (five fixture-specific checks
  skipped), including keyboard name saves, failed-edit/discard behavior,
  independent clone connection edits, receipt invalidation and map label refresh.
- Camera editor screenshot was refreshed and visually inspected. ADR 0012 records
  conditional name persistence, stale-editor handling and workflow decisions.
  No schema migration or new dependency is required. M8 remains queued.

A live synthetic Retina WebRTC check also passes: name-only saving preserves
the same video element while labels refresh, without requiring an RTSP test.

M9 Retina-only Windows executable and NSIS/MSI installers rebuilt successfully.
Installer SHA256 checksums were refreshed; optional media sidecars remain absent
from the default release artifacts.


M9 primary-save follow-up: the user clarified that the original issue was the
disabled Save camera button after a name-only edit. A regression test first
reproduced that exact failure. Save camera now enables immediately for a name-only
edit and uses the metadata-only rename command, then closes the editor normally.
Mixed/connection edits continue requiring a test. Fifteen focused browser checks
and TypeScript/ESLint pass, including saving a name with all RTSP tests forced to
fail. The separate Save name action remains for keeping connection drafts unsaved.

The corrected primary-save executable and both installers rebuilt successfully;
installer SHA256 checksums were refreshed.


## Native PCMA camera audio, 2026-12-31

User-provided VLC codec details identified G.711 A-law/PCMA at 8 kHz. The user
explicitly authorized native audio implementation. Retina selects compatible mono
PCMA alongside H.264 in the shared RTSP session; the native WHEP bridge forwards
encoded audio on its own track with bounded timing and RTCP. Audio is receive-only.

- Four tests-first native audio tests cover PCMA format selection, encoded-sample
  duration, bounded timestamp gaps and client receive capability checks.
- The shared-reader PCMA fixture test receives both audio and video and verifies
  that an additional viewer keeps the same reader. Native lifecycle/recovery tests
  pass with PCMA fixtures, including startup where audio arrives before video and
  a fresh-video connection test must not open a second RTSP connection.
- The browser audio test uses local diagnostic white noise encoded as PCMA, a
  video-only stream and an AAC stream. It verifies decoded audio samples and
  nonzero audio energy after Listen, both tracks retained on one MediaStream,
  muted defaults, volume changes, one audible camera, explicit Mute, clear
  unavailable/unsupported states and re-muting after expansion/map switching.
  Listen/Mute/volume do not create new peer connections. No camera recordings,
  microphone permissions or copyrighted music are used.
- Workspace tests, strict Clippy and the initial 27 standard browser regressions
  pass (six fixture-specific checks skipped in the standard run). The additional
  off-screen watchdog test brings frontend unit tests to 19, all passing with
  TypeScript/ESLint. The frame watchdog now uses clock progress off-screen and
  frame progress on-screen, retaining visible frozen-picture recovery.
- The expanded native-audio screenshot was visually inspected. ADR 0013 records
  API/codec selection, timing, receive-only behavior and scope. No new dependency,
  schema migration, transcoder, runtime FFmpeg or optional engine executable is
  introduced. AAC/PCMU and other codecs, talkback, recording and audio mixing are
  not included. If a substream has no audio, expand to check the main stream.

Windows native speaker output and physical-camera sound remain user verification;
this evidence confirms browser decoding and controls with synthetic streams.
macOS/Linux native audio playback and precise physical-camera A/V sync remain
platform/hardware checks. Public/system volume and mute settings were not changed.

All five native fixture lifecycle/recovery checks pass with PCMA enabled. All four
focused live browser checks pass: PCMA decoding/controls, visible frozen-picture
recovery, nine visible cameras decoding for a full minute with RTCP reports, and
off-screen held frame counters without spurious renegotiation. The audio-first
startup and off-screen renderer cases were reproduced and fixed before release.

The final sustained-audio browser check passes: decoded samples, received packets
and audio energy each advance across three consecutive eight-second intervals.
The release executable, MSI and NSIS installers built successfully with the default
Retina-only profile; installer SHA256 checksums were refreshed. No go2rtc or
MediaMTX executable is bundled.

### Full-view automatic audio follow-up

Opening a camera by clicking its video or name selects its supported audio and
mutes the previously selected camera. Returning to the grid clears that selection;
explicit Mute in full view remains effective. Audio availability is checked again
when switching from substream to main stream. Interrupted play promises from the
previous video no longer mark the replacement stream's audio unavailable.

The synthetic PCMA browser regression passes after clicking the video while a
different camera is audible, confirming automatic unmute and subsequent explicit
mute. The sustained audio checks, all 19 frontend unit tests and TypeScript/ESLint
pass.

The full-view audio follow-up release executable and both installers rebuilt
successfully; installer checksums were refreshed.
