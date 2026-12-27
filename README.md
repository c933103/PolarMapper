# Polar Mapper Native — 3.6.0-alpha.8

Polar Mapper is a native Windows x64 editor for OpenStreetMap at the poles. It includes offline OSM extracts, South Pole photography, geometry editing, undo and redo, Level0 export and optional direct upload.

[Download for Windows x64](https://github.com/c933103/PolarMapper/releases/download/v3.6.0-alpha.8/PolarMapper-3.6.0-alpha.8-Windows-x64.zip) · [Release and checksums](https://github.com/c933103/PolarMapper/releases/tag/v3.6.0-alpha.8) · [Release notes](RELEASE.md) · [Sign-in and upload](ONLINE.md) · [Imagery and alignment](IMAGERY.md) · [Source register](SOURCES.md) · [Test report](TEST-REPORT.txt)

The Rust application uses egui, eframe and wgpu with DirectX 12. It supports migration of version 2 projects. The earlier HTML prototype is preserved in the source tree under `reference/`.

## New in alpha.8

- **Rotate** by holding the right mouse button and dragging horizontally. The dial beside Zoom marks the 0° meridian. Double-click it to put 0° longitude at the top, at either pole. The angle is the clockwise rotation of that meridian from screen up. Pan with middle-drag, Space + left-drag or Pan mode.
- **Skiway** opens NASA IceBridge frame #04311 from 26 October 2014 and fits the full strip and turnaround. **Snow contrast** makes the faint tracks more visible. The 2016 startup photo #04440 has more station detail but stops before the far end. Choose **Swap** to return to the previous image.
- To compare both sources, open **2017 plan** and click **Skiway**. Or enable **Overlay**, then select **2017 plan** and **Map 3 • Full skiway**. Map 4 remains available for station detail.
- **Align imagery** lets you select one visible photo, plan sheet or imported layer and left-drag it independently. Adjust X and Y in projected grid metres, or use the arrows and a configurable step for screen-relative nudges. **Reset offset** resets just that layer. **Done** or Escape exits alignment mode. This tool leaves OSM coordinates untouched. Document any nonzero imported layer offset in the evidence field before exporting or uploading.
- **Include visible imagery** works before the first edit. In overlay mode the toolbar lists visible sources and whether they are already included. The button adds credits once to both changeset fields, retaining previous credits. Remove any unused entries before submission. Carto is an OSM comparison and does not supply independent imagery.
- Saving a project preserves its orientation, overlays, plan sheet, opacity, contrast and per-layer offsets. Older projects default to 0° longitude up.

## Layer controls

- Select **2017 plan** to open ASMA 5 Maps 3 and 4 offline. **Fit plan** brings the whole sheet back into view.
- To compare views, select **Imagery**, enable **Overlay**, then click **2017 plan** or **OSM Carto**. Toggle each layer independently. Adjust the photo, plan and Carto opacity sliders. Disable **Overlay** for single-view switching.
- **Edit sources** now defaults to attaching source and date to edited features. The public changeset source and imagery fields fill in automatically on edits.

## Relation tools introduced in alpha.6

- [Edit OSM relations](#editing-osm-relations) in a searchable member table. Follow parent and nested relations, work with repeated members and roles, and inspect multipolygons with holes.
- Review route continuity, public transport stops and turn restrictions. Supported way operations update memberships in one transaction. Nested relations are ordered by dependency for osmChange export.
- Overpass refresh now requests parent relations recursively before loading member geometry.

## Views and data

- **Refresh OSM** runs in the background on launch, on pole change and on demand. The app opens immediately from the packaged data or the last validated Overpass cache. A read-only query to overpass-api.de covers all longitudes south of 89.10°S or north of 89.98°N. The timestamp is the database time. If that fails, the ordinary OSM data API is queried sequentially in 30 sectors, only within 0.02° of the active pole. Its timestamp is the response date and the sectors are not a single atomic snapshot. A failed sector or inconsistent object cancels the batch. This narrower fallback never overwrites the full-cap cache.
- Clean startup workspaces accept updates that cover the full area and preserve object versions. The narrower South Pole fallback is available for comparison only. Open projects, imported XML, drafts, undo history and edits keep their original baseline. Inspect a pending download in **OSM Carto**. Use a fresh workspace and refresh with full coverage to edit current data. Only public pole extents are queried. No account or upload is involved.
- **2017 plan** shows the full-page rendering of the [station map](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf). Use the PDF link for the original. The printed map date is 3 April 2017. Registration uses the same polar cross and scale as the photos. No ice correction has been applied.
- **OSM Carto** compares the latest download or the unedited baseline in EPSG:3031 or EPSG:3413. Pan and zoom are shared. The built-in preview implements a subset of the rules. [Local Mapnik setup](carto/README.md) enables rendering the full upstream stylesheet for a viewport. No Web Mercator tiles are requested.
- **Names** includes Arabic, Korean and Southern Min shortcuts and lists other nonempty `name:*` keys in the loaded data. A missing translation falls back to the local name.
- Map labels and tag previews use the system locale, installed Windows fonts and advanced text shaping. The editor prefers Segoe UI and Consolas and loads available Windows script fonts. Bundled Noto fonts, GNU Unifont and Unifont Upper provide offline fallback. Some supplementary characters and complex sequences can still lack a suitable font. Windows font files stay on the local computer.
- While editing, the original logical text stays in the field with a shaped preview alongside. Raw key=value mode keeps the original text editor. No normalization is applied to stored tags. External Mapnik renders use the renderer’s own fonts.

## Using this release

The project's code uses **Polar Mapper Community License 1.1**. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [DATA-RIGHTS.txt](DATA-RIGHTS.txt). Map output and third-party components keep their own terms. The Windows build requires Python 3.11+ for the licence gate. From the repository root, run `python tools/check_license.py` and `python tools/test_check_license.py`; after packaging, run `python tools/check_license.py --package <staging-directory-or-zip>`. Build into a fresh `dist` directory; the gate compares distributed notices and rights files against the exact source checkout.

The default image is now the complete 6,849 × 5,881 pixel IceBridge DMS L1B frame 04440. All 42 DMS layers use a historical 2017 station grid. No ice movement correction is applied. [SOURCES.md](SOURCES.md) lists the downloads and coverage. **CAMBOT / USGS photos** opens 29 unregistered photos. Old projects retain their coordinates. Recheck edits against independent current evidence.

## Dating a moving feature

1. Show only the layers you use. The editor assumes that visible, dated references covering the edited location were used. Switch off unrelated layers. Carto is a read-only comparison of OSM data and is excluded from imagery credits. An overlay keeps the editable objects above the visible layers.
2. **Attach source and date to edited features** is enabled by default. It fills `source` and `source:date` for edits, including tag-only edits. New or moved points and edited way geometry also receive `source:geometry` and `source:geometry:date`. For overlays, the semicolon-separated dates follow source order. The plan uses its printed date, and dated photography uses the image date. The checkbox controls feature tags only.
3. Bare way vertices are skipped. All vertices must be covered for a per-feature credit. Map margins, the printed legend and transparent pixels are excluded. Conflicting existing tags are preserved. Review those manually, or use the source buttons in **Edit sources** to replace a pair in the draft before applying it. Undo reverses the edit and its automatic credits.
4. Keep the same object when its identity continues. Do not create annual duplicates. The editor leaves `start_date`, `check_date` and `survey:date` alone. Review current position, dates and source permissions independently.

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

Enter your own **Changeset comment**. **Changeset source** and **Imagery used** collect the relevant visible sources during successful edits, including the plan. Opening a layer alone adds no credit. Manual source entries are retained. Use **Include visible imagery** to add further visible credits deliberately. Review both fields before submission. Remove sources you did not use, including layers obscured by imported imagery. Add any evidence from separate photos manually. Keep private paths, credentials and tokens out of public tags. The same public values go into upload and export.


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
- Select EPSG:3031 (South) or EPSG:3413 (North); switching replaces the workspace. Pan with middle-drag, Space + left-drag or Pan mode. Right-drag rotates the view. Wheel zooms about the pointer. Use V for select, H for pan, P point, L line, A area, R rectangle, I insert vertex. Enter finishes a line/area; Esc cancels drawing. Rectangles take three clicks: first two set the orientation/length and the third determines the perpendicular width.
- Reuse a vertex by clicking it while drawing. Click a segment to insert a new shared node into all ways referencing that same pair of consecutive node IDs, including reversed occurrences. Alt bypasses snapping. 45° snapping is optional and operates in projected coordinates, not raw latitude/longitude. Free geometry and edge-based geometry are resolved as one transaction at finish. A point snapped to an existing vertex selects that vertex, not a new copy. New standalone objects need meaningful tags before export.
- Ctrl-click adds/removes selection. Drag a selected node or way to move it; shared nodes move all their parent ways. A selection of several objects is translated using a deduplicated node set. For movements affecting unselected known parents, explicitly enable `Allow connected geometry to move`. The numeric transform panel translates in grid metres, rotates in degrees and scales around the unique-node centroid. The red cross at the exact geographic pole is independent of the ice sheet. Grid/ground scale is displayed at the cursor.
- Select two nodes to Merge. Conflicting tags, ambiguous relation memberships, restrictions and degenerate ways block the operation. Select a way plus its interior node to Split, or a way plus a shared node to Disconnect. Extend uses a way plus one endpoint, then additional clicks and Enter; it preserves the original way ID. Straighten projects intermediate vertices to the endpoint segment, rejecting reordering or collapse. Join requires two open ways with identical tags meeting end-to-start. Reverse blocks recognizable directional tags and unsupported membership changes. Square fits a four-corner closed way to an oriented rectangle. Ambiguous membership changes are blocked. Split also blocks some way-wide quantity tags. Deleting an existing node still referenced by a way or relation is blocked. Existing untagged orphan nodes are not silently deleted.
- For a multipolygon made of outer ways, select its ways and click **Multipolygon**. For holes or mixed roles, use **New relation** to enter all roles before validation. Select a relation in **Objects** or use **Open parent**. See [relation editing and limitations](#editing-osm-relations).

- Apply tags explicitly. A curated polar preset list is bundled. Local iD preset JSON can add concrete tag sets (not the complete iD form/translation/geometry-filter system). Closed ways are not automatically areas; a conservative classification uses known tags or explicit `area=yes`, with `area=no` overriding. This is not yet the full iD classification table.
- Run Validate. Structural errors block export; duplicate-position and selected same-layer crossing checks are advisory, not exhaustive. Review actual feature existence, imagery date/rights, current geographic positions, tags, parent completeness, duplicates, and any GNSS offset. Check the review box; supply source and changeset comment. Export is invalidated by edits. Test imagery always blocks export.

## Editing OSM relations

1. Select members in order with Ctrl-click and choose **New relation**. You can also start empty. Pick a common type or enter your own `type=*` and tags. Choose **Add to relation** to append a selection to an existing relation.
2. Search by object type, ID, name or tag. Nodes, ways and relations can all be members. Edit roles freely, drag rows or move them by number or arrow, reverse a range, duplicate, replace or remove entries. **Edit as text** accepts one member per line, such as `way 123 outer`. Empty roles and repeated members are preserved. Check the order before saving.
3. Use **Create relation** or **Apply relation** to save the tags and member list together. Undo reverses that transaction. **Cancel** discards the draft. Use **Objects**, **Open parent** or **Browse saved members** to navigate. **Edit relation** reopens the member table. **Duplicate relation** starts an independent copy with the same member references.
4. Select a relation to highlight its nested members. Click inside a multipolygon to pick it where no node or way takes precedence. A hole is excluded from that relation's hit area. Use **Objects** for overlaps.
5. Run **Validate** before export. Review the generated osmChange, especially the membership order of route variants and restrictions. The primary Overpass refresh requests ancestors and their descendants recursively. Parent lists only describe loaded data. An import, a cache or the fallback API can lack context.

### Reviewing a route

1. Choose **Edit relation**. The small polar map in the editor uses the current draft. Click a member name to zoom to it, or choose a numbered occurrence from **By role**. Repeated ways have separate positions. **Show whole relation** resets the view.
2. Use **Next gap**, **Previous gap** or **Zoom to gap**. The preview highlights both sides of a suspected break in the direct way sequence. For a nested route, open the child to repair gaps within it. **Connecting ways** lists up to 30 loaded single ways that reduce the number of breaks. Check access, mode and service before clicking one to insert it.
3. Use the **Rows** fields to choose a range. **Sort chain** orders complete open path ways by connectivity, including direction constraints. It keeps stops and platforms in place and prefers fewer breaks, then less movement. Ties, loops, branches and missing geometry require a shorter range or manual editing. **Reverse rows** changes list order while retaining roles. Check direction tags separately.
4. Drag a member onto another row, use the arrows or type a new position. **Insert before** and **Insert after** set the insertion point for the search results. **Append instead** returns to adding at the end. No route repair is saved until you apply the draft.
5. For incomplete data, use **Download … missing** for the list or just the chosen range. This sends missing public IDs to Overpass and requests their descendants. A batch is limited to 1,000 IDs and 12 MiB. A conflict with an existing baseline object or a locally deleted dependency rejects the batch. The additional reference data remains available through undo, redo and cancelling the draft. Save the project to retain that context. No edits are uploaded by this command.

### Editor behavior used for regression checks

- [iD split cases](https://github.com/openstreetmap/iD/blob/develop/test/spec/actions/split.js) and [member ordering](https://github.com/openstreetmap/iD/blob/develop/modules/ui/sections/raw_member_editor.js) informed the repeated-way and drag controls. The local tests split each leg of an out-and-back trip with both stored directions.
- [JOSM relation editor](https://josm.openstreetmap.de/wiki/Help/Dialog/RelationEditor) documents range operations, gap navigation and missing downloads. Polar Mapper restricts automatic ordering to simple open chains.
- [Go Map!! relation browser](https://github.com/bryceco/GoMap/blob/master/src/POI/POIRelationsViewController.swift) groups members by role. Polar Mapper links each group back to the original row. Its route insertions require explicit action and review.

These comparisons use public source, tests and documentation. They do not imply feature parity or interactive testing of the other editors.

### What the checks cover

- General checks cover type, nonempty membership, roles, missing direct members, cycles, versions and referenced deletions. A custom relation can have any type. Specialized checks cover a subset of conventions.
- Multipolygons support stitched and reversed ways, several shells, holes and islands. Empty roles are inferred from containment for geometry only. Explicit roles must agree. Touching or ambiguous rings require manual resolution. The editor and native Carto preview share this geometry for supported area styles. Boundary outlines can include separate labels and administrative members. Boundary semantics require manual review.
- Split, join and reverse update supported memberships together, including repeated route occurrences, explicit travel roles, via chains and the incident end of a turn restriction. The operation stops if a membership cannot be updated safely. Directional tags can prevent reversing. Disconnecting a way in a relation remains blocked.
- Routes and superroutes get advisory checks for endpoint gaps, nested travel order, explicit directions, common one-way rules and mode exceptions. For PTv2, the review checks whether stops and platforms precede path ways and whether stop nodes occur along the path in order. Route masters require routes of the same mode. Review branches, closed ways, access, platform pairing and actual service patterns manually.
- Turn restrictions require from and to ways and a shared via node or connected via ways. Multiple from or to ways require `no_entry` or `no_exit` respectively. Conditional rules are checked for clause structure, balanced parentheses and cardinality. Conditions, signs and the legal effect of vehicle exceptions require manual verification.
- Offline osmChange and direct-upload XML order creations and deletions by dependency. For Level0, temporary relation IDs can differ from the project to preserve creation order. The original project, member order and positive IDs are unchanged.

## Level0 handoff — offline export alternative

Export creates a new directory with `baseline.osm`, `edited.l0l`, `edits.osm`, `changes.osc`, `changeset.xml`, `REVIEW.txt` and `DATA-RIGHTS.txt`. Existing objects keep their versions. New objects use negative local IDs.

1. Open <https://level0.osmz.ru/> in a separate browser, not inside Polar Mapper.
2. Sign in to access file import. In a fresh editor, load `baseline.osm` using its XML file input and replace the editor contents. For new-only data the empty baseline is unnecessary.
3. Replace the Level0 editor text with the complete `edited.l0l` contents. Do not append to another edit session. Level0 v1.3 sorts new relations by ID. Comments in the text identify any reassigned temporary relation IDs. References in the text use those same IDs. Project and XML IDs stay unchanged.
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

- [x] Windows x64 MSVC build and tests. The [alpha.5 release workflow](https://github.com/c933103/PolarMapper/actions/runs/52068520031) passed 52 Rust tests, the licence checks and the published ZIP checksum.
- [x] Linux regression tests, Cargo.lock and dependency notices.
- [ ] Physical Windows mouse, display and graphics driver test. Automated tests cover v2 migration, snapping, shared nodes, rectangle geometry, undo, invalid edits and upload journal recovery. Still exercise the whole workflow with a real display, including rectangles, save and recovery.
- [x] Local Level0 v1.3 import, stored baseline, Level0L validation and osmChange generation for a synthetic mixed edit. Reproduction instructions below.
- [ ] Signed-in hosted Level0 session, conflict check and visual inspection of osmChange without uploading. Review nested deletions separately because Level0 sorts existing relation IDs itself.
- [x] Native NASA gallery, including 30 registered full frames.
- [ ] Independent current control for imagery alignment, geometry and permission to use each source.
- [x] General member editing, nested dependency ordering, multipolygon meshes and picking, supported way operations, route direction and PTv2 checks, conditional rule structure. See [relation tests](tests/relations.rs) and [editor tests](src/relation_ui.rs).
- [x] [Route tools](src/route_tools.rs) and [missing-member merge](src/member_download.rs) tested with synthetic data, including a headless preview frame, incomplete geometry, one-way exceptions, stale downloads and undo/redo.
- [ ] Live Overpass member retrieval, physical drag gestures and signed-in OSM operations need end-to-end verification.
- [ ] Complex routes, full condition evaluation, every specialist relation convention and full iD area and preset behavior remain outside automated coverage.

### Reproduce the local Level0 check

Use the [tested Level0 source](https://github.com/Zverik/Level0/tree/7c3c3fbe0679c20d3c3ad96d904b2c095884eb00) with original line endings and PHP CLI with DOM, XMLReader, SQLite3, gettext and mbstring. Run the font preparation script first. In PowerShell, from the source root, update the Level0 path as needed.

```powershell
$env:POLAR_LEVEL0_FIXTURE = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))).FullName
cargo test --locked --test relations
if ($LASTEXITCODE -ne 0) { throw "Fixture tests failed" }
php -d allow_url_fopen=0 tools/check_level0.php C:\Level0\www $env:POLAR_LEVEL0_FIXTURE
if ($LASTEXITCODE -ne 0) { throw "Level0 check failed" }
Remove-Item Env:POLAR_LEVEL0_FIXTURE
```

The test uses a new local SQLite database. It checks four creations, three modifications and three deletions, including nested relations, original versions, member order, repeated references and empty roles. It performs no OSM upload. Never submit the synthetic data.
