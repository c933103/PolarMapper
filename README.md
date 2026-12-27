# Polar Mapper Native — 3.6.0-alpha.5

Polar Mapper is a native Windows x64 editor for OpenStreetMap at the poles. It includes offline OSM extracts, South Pole photography, geometry editing, undo and redo, Level0 export and optional direct upload.

[Download for Windows x64](https://github.com/c933103/PolarMapper/releases/download/v3.6.0-alpha.5/PolarMapper-3.6.0-alpha.5-Windows-x64.zip) · [Release and checksums](https://github.com/c933103/PolarMapper/releases/tag/v3.6.0-alpha.5) · [Release notes](RELEASE.md) · [Sign-in and upload](ONLINE.md) · [Imagery and alignment](IMAGERY.md) · [Source register](SOURCES.md) · [Test report](TEST-REPORT.txt)

The Rust application uses egui, eframe and wgpu with DirectX 12. It supports migration of version 2 projects. The earlier HTML prototype is preserved in the source tree under `reference/`.

## New in alpha.5

- **Refresh OSM** runs in the background on launch, on pole change and on demand. The app opens immediately from the packaged data or the last validated Overpass cache. A read-only query to overpass-api.de covers all longitudes south of 89.10°S or north of 89.98°N. The timestamp is the database time. If that fails, the ordinary OSM data API is queried sequentially in 30 sectors, only within 0.02° of the active pole. Its timestamp is the response date and the sectors are not a single atomic snapshot. A failed sector or inconsistent object cancels the batch. This narrower fallback never overwrites the full-cap cache.
- Clean startup workspaces accept updates that cover the full area and preserve object versions. The narrower South Pole fallback is available for comparison only. Open projects, imported XML, drafts, undo history and edits keep their original baseline. Inspect a pending download in **OSM Carto**. Use a fresh workspace and refresh with full coverage to edit current data. Only public pole extents are queried. No account or upload is involved.
- **2017 plan** downloads and checks the original [ASMA 5 Management Plan, Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf) on first use. Windows renders the verified PDF locally and caches the source. **Fit plan** includes the legend. **Blend imagery** compares it with the selected photograph. The registration follows the same 2017 cross and scale as the photo calibration. Ice motion and current existence remain unverified. The plan is not bundled or automatically tagged as cleared for OSM.
- **OSM Carto** compares the latest download or the unedited baseline in EPSG:3031 or EPSG:3413. Pan and zoom are shared. The built-in preview implements a subset of the rules. [Local Mapnik setup](carto/README.md) enables rendering the full upstream stylesheet for a viewport. No Web Mercator tiles are requested.
- **Names** includes Arabic, Korean and Southern Min shortcuts and lists other nonempty `name:*` keys in the loaded data. A missing translation falls back to the local name.
- Map labels and tag previews use the system locale, installed Windows fonts and advanced text shaping. The editor prefers Segoe UI and Consolas and loads available Windows script fonts. Bundled Noto fonts, GNU Unifont and Unifont Upper provide offline fallback. Some supplementary characters and complex sequences can still lack a suitable font. Windows font files stay on the local computer.
- While editing, the original logical text stays in the field with a shaped preview alongside. Raw key=value mode keeps the original text editor. No normalization is applied to stored tags. External Mapnik renders use the renderer’s own fonts.

## Using this release

The project's code uses **Polar Mapper Community License 1.1** with restrictions. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [DATA-RIGHTS.txt](DATA-RIGHTS.txt). Map output and third-party components keep their own terms. The Windows build requires Python 3.11+ for the licence gate. From the repository root, run `python tools/check_license.py` and `python tools/test_check_license.py`; after packaging, run `python tools/check_license.py --package <staging-directory-or-zip>`. Build into a fresh `dist` directory; the gate compares distributed notices and rights files against the exact source checkout.

The default image is now the complete 6,849 × 5,881 pixel IceBridge DMS L1B frame 04440. All 42 DMS layers use a historical 2017 station grid. No ice movement correction is applied. [SOURCES.md](SOURCES.md) lists the downloads and coverage. **CAMBOT / USGS photos** opens 29 unregistered photos. Old projects retain their coordinates. Recheck edits against independent current evidence.

## Dating a moving feature

1. Select one DMS image and hide imported overlays. **Geometry source** proposes `source:geometry` and `source:geometry:date` from that image. The acquisition date describes the source. It does not establish the year of the coordinates, the opening date, the date of a visit or the current position.
2. If this is the evidence you actually used and you have permission, check **Auto-tag new and moved features from this image**. It applies to newly drawn ways, new standalone points, and moved or transformed selected points and whole ways. A way's vertices must all move for automatic updates. Vertices outside the image or on transparent padding disqualify a feature. No tagging of bare way vertices, relations or tag-only edits. Undo includes the tags. Changing the reference or reopening the project clears the choice.
3. Existing conflicting values are preserved. When you have checked the source, choose **Replace source and date in draft** and then **Apply tags**. For other evidence, enter its source and date manually. Keep the same object when its identity continues. Do not create annual duplicates. The editor leaves `start_date`, `check_date` and `survey:date` alone. See [OSM geometry provenance](https://wiki.openstreetmap.org/wiki/Key:source:geometry) and [survey date](https://wiki.openstreetmap.org/wiki/Key:survey:date).
4. Review the actual position and rights separately. Historical matching can obscure real displacement. Date tags do not make a historical position suitable for uploading as current geometry.

## Sign in on your phone

Open **OSM account / upload**. Select your server and expand **First use** to register the public client ID if needed. The QR redirect is `urn:ietf:wg:oauth:2.0:oob`. Choose **Sign in by QR** and authorize on your phone.

Send only the one-time OSM application code to a private Discord server with just yourself and no bots. Copy the message text on the PC, paste into Polar Mapper, then **immediately delete the message** before clicking **Finish sign-in**. Never share passwords, MFA codes, tokens or client secrets. Discord may retain copies. Clear both clipboards. See [ONLINE.md](ONLINE.md) for complete instructions.

## Release status

Extract the Windows package and run **PolarMapper-x64.exe**. The South Pole workspace starts with a local OSM snapshot and a detailed 26 October 2016 NASA image. Both are inside the executable. No download or account is needed for offline editing. **Reference** selects the image. Use **Swap** for comparison and **Fit reference** to see the entire image. [IMAGERY.md](IMAGERY.md) lists all 73 views, placement methods and limitations.

### Offline map data

© [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Both extracts are from the production database on 21 December 2026. The dated snapshots stay fixed. The package includes XML copies for inspection.

| File | Area across all longitudes | OSM contents |
|---|---|---|
| South-Pole.osm | 89.10°S to 90°S | Six nodes including Amundsen–Scott, IceCube and the skiway. No existing ways or relations returned. |
| North-Pole.osm | 89.98°N to 90°N | Four nodes and two ways. The two river ways at exactly 90°N collapse to points in polar projection. They are unverified upstream data. |

The South Pole extract used [Overpass](https://overpass-api.de/api/interpreter) at 15:48:57 UTC with the query `[out:xml][timeout:60];nwr(-90,-180,-89.10,180);(._;>>;);out meta;`. All six objects also matched the [OSM map API](https://api.openstreetmap.org/api/0.6/map?bbox=-10,-90,0,-89.98) in 30 consecutive 12-degree longitude sectors between 90°S and 89.98°S. North used the same sector method from 89.98°N to 90°N. Matching IDs at shared boundaries were deduplicated. These extracts do not guarantee coverage of crossing ways without vertices in the box or later changes.

**Bundled OSM** restores the snapshot for the current pole after confirmation. **Import OSM** replaces it with your own XML. Save edits first. Changing poles loads the corresponding snapshot. The North Pole has no packaged photography.

### Changeset fields

Enter your own **Changeset comment** and **Changeset source**. The comment starts empty. The editor records a list of active map backgrounds and visible project layers intersecting the viewport during successful edits, using their dates and public names. **Imagery used** is editable. Remove backgrounds you did not use, including any obscured by another layer. Add any relevant separate photos manually. Review public text for private file names, tokens or URLs. **Use image credits as source** copies the list into the source field when appropriate.

Uploads, Level0L and the accompanying `changeset.xml` use the same `created_by`, `comment`, `source` and optional `imagery_used`. The XML is the changeset creation document. `changes.osc` contains the object edits and editor generator. Keep these together. Other upload tools may overwrite changeset tags. Review the tags before submission. Fields are limited to 255 characters each. No silent truncation. Projects retain these fields and the selected background. Confirmed uploads start the next edit with fresh fields.

The [Windows build](https://github.com/c933103/PolarMapper/actions/workflows/windows-x64.yml) runs the regression tests before packaging the MSVC executable. Windows GUI behavior, Level0 handoff, browser authentication and live uploads remain untested. The optional portable browser is a separate component. See TEST-REPORT.txt.

## Build (Windows x64)

Install the official Rust toolchain from <https://rustup.rs/> and the Visual Studio C++ Build Tools with the MSVC x64 tools and Windows SDK. In PowerShell from this directory:

```powershell
.\build-windows-x64.ps1
```

The script installs the x64 MSVC target if needed, runs `cargo test --target x86_64-pc-windows-msvc`, and, only on success, builds `dist\PolarMapper-x64.exe`. This first development build needs Internet access for Cargo dependencies and uses the included Cargo.lock. The build also verifies pinned Noto and Unifont files via tools/prepare_fonts.py. Run this script before invoking Cargo directly. Editing remains usable offline. Read-only data checks start automatically. Account and upload operations are opt-in. A normal Windows graphics driver supporting the selected GPU backend is required. The distribution is a native executable, not an HTML wrapper; the exact runtime dependency set has not yet been tested. The [Windows workflow](.github/workflows/windows-x64.yml) runs tests before building the executable. For a local build, use a fresh checkout.

## Map and tag controls

- Drag **Zoom**, click **−** or **+**, or use the keyboard minus and plus keys. Wheel zoom follows the pointer. Use a two-finger pinch over the map to zoom around the moving midpoint. Trackpads can also send zoom events or Ctrl+wheel.
- Click **Full frame** to fit the entire reference to the available map area. **Station** returns to a closer station view. The full frames take more memory than the previous crops. Registration checks cover the station area only.
- **Names** shows local and Japanese names together by default. Select **Local** or **日本語** to prefer one. A missing name falls back to the other. Search in **Objects** also checks other language names. These display settings never change tags.
- In Select mode, click one feature or choose it in **Objects**. In **Tags**, edit either the **Key** or **Value**, click **+ Add tag** for a blank row or **×** to remove one. Use **Apply tags** to commit the draft locally or **Revert tags** to discard it. Undo reverses applied edits. Use **Raw key=value** for bulk editing. If you also changed a relation’s members, apply both together.

## Editing geometry and tags

- For newer data, import a clean OSM XML extract with versions, all way vertices and relevant parent context. Geometry editing is restricted to 100 km from the pole.
- Open a saved v2 HTML project JSON or a v3 native project JSON. v2 node positions are converted back to WGS84; unchanged original coordinates, including longitude at the antimeridian/pole, are retained. Save in the v3 format. v1 projects should first be migrated using the v2 reference app. Undo history is session-local. Recovery is stored in `%LOCALAPPDATA%\PolarMapper\recovery.json` after graph changes and imagery changes; the previous copy is retained as `recovery.bak-polar`.
- Select EPSG:3031 (South) or EPSG:3413 (North); switching replaces the workspace. Pan with right/middle drag or Pan mode. Wheel zooms about the pointer. Use V for select, H for pan, P point, L line, A area, R rectangle, I insert vertex. Enter finishes a line/area; Esc cancels drawing. Rectangles take three clicks: first two set the orientation/length and the third determines the perpendicular width.
- Reuse a vertex by clicking it while drawing. Click a segment to insert a new shared node into all ways referencing that same pair of consecutive node IDs, including reversed occurrences. Alt bypasses snapping. 45° snapping is optional and operates in projected coordinates, not raw latitude/longitude. Free geometry and edge-based geometry are resolved as one transaction at finish. A point snapped to an existing vertex selects that vertex, not a new copy. New standalone objects need meaningful tags before export.
- Ctrl-click adds/removes selection. Drag a selected node or way to move it; shared nodes move all their parent ways. A selection of several objects is translated using a deduplicated node set. For movements affecting unselected known parents, explicitly enable `Allow connected geometry to move`. The numeric transform panel translates in grid metres, rotates in degrees and scales around the unique-node centroid. The red cross at the exact geographic pole is independent of the ice sheet. Grid/ground scale is displayed at the cursor.
- Select two nodes to Merge. Conflicting tags, ambiguous relation memberships, restrictions and degenerate ways block the operation. Select a way plus its interior node to Split, or a way plus a shared node to Disconnect. Extend uses a way plus one endpoint, then additional clicks and Enter; it preserves the original way ID. Straighten projects intermediate vertices to the endpoint segment, rejecting reordering or collapse. Join requires two open ways with identical tags meeting end-to-start. Reverse blocks recognizable directional tags and relation membership. Square fits a four-corner closed way to an oriented rectangle. Complex relation-member splits/joins/reversals are intentionally blocked rather than guessed; split also blocks some way-wide quantity tags. Deleting an existing node still referenced by a way or relation is blocked. Existing untagged orphan nodes are not silently deleted.
- Create a multipolygon from selected ways; set `outer`/`inner` roles and tags in the inspector. Edit ordered relation members using `node ID role`, `way ID role` or `relation ID role` per line. Ring stitching, closure, intersections, cycles and missing dependencies are checked. Generic relations are represented and editable, but specialized route and turn-restriction semantics are not fully implemented; use a full editor for these. Concave polygons are outlined; the renderer fills convex polygons only. A relation selection highlights its constituent ways.
- Apply tags explicitly. A curated polar preset list is bundled. Local iD preset JSON can add concrete tag sets (not the complete iD form/translation/geometry-filter system). Closed ways are not automatically areas; a conservative classification uses known tags or explicit `area=yes`, with `area=no` overriding. This is not yet the full iD classification table.
- Run Validate. Structural errors block export; duplicate-position and selected same-layer crossing checks are advisory, not exhaustive. Review actual feature existence, imagery date/rights, current geographic positions, tags, parent completeness, duplicates, and any GNSS offset. Check the review box; supply source and changeset comment. Export is invalidated by edits. Test imagery always blocks export.

## Level0 handoff — offline export alternative

Export creates a new directory with `baseline.osm`, `edited.l0l`, `edits.osm`, `changes.osc`, `changeset.xml`, `REVIEW.txt` and `DATA-RIGHTS.txt`. Existing objects keep their versions. New objects use negative local IDs.

1. Open <https://level0.osmz.ru/> in a separate browser, not inside Polar Mapper.
2. In a fresh editor, load `baseline.osm` using its XML file input and replace the editor contents. For new-only data the empty baseline is unnecessary.
3. Replace the Level0 editor text with the complete `edited.l0l` contents. Do not append to another edit session.
4. Validate, Check for conflicts, and inspect Show osmChange. Confirm only the intended changes, original versions and references occur. Review the companion `changes.osc` independently, but do not assume the `.osc` or edited XML is interchangeable with the paired Level0 baseline workflow. Resolve conflicts and upload manually in Level0. This alternative export workflow makes no OSM API requests; optional direct authentication and upload are documented separately in ONLINE.md.
5. After upload, start from a fresh extract; never upload the same export twice.

Format reference: <https://wiki.openstreetmap.org/wiki/Level0L_(format)>.

## Additional project imagery and displacement

The built-in reference catalogue is independent of the following project layers. It is loaded by src/reference.rs.

`assets/embedded-imagery.json` is a **list** of v2-compatible georeferenced image packages. Its contents are included at compile time. Multiple images and acquisition dates per pole are supported. At runtime each image is decoded and divided into at most 2048px GPU textures; this is entirely local memory management, not a tile service. Source, license, date, original files and hashes are retained. The same individual JSON raster packages can also be opened after building the app. Layer opacity/visibility and X/Y displacement are separately adjustable. Nonzero offsets require documentary evidence. Offsets move imagery only, not OSM geometry.

The bundled NASA gallery photos work offline. To build an additional layer from a separate original GeoTIFF, verify permissions and registration, replace the permission placeholder and run the following from the source directory.

```powershell
python -m pip install -r tools/requirements.txt
python tools/bundle_imagery.py DMS_1781712_04440_20161026_19535363.tif --source "NASA IceBridge DMS V1 04440, doi:10.5067/OZ6VNOPMPRJ0" --date 2016-10-26 --radius 1500 --resolution 1 --license "REPLACE WITH VERIFIED PERMISSION" --out additional-layers.json --package south-pole-imagery.json
# To preserve earlier dates / add a second mosaic, include --append.
```

The builder requires native EPSG:3031 (or `--pole north` EPSG:3413), limits raster size, crops to the specified radius, retains masks and file hashes, and writes the embedded resource plus an optional standalone package. The quoted license above is an example, not a claim about an uninspected file. Retain source citation and verify the actual rights. A historical photograph is not proof that a structure survives today. Derive displacement from measured GNSS/survey data; do not apply an assumed average shift. CC0 or properly cleared tracing-compatible imagery only.

## Architecture and source review

`src/geometry.rs`: polar projection and metric geometry (derived from the v2 mathematics). `src/model.rs`: typed entities, shared references, atomic edit transactions, graph snapshots, undo/redo, validation. `src/osm_io.rs`: XML and paired Level0L handoff. `src/project.rs`: v2 migration, v3 persistence, local raster validation. `src/main.rs`: native UI, canvas, snapping, selection, texture management, diagnostics. `assets/`: embedded raster manifest and curated presets. `tests/`: 120 PROJ reference coordinates plus targeted Rust regression tests. `tools/`: acquisition and packaging tools. `reference/`: previous working HTML implementation for behavioral comparisons.

The editor uses iD-style typed identity and snapshot/difference transactions (whole graphs are cloned because the dataset is tiny); JOSM-inspired projected geometry, angle snapping and atomic operations; and Go Map-inspired precondition checks. The small scope does not justify a global spatial database, background synchronization engine or elaborate plugin system. These are independent implementations, not complete code ports. See `THIRD-PARTY.md`.

## Remaining verification / acceptance checklist

- [ ] Build with stable Rust on Windows x64 and resolve any compiler/API errors.
- [x] Run Rust regression tests on Linux. Include Cargo.lock and dependency notices.
- [ ] Open a fixture and a v2 project, test snapping, shared-node dragging, rectangle, undo/redo, invalid edit rejection, save/recover, and graphics driver behavior with a real Windows mouse/display.
- [ ] Verify paired baseline+Level0L in a fresh Level0 session, including new, modified and deleted entities and relations; inspect generated osmChange without uploading.
- [x] Embed the native NASA gallery photos. Include all 30 registered full-resolution GeoTIFFs.
- [ ] Validate imagery alignment against current independent control; verify source/date and geometry before any real mapping upload.
- [ ] Extend iD area/preset semantics and specialized relation safeguards if needed; do not silently approximate unsupported edit semantics.

This is an alpha build. No OSM data was uploaded during testing.
