# ADR 0011: Local camera coordinates and optional basemaps

Accepted 2026-12-31 for user-requested M10–M12 (M8–M9 remain queued).

M10 stores optional WGS84 latitude/longitude in a separate camera_locations table.
Both coordinates must be finite and within inclusive geographic bounds. Removal
of a camera cascades to its location. Editing a location never retests or changes
RTSP credentials, media registration, or stable camera identity. A location is
shown on CameraView, not the Eq camera connection type. Existing cameras have no
location. Clones start without a location so assignment is deliberate.

Leaflet 1.9.4 (BSD-2-Clause), bundled locally, supplies pan/zoom, markers and click
coordinates. No remote scripts, geolocation requests or tiles load in M10; a
coordinate grid remains usable offline. Manual fields allow keyboard entry and
polar coordinates beyond Web Mercator's display bounds. Names use text nodes,
never HTML interpolation. Feature styles override Leaflet surfaces with tokens.

API reference checked 2026-12-31: https://leafletjs.com/reference.html
(map click/latlng, fitBounds, tileLayer, remove, divIcon).

Basemap provider/key/privacy decisions will be recorded with M11 before tile
network requests are enabled. No telemetry, geocoding or perimeter features.

## M11: No-account providers (user preference)

The user explicitly chose no account/API key. Street tiles use the OpenStreetMap
standard HTTPS XYZ endpoint; satellite/aerial uses USGS National Map Imagery Only
ArcGIS tiles in z/y/x order, 256px, native zoom 16. USGS has detailed U.S. coverage
and Blue Marble/Landsat at small to medium scales globally. Close-up imagery
outside the U.S. is limited, and neither service has an availability guarantee.

Online imagery is disabled by default. A visible checkbox explains that providers
receive IP and viewed areas; no camera IDs, names, addresses or credentials are
sent. Preferences persist separately from video settings. Disabling removes tile
layers. The webview's normal HTTP cache honors provider caching headers; no bulk
fetching, speculative prefetching, geolocation, geocoding or offline tile download
is implemented. Leaflet uses updateWhenIdle and keepBuffer=0. The Tauri userAgent
identifies Watchtower; native apps need no Referer under OSM policy. CSP permits
images from only the two selected tile hosts; no remote script or style loading.

Attribution is always visible while the layer is active. OSM attribution links
to its copyright page; USGS, USDA NAIP, NASA Blue Marble and USGS Landsat are
credited. Tiles are external data/services, not software dependencies. OSM data
is ODbL; USGS describes its orthoimagery as public domain. Service usage terms
still apply. Tile failures show a fixed message and an explicit Retry action;
markers, coordinate editing and the offline graticule remain usable. There is no
silent provider fallback or automatic repeated retry loop.

References verified 2026-12-31:
- https://operations.osmfoundation.org/policies/tiles/
- https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer
- https://www.usgs.gov/faqs/what-are-urls-imagery-services-national-map-and-are-they-cached-or-dynamic
- https://v2.tauri.app/reference/config/ (WindowConfig.userAgent)

## M12: One global workspace

Map/Live feeds tabs share the current camera snapshot. All assigned cameras get
keyboard-focusable markers with text-only name tooltips; an adjacent camera list
also selects markers, including cameras sharing exactly the same coordinates.
The details pane opens the camera in expanded live view or its existing settings.
Unassigned cameras have direct assignment actions. No-camera/no-location states
remain useful. Updates/removals refresh the snapshot and drop stale selections.

Map framing uses the shortest longitude interval across the date line; polar
coordinates remain stored exactly but are clamped for Web Mercator display.
Live players pause while the Map workspace is selected. An existing PTZ panel
also receives paused state so active movement stops. Switching back to live
resumes playback; opening a camera from the map focuses that expanded camera.
Leaflet is lazy-loaded so the live-only startup does not load the mapping code.


## Offline overview refinement

The user found the original fallback blank: fixed 30-degree grid lines were
outside the viewport after auto-framing a camera at zoom 16, and there was no
bundled geography. Bundle unchanged Natural Earth 110m land GeoJSON from vector
release v5.1.2 (138,160 bytes, source/hash in the asset README). Natural Earth
raster/vector data is explicitly public domain; no new software dependency or
provider account is needed. The notices generator includes the bundled dataset.
Terms verified: https://www.naturalearthdata.com/about/terms-of-use/

Draw land/coastlines below online tiles; this also supplies a coarse fallback in
unavailable tile areas. Repeat geometry across adjacent worlds for date-line
views. Offline camera auto-framing caps zoom at 4, with a World overview action.
Manual zoom remains available. Generate a bounded adaptive coordinate grid from
the current visible extent, with numeric axis labels, rather than fixed lines.
Hide the grid when online imagery is working. Labels and all map geometry styles
use design tokens. No online tile downloading or package caching is introduced.

This is an offline geographical overview, not offline street or imagery data.
The distinction is explicit in the controls, status text and README.
