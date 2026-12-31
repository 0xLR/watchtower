# Watchtower

A local desktop RTSP/ONVIF camera monitor built with Tauri 2, Rust and React.

![Nine live synthetic camera views](docs/screenshots/live-grid.png)

The screenshot uses local test patterns, not real camera footage.

<details>
<summary>First-launch view</summary>

![First launch and camera setup entry](docs/screenshots/empty-state.png)

</details>

## Start watching

1. Install the Windows installer, or build for your platform below.
2. Choose **Find cameras**, select your camera's network interface, and scan. Or
   choose **Add camera** and enter an IP, hostname or full RTSP URL.
3. Enter the camera's RTSP account, choose **Test connection**, then **Save camera**.

For Tapo, enable **Camera Account** in the camera's advanced settings. Defaults
are RTSP port 554, main stream `/stream1`, substream `/stream2`, ONVIF port 2020.
These are camera credentials, not a TP-Link cloud login. H.264 provides broad
webview compatibility; Watchtower does not transcode streams.

Click a camera name or its video to expand it; press Escape to return. Expanded
views use the main stream. Drag tiles or use their arrow controls to reorder.
Choose one to four columns or fit-to-count; additional cameras remain scrollable.
Playback pauses when the window is hidden or minimized.

Choose **Edit** on a live camera tile or **Cameras → Edit settings** to change a
camera. For a name-only edit, **Save camera** is enabled immediately and saves
without a connection test, including while offline. **Save name** updates only
the name when you also have unsaved connection edits. Pressing Enter in an existing camera's name field also saves only
the name. Connection drafts remain separate and unsaved.

For address, account, stream path or engine changes, use **Test connection**, then
**Save camera**. A failed test keeps the saved configuration. Blank passwords keep
the saved value; **Use an empty password** explicitly clears it. Saved passwords
and credential-bearing URLs remain masked. Closing an existing camera editor
with unsaved changes asks whether to discard them or keep editing. Clone edits
apply independently from their source camera.

Camera tiles have **Listen / Mute** and **Volume** controls. Playback starts muted;
listening to another camera mutes the previous one. Opening a camera's full view
automatically enables its audio when supported. Returning to the grid,
hiding/minimizing the window, or switching to Map clears the listening selection.

The native Retina engine supports **G.711 A-law / PCMA, 8 kHz, mono** audio without
transcoding or helper executables. Missing or unsupported tracks are shown in the
audio toolbar while video continues. If a substream has no audio, expand the
camera to check its main stream. AAC, PCMU and other audio codecs are not included
in this first native-audio implementation. This is receive-only listening, with
no microphone access, talkback or recording. Legacy MSE/HLS player audio controls
remain unavailable in this pass; WHEP negotiates receive-only audio tracks.

Expand a camera to see PTZ controls beside its video. Availability is checked
automatically; unsupported controls stay visible but greyed out. Tap an enabled
arrow for a short pan/tilt nudge, or use zoom if the camera advertises it.
**Stop** stays available during a move. The saved camera
account needs ONVIF control permission; the optional ONVIF port override and Check controls action are in Cameras → Edit.
ONVIF port and PTZ support are discovered automatically after saving a camera.
Leave the override blank for automatic discovery. Use **Check controls** in camera
settings to retry with the saved account. Narrow windows stack the controls
below the video. Cameras without compatible controls continue playing normally.
This first pass uses bounded nudges rather than presets or continuous holds.

Use **Cameras → Edit → Camera / Location** to click a map point or enter latitude
and longitude. **Save location** works independently of stream connection tests;
**Remove location** clears it. Locations are optional and stored on this computer.
Newly added cameras can be located after saving. Clones start without a location.

Switch to **Map** to see all assigned cameras, select a marker or camera name,
then **Open live camera** or **Edit camera location**. Cameras without coordinates
appear in the assignment list. Live video pauses while the Map workspace is open.

Maps include a bundled Natural Earth world overview and an adaptive coordinate
grid that work offline. **World overview** resets the map to a useful global
scale. Offline geography is coarse and has no streets or satellite detail.
Enable **Online maps** for
**Street map** (OpenStreetMap) or **Satellite / aerial** (USGS National Map).
No account or API key is required. Enabling tiles sends your IP and viewed map
area to the selected provider; camera names, credentials and addresses are not
sent. Detailed USGS imagery is primarily U.S. coverage; close-up imagery elsewhere
is limited. Tile failures leave markers and coordinate fields usable. Map credits
remain visible, and the webview caches tiles according to provider HTTP headers.

