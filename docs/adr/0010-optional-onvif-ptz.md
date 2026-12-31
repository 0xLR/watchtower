# ADR 0010: Optional ONVIF PTZ with bounded nudges

Accepted 2026-12-31 for post-v0.1 milestone M7, explicitly requested by the user.

Use the existing ONVIF boundary for PTZ. Do not route camera control through a
media engine or add proprietary camera protocols. The frontend invokes typed
Rust commands using a saved camera ID; credentials remain in the keychain and
transient Rust memory. Migration 0003 stores an optional manual ONVIF port on each camera and the
last detected port/PTZ availability in camera identity. No new dependency is needed.

An expanded camera always displays PTZ controls to the right of its video
(stacked below on narrow windows). Opening the expanded view automatically reads
GetCapabilities, Media v1 GetProfiles, and PTZ GetConfigurationOptions. Try advertised/detected ONVIF ports and 2020/80/8080, or exclusively the saved
manual override. Service
URLs must use HTTP(S), the same camera IP, no userinfo/query/fragment, and no
redirect or proxy. Requests/responses are time- and size-bounded; upstream text
is never used as a diagnostic. UsernameToken PasswordDigest reuses the existing
ONVIF authentication helper. Authentication errors mention permissions and clock
settings without exposing a response, password, or URL. The optional port and manual Check controls action live in camera settings.
The check uses saved credentials/configuration; connection/port edits must be
saved first. After saving or cloning, a bounded background read-only probe
records port and availability without delaying or failing the camera save.
Checks serialize per camera with at most four probes running concurrently.
Settings checks do not create movement sessions. Direction/zoom buttons remain
visible and disabled while checking, on failure, or when the selected profile
does not support that control. Automatic detection is read-only; it never moves
the camera. This layout/automatic-check refinement was requested on 2026-12-31.

Only profiles with compatible continuous generic pan/tilt or zoom velocity
spaces and a supported timeout no greater than one second are offered. Validate
finite signed ranges, clamp their magnitude to the generic unit range, and use
35% speed for short nudges. Encoding profiles sharing one PTZ configuration are
deduplicated. Multiple distinct PTZ configurations require an explicit profile
choice, rather than assuming which NVR channel the user intends to control.

ContinuousMove always includes a camera-enforced timeout in the advertised range
(normally 0.75 seconds, at most one second). Rust additionally sends Stop after
250 ms following a successful response, and also attempts Stop after a failed or
ambiguous response. There are no unbounded holds or queued directional moves.
Stop remains available during a move. Closing/hiding a panel or exiting the app
stops its active movement where possible; the camera timeout remains the bound
if IPC, the process, or the connection disappears.

Cache camera-scoped sessions in memory for at most ten minutes, with opaque
session/profile IDs across IPC. Old async capability responses release only
their own session. Re-read the saved camera and credentials under the operation
lock before moving; changed addresses, stream targets, credentials, or removed
cameras invalidate old controls. Rename/order changes alone do not. Port edits invalidate old controls; background discovery completion refreshes
the expanded panel. The sidebar has no configuration fields or check button.

The first pass supports local cameras with ONVIF Media v1 and compatible generic
continuous-movement spaces. It does not add presets, tours, tracking, GeoMove,
camera configuration writes, Media2-only discovery, HTTP-Digest-only device
authentication, or automatic trust of self-signed HTTPS certificates. A physical
camera check remains separate from simulator and browser verification; no real
camera is moved automatically during implementation.

References checked:

- [ONVIF PTZ Service 26.06](https://www.onvif.org/specs/srv/ptz/ONVIF-PTZ-Service-Spec.pdf),
  sections 5.2.4, 5.3.3, 5.3.5 and 5.7.3: configuration spaces, timeout range,
  continuous motion, Stop and generic velocity semantics.
- [ONVIF schema](https://raw.githubusercontent.com/onvif/specs/master/wsdl/ver10/schema/onvif.xsd):
  PTZConfigurationOptions/PTZTimeout, PTZSpaces, URI and axis ranges.

M8–M13 (views, editing polish, coordinates, basemaps, global map and perimeters)
remain planned only in `plan.md`; PTZ adds none of their data or dependencies.
