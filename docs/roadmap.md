# Milestone status

The user requested implementation through M6 on 2026-11-09, with final review
following implementation. Local evidence is recorded in validation.md; external
platform/hardware checks remain acceptance gates rather than assumed successes.

| Milestone | Implementation | Verification remaining |
| --- | --- | --- |
| M0 | Workspaces, shell, design primitives, generated IPC, tooling and CI matrix | CI execution and native launch on macOS/Linux |
| M1 | Pinned bundled go2rtc, supervisor, runtime stream management, playback-only gateway | Native lifecycle checks on macOS/Linux |
| M2 | Transport fallback, responsive grid, main/sub switching, expansion, order and visibility pause | Linux/WebKitGTK and macOS playback; hardware decode/performance measurement |
| M3 | SQLite migrations, keychain, tested camera CRUD, settings | Native keychain checks on macOS/Linux |
| M4 | WS-Discovery, RTSP DNS-SD, selected interfaces and capped TCP fallback | Physical camera account/add/play verification; C530WS discovery observed in 5.1 seconds |
| M5 | Pure matcher, backend health watcher, backoff, recovery, transactional updates and events | Physical DHCP reassignment while watching |
| M6 | Empty/error states, keyboard paths, preferences, notices, installer configuration, screenshots and user docs | Signing/notarization credentials and clean-machine installer review |

Recording, rewind/timeline, detection and multi-site remain future work.
Future Rust crates and frontend feature directories fit the existing boundaries.

On 2026-11-10 the user authorized selectable engines: native Retina plus optional
go2rtc and MediaMTX sidecars. ADR 0006 records the facade, compatible settings
migration, per-camera overrides, transport capabilities and verification scope.

On 2026-12-31 the user requested the following feature order. M7 is implemented; the user subsequently prioritized M10–M12 ahead of M8–M9;
see `plan.md` section 12 for acceptance criteria and scope.

| Milestone | Status | Feature |
| --- | --- | --- |
| M7 | Implemented; user confirmed camera controls work | Optional ONVIF PTZ in the expanded camera view |
| M8 | Planned | Named saved views with selected feeds and grid settings |
| M9 | Implemented | Visible edit actions, offline name saves, tested connection edits, credential preservation and draft/discard protection |
| M10 | Implemented | Assign coordinates by clicking a map |
| M11 | Implemented; online tiles opt-in, no key | Street-map/satellite switching |
| M12 | Implemented | Global camera map |
| M13 | Planned | Named locations with drawn perimeters and camera associations |

User-authorized native audio follow-up: PCMA (8 kHz mono) camera listening,
Listen/Mute/volume controls and one audible camera. ADR 0013 records scope and
verification. M8 saved views and M13 perimeters remain planned.