Find cameras shows devices that are not already configured, matching saved device
identity and addresses. To show the same stream twice, open **Cameras → Clone**
or **Edit camera → Clone camera**. The copy gets a separate tile, a distinct name,
and its own saved credential entry. Cloning uses saved settings; unsaved edits
are not copied. Rename, edit, or remove either tile independently.

Choose a default **Media engine** in Settings, or override it while adding/editing
a camera. **Retina** is the native Rust H.264/WebRTC engine and starts no helper
executable. **go2rtc** supports WebRTC/MSE/HLS; **MediaMTX** supports WebRTC/HLS.
Standard builds include Retina only. Optional build profiles add go2rtc and/or MediaMTX.
Saved selections for omitted engines fall back to Retina with a notice, without changing preferences.
Unsupported Retina codecs require choosing another engine. Engines launch only
when selected; Watchtower does not silently open streams through other engines.

Choose the camera network in **Settings** to enable identity-based address
recovery. Cameras with no stable MAC, ONVIF UUID or serial show why tracking is
unavailable. Background address sweeps are optional and off by default.

## Development and builds

Requires Node.js 22+, pnpm 10.11.0 (`corepack enable`), stable Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.
Windows needs MSVC build tools and WebView2; macOS needs Xcode tools; Linux needs
WebKitGTK 4.1 and a running, unlocked Secret Service keychain. CI lists Linux
build packages, including `libdbus-1-dev`.

```
pnpm install --frozen-lockfile
pnpm dev
```

```
pnpm test
pnpm lint
pnpm build
pnpm package
```

`pnpm build` builds the desktop executable. `pnpm package` regenerates notices and creates Retina-only platform
installers under `target/release/bundle/`. Windows builds MSI and NSIS installers.
The manual packaging workflow builds Windows, macOS and Linux artifacts without
publishing a release. These builds are unsigned unless a maintainer supplies
platform signing credentials; see [packaging](docs/packaging.md).

The same commands are available through `just`. Close the running development
app and media test gateway before another Windows build, since executable files
cannot be replaced while they are running.

The Vite server and Playwright harness are development tools. The product runs
only as a desktop app; the go2rtc management page is never exposed or linked.

## Verification

```
pnpm --filter @watchtower/desktop exec playwright install chromium
pnpm test:smoke
```

For real RTSP tests, install FFmpeg and FFprobe (with libx264), then run:

```
pnpm test:media
```

This downloads a checksum-pinned MediaMTX fixture, starts two localhost-only
synthetic streams (720p main and 360p sub), runs sidecar and camera-service tests,
then tests each engine with nine real playback consumers, quality switching, layout, reordering,
visibility pause and forced HLS fallback in headless Chromium. It stops its own
fixture processes afterwards. No physical camera or credentials are needed.
HLS fallback is tested only for engines advertising it. Engine overrides,
preference persistence, and switching after a sidecar crash are covered too.
`pnpm fixtures` runs just the development cameras until Ctrl+C.

See [validation](docs/validation.md) for the exact evidence and platform limits.
A local ONVIF C530WS was discovered in 5.1 seconds. Physical account/add/play
verification, a real DHCP change, Linux/WebKitGTK and macOS still need
hardware/platform acceptance checks; Chromium tests do not prove WebKitGTK support.

## Privacy, scope and licensing

Camera passwords live in the OS keychain under a stable camera UUID. SQLite
stores camera configuration and identity, without passwords or complete source
URLs. Source URLs are assembled only in memory. go2rtc's management interface
uses random launch credentials, every listener is loopback-only, and the player
receives playback access through a restricted local gateway. No external STUN,
remote scripts, cloud accounts or telemetry are used.

The current release includes live viewing, camera setup, discovery, address
recovery and optional ONVIF PTZ. Recording, rewind, detection and remote site management remain
future work. RTSP URL query parameters are restricted to `channel`, `subtype`,
`unicast` and `proto` so tokens/passwords cannot accidentally enter SQLite.

Watchtower is [MIT licensed](LICENSE). Tauri's five transitive MPL-2.0 dependencies
are an explicitly approved exception to the dependency policy; original notices
and versioned source links are included in [third-party notices](THIRD_PARTY_NOTICES.md)
and in packaged installers. FFmpeg is a development fixture only; MediaMTX is also an optional playback engine.

See [architecture](docs/architecture.md), [IP tracking](docs/ip-tracking.md),
[design system](docs/design-system.md), and [roadmap](docs/roadmap.md).

Optional installers: `pnpm package:go2rtc`, `pnpm package:mediamtx`, or
`pnpm package:all-engines`. These download and bundle only the selected sidecars.
See [packaging](docs/packaging.md) for build and development profiles.
