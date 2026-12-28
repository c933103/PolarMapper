# Polar Mapper

Polar Mapper is a native Windows x64 editor for OpenStreetMap around the North and South Poles. It uses polar projections so you can work in metres and choose which meridian points up. You can edit nodes, ways and relations offline, export a Level0 bundle or upload directly to OpenStreetMap.

[Download for Windows x64](https://github.com/c933103/PolarMapper/releases/download/v3.6.0-alpha.10/PolarMapper-3.6.0-alpha.10-Windows-x64.zip) · [Package checksums](https://github.com/c933103/PolarMapper/releases/tag/v3.6.0-alpha.10) · [All releases](https://github.com/c933103/PolarMapper/releases) · [Release notes](RELEASE.md)

<!-- Keep the introduction and quick start version-independent. Put changes for each release in RELEASE.md and update the download and checksum links above. Keep test procedures in TEST-REPORT.txt. -->

## Quick start

1. Extract the entire ZIP into a new folder. Keep `carto` beside **PolarMapper-x64.exe** and run the executable. This is a development preview.
2. The editor opens at the South Pole with local OSM data and a 2016 aerial photo of Amundsen–Scott Station. Both poles include offline map data. Only the South Pole includes photos and plans.
3. Choose **Skiway** in **Imagery** for the full 2014 photograph. To read the historical operations sheet separately, choose **2017 plan** and then **Map 3 • Full skiway**. Return to **Imagery** to edit.
4. To inspect a feature, press **V** and select it on the map or in **Objects**. To keep a tag change, choose **Apply tags**, then **Save as** to create a local project. Saving does not publish edits.

When the editor shows the local map’s last update time, choose **Refresh** to download current OSM data or **Cancel** to work offline. Use the pole selector in the toolbar to explore the North Pole. **Save before switching poles or replacing the map data.**

> The Antarctic ice sheet moves. The bundled photos and plans show historical positions. Check current positions, feature existence and permission to use each source before contributing to OSM.

## Guide

| Task | Where to start |
| --- | --- |
| Choose a dataset or resume work | [Map data and projects](#map-data-and-projects) · [Offline extracts](#offline-map-data) |
| Navigate and compare layers | [Map controls](#map-and-tag-controls) · [Photos and plans](#photos-and-plans) · [Imagery and alignment](IMAGERY.md) |
| Edit features | [Geometry and tags](#editing-geometry-and-tags) · [Relations](#editing-osm-relations) · [Routes](#reviewing-a-route) |
| Document and share edits | [Sources and dates](#dating-a-moving-feature) · [Source register](SOURCES.md) · [Review and export](#review-and-export) · [Sign-in and upload](ONLINE.md) |
| Build from source | [Windows build](#build-windows-x64) · [Architecture](#architecture-and-source-review) |
| Check usage terms | [Licence and data rights](#licence-and-data-rights) |

## Map data and projects

| Workspace | Projection | Bundled OSM coverage |
| --- | --- | --- |
| South Pole | EPSG:3031 | 89.10°S to 90°S, all longitudes |
| North Pole | EPSG:3413 | 89.98°N to 90°N, all longitudes |

**Open project** restores a saved project. **Import OSM** loads your own XML extract. Include object versions, all way vertices and relevant parent relations. **Bundled OSM** restores the packaged snapshot for the active pole after confirmation. Geometry editing is limited to 100 km from the pole.

**Save** records the project, including orientation, the selected sheet, photo and Carto settings and imagery offsets. Legacy mixed plan views open with the plan alone. Old plan offsets and transparency are ignored. Older projects open with 0° longitude up. Undo history lasts for the current session. **Recover** opens the automatic copy at `%LOCALAPPDATA%\PolarMapper\recovery.json`. The previous copy is kept as `recovery.bak-polar`.

You can open v2 HTML projects and v3 native projects as JSON. The editor converts v2 node positions back to WGS84 and preserves unchanged original coordinates, including longitude at the antimeridian and pole. Save in v3 format. Migrate v1 projects through the v2 reference app first.

### Refreshing OSM

The startup dialog shows whether the active map comes from the bundled extract or a validated local cache. **Last updated** is the OSM database timestamp in UTC. Copying a file or reopening the editor does not change it. The bundled North Pole extract records only a date.

**Refresh** starts a background download for the active pole. **Cancel**, Escape or clicking outside the dialog keeps the local map. Changing poles loads local data without a prompt or download. Use **Refresh OSM** at any time to request an update. Only public pole extents are queried.

A clean startup workspace can accept a refresh that covers the full area and preserves object versions. Open projects, imports, drafts, edits and undo history retain their original baseline. Inspect pending data in **OSM Carto**. To edit a fresh download, start with a clean workspace and check that the refresh covers the full area.

- **Overpass** queries the full area in the table above, including parent relations and their members. The timestamp is the database time.
- After an Overpass failure, **Request smaller OSM extract** checks the editing API limits and queries 30 sectors in sequence within 0.02° of the pole. The timestamp is the response date. The sectors can reflect different moments. A failed sector or inconsistent object cancels the batch. The narrower South Pole result is for comparison only and cannot replace the full-area cache.

### Offline map data

© [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Both extracts are from the production database on 21 December 2026. The dated snapshots stay fixed. The package includes XML copies for inspection.

| File | Area across all longitudes | OSM contents |
|---|---|---|
| South-Pole.osm | 89.10°S to 90°S | Six nodes including Amundsen–Scott, IceCube and the skiway. No existing ways or relations returned. |
| North-Pole.osm | 89.98°N to 90°N | Four nodes and two ways. The two river ways at exactly 90°N collapse to points in polar projection. They are unverified upstream data. |

The South Pole extract used [Overpass](https://overpass-api.de/api/interpreter) at 15:48:57 UTC with the query `[out:xml][timeout:60];nwr(-90,-180,-89.10,180);(._;>>;);out meta;`. All six objects also matched the [OSM map API](https://api.openstreetmap.org/api/0.6/map?bbox=-10,-90,0,-89.98) in 30 consecutive 12-degree longitude sectors between 90°S and 89.98°S. North used the same sector method from 89.98°N to 90°N. Matching IDs at shared boundaries were deduplicated. These extracts do not guarantee coverage of crossing ways without vertices in the box or later changes.

## Map and tag controls

| Action | Control |
| --- | --- |
| Pan | Middle-drag, hold Space and left-drag, or press **H** for Pan mode. |
| Zoom | Use the wheel over the map, pinch with two fingers, drag **Zoom**, or use **−** and **+**. Trackpads can also send Ctrl+wheel. |
| Rotate | Hold the right mouse button and drag horizontally. The dial beside **Zoom** shows the clockwise angle of the 0° meridian from screen up. |
| Reset orientation | Double-click the dial to put 0° longitude at the top at either pole. |
| Select | Press **V** and click a feature. Ctrl-click to add or remove features from the selection. |
| Draw | **P** point, **L** line, **A** area, **R** rectangle, **I** insert vertex. Enter finishes a line or area. Esc cancels drawing. |

**Names** shows local and Japanese names together by default. Choose either language, Arabic, Korean, Southern Min or another nonempty `name:*` key in the data. Missing translations fall back to the local name. **Objects** searches across languages. Changing the display language leaves tags intact.

Map labels and tag previews use Windows fonts and text shaping, with bundled Noto, GNU Unifont and Unifont Upper as offline fallbacks. Some characters and sequences can still lack a suitable font. The tag editor keeps the original text alongside the shaped preview. It does not normalize stored tags. External Mapnik renders use their own fonts.

## Photos and plans

| To see | Choose |
| --- | --- |
| Station detail | **Station** for a close view. The default NASA IceBridge frame `#04440` from 26 October 2016 stops short of the far end of the skiway. |
| Full skiway and turnaround | **Skiway** for frame `#04311` from 26 October 2014. **Snow contrast** brings out faint tracks. **Swap** returns to the previous image. |
| Other photographs | **Reference** to change images, **Full frame** or **Fit reference** for the whole image, and **CAMBOT / USGS photos** for 29 built-in unregistered views and optional photos. |
| Station and operations plans | **2017 plan**, then [Map 4 • Station](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf) or [Map 3 • Full skiway](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf). **Fit plan** shows the whole sheet. |

**The 2017 plan is read-only.** Pan, rotate, zoom or switch sheets. While the plan is open, imagery, OSM data, editing and source tagging are disabled. A red warning remains visible. Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now.

The 42 DMS layers use the 2016 NASA flight and overlapping photographs for alignment. No plan landmarks or ice movement corrections are used. Check earlier projects’ photo offsets and edits before uploading. Registration checks near the station do not establish accuracy at the frame edges. See [all 73 image views and both plans](IMAGERY.md) for dates, coverage and placement methods.

### Compare and align layers

1. Select **Imagery**, turn on **Overlay** and toggle **OSM Carto**. Adjust the imagery and Carto opacity. Turn off **Overlay** to switch between single views.
2. Choose **Align imagery** and select a visible photo or imported layer. Left-drag it, enter X and Y in projected grid metres, or use the arrows with a chosen **Step** to nudge it relative to the screen. OSM coordinates stay fixed.
3. **Reset offset** resets only the selected layer. **Done** or Esc ends alignment. For each imported layer with a nonzero offset, record the basis for the adjustment in **Offset evidence** before export or upload.

For the optional South Pole gallery, extract the **polar-photos** folder beside the executable or select it under **CAMBOT / USGS photos → Open photo pack folder…**. The gallery checks each file against the packaged SHA-256 list on opening. Use **Previous** and **Next** to compare historical views. These 105 NASA browse images and 17 USGS scans are for visual inspection only.

**OSM Carto** shows the latest download or the unedited baseline in the active polar projection. The built-in preview uses a subset of the style rules. [Local Mapnik setup](carto/README.md) enables the full upstream stylesheet for the viewport. Neither view requests Web Mercator tiles. Carto is a read-only comparison and cannot provide independent imagery credits.

## Editing geometry and tags

### Tags

In Select mode, click one feature or choose it in **Objects**. In **Tags**, edit either the **Key** or **Value**, click **+ Add tag** for a blank row or **×** to remove one. Use **Apply tags** to commit the draft locally or **Revert tags** to discard it. Undo reverses applied edits. Use **Raw key=value** for bulk editing. If you also changed a relation’s members, apply both together.

The editor includes polar presets. Local iD preset JSON can add concrete tag sets (not the complete iD form/translation/geometry-filter system). Closed ways are not automatically areas. A conservative classification uses known tags or explicit `area=yes`, with `area=no` overriding. This is not yet the full iD classification table.

### Drawing and moving features

- To draw a rectangle, click twice to set the length and orientation, then a third time to set the perpendicular width.
- Reuse a vertex by clicking it while drawing. Click a segment to insert a new shared node into all ways referencing that same pair of consecutive node IDs, including reversed occurrences. Alt bypasses snapping. 45° snapping is optional and operates in projected coordinates, not raw latitude/longitude. Free geometry and edge-based geometry are resolved as one transaction at finish. A point snapped to an existing vertex selects that vertex, not a new copy. New standalone objects need meaningful tags before export.
- Drag a selected node or way to move it. Shared nodes move all their parent ways. A selection of several objects is translated using a deduplicated node set. For movements affecting unselected known parents, explicitly enable `Allow connected geometry to move`. The numeric transform panel translates in grid metres, rotates in degrees and scales around the unique-node centroid. The red cross at the exact geographic pole is independent of the ice sheet. Grid/ground scale is displayed at the cursor.

### Way operations

- **Merge** two nodes. Conflicting tags, ambiguous relation memberships, restrictions or degenerate ways block the merge.
- **Split** a way at a selected interior node or **Disconnect** it at a shared node. Some way-wide quantity tags block splitting. A relation member may be disconnected only at a safe interior crossing.
- **Extend** a way by selecting it and an endpoint, adding vertices and pressing Enter. The way keeps its ID. **Join** requires two open ways with identical tags meeting end-to-start.
- **Straighten** projects intermediate vertices onto the endpoint segment and rejects reordering or collapse. **Square** fits a four-corner closed way to an oriented rectangle.
- **Reverse** checks for directional tags and unsupported membership changes. Operations stop if membership changes are ambiguous. Existing nodes referenced by ways or relations cannot be deleted. The editor retains existing untagged orphan nodes.
- For a multipolygon made of outer ways, select its ways and click **Multipolygon**. For holes or mixed roles, use **New relation** to enter all roles before validation. Select a relation in **Objects** or use **Open parent**. See [relation editing and limitations](#editing-osm-relations).

## Editing OSM relations

1. Select members in order with Ctrl-click and choose **New relation**. You can also start empty. Pick a common type or enter your own `type=*` and tags. Choose **Add to relation** to append a selection to an existing relation.
2. Search by object type, ID, name or tag. Nodes, ways and relations can all be members. Edit roles freely, drag rows or move them by number or arrow, reverse a range, duplicate, replace or remove entries. **Edit as text** accepts one member per line, such as `way 123 outer`. Empty roles and repeated members are preserved. Check the order before saving.
3. Use **Create relation** or **Apply relation** to save the tags and member list together. Undo reverses that transaction. **Cancel** discards the draft. Use **Objects**, **Open parent** or **Browse saved members** to navigate. **Edit relation** reopens the member table. **Duplicate relation** starts an independent copy with the same member references.
4. Select a relation to highlight its nested members. Click inside a multipolygon to pick it where no node or way takes precedence. A hole is excluded from that relation's hit area. Use **Objects** for overlaps.
5. Run **Validate** before export. Review the generated osmChange, especially the membership order of route variants and restrictions. The primary Overpass refresh requests ancestors and their descendants recursively. Parent lists only describe loaded data. An import, a cache or the fallback API can lack context.

### Reviewing a route

1. Choose **Edit relation**. The small polar map in the editor uses the current draft. Click a member name to zoom to it, or choose a numbered occurrence from **By role**. Repeated ways have separate positions. **Show whole relation** resets the view.
2. Use **Next gap**, **Previous gap** or **Zoom to gap**. The preview highlights both sides of a suspected break in the direct way sequence. For a nested route, open the child to repair gaps within it. **Connecting ways** lists up to 30 loaded single ways that reduce the number of breaks. Check access, mode and service before clicking one to insert it.
3. Use the **Rows** fields to choose a range. **Sort chain** orders complete open path ways by connectivity, including direction constraints. It keeps stops and platforms in place and prefers fewer breaks, then less movement. **Find orders** suggests up to 32 connected alternatives for 2–96 path ways, including loops, branches, repeated ways and roundabouts. Select an order by its original row numbers. Narrow the range if the search reaches its limit. Download missing geometry first. **Reverse rows** changes list order while retaining roles. Check direction tags separately.
4. Drag a member onto another row, use the arrows or type a new position. **Insert before** and **Insert after** set the insertion point for the search results. **Append instead** returns to adding at the end. No route repair is saved until you apply the draft.
5. For incomplete data, use **Download … missing** for the list or just the chosen range. This sends missing public IDs to Overpass and requests their descendants. A batch is limited to 1,000 IDs and 12 MiB. A conflict with an existing baseline object or a locally deleted dependency rejects the batch. The additional reference data remains available through undo, redo and cancelling the draft. Save the project to retain that context. No edits are uploaded by this command.

### What the checks cover

- General checks cover type, nonempty membership, roles, missing direct members, cycles, versions and referenced deletions. A custom relation can have any type. Specialized checks cover a subset of conventions.
- Multipolygons support stitched and reversed ways, several shells, holes and islands. Empty roles are inferred from containment for geometry only. Explicit roles must agree. Two exterior rings can meet at one shared node. Overlapping edges, touching holes and ambiguous junctions require manual resolution. Use **Aerodrome perimeter** to start a multipolygon with `aeroway=aerodrome`. The editor and native Carto preview share this geometry for supported area styles. Boundary outlines can include separate labels and administrative members. Boundary semantics require manual review.
- Split, join and reverse update supported memberships together, including repeated route occurrences, explicit travel roles, via chains and the incident end of a turn restriction. The operation stops if a membership cannot be updated safely. Directional tags can prevent reversing. Disconnect protects endpoints, stops, tagged nodes, nested relations, restrictions and junctions shared by fellow members.
- Routes and superroutes get advisory checks for endpoint gaps, nested travel order, explicit directions, common one-way rules and mode exceptions. For PTv2, the review checks whether stops and platforms precede path ways and whether stop nodes occur along the path in order. Route masters require routes of the same mode. Review branches, closed ways, access, platform pairing and actual service patterns manually.
- Turn restrictions require from and to ways and a shared via node or connected via ways. Multiple from or to ways require `no_entry` or `no_exit` respectively. Conditional rules are checked for clause structure, balanced parentheses, cardinality, common clock ranges and measurement comparisons. Conditions, signs and the legal effect of vehicle exceptions require manual verification.
- Offline osmChange and direct-upload XML order creations and deletions by dependency. For Level0, temporary relation IDs can differ from the project to preserve creation order. The original project, member order and positive IDs are unchanged.

## Dating a moving feature

1. Show only the layers you use. The editor assumes that visible, dated references covering the edited location were used. Switch off unrelated layers. Carto is a read-only comparison of OSM data and is excluded from imagery credits. An overlay keeps the editable objects above the visible layers.
2. **Attach source and date to edited features** is enabled by default. It fills `source` and `source:date` for edits, including tag-only edits. New or moved points and edited way geometry also receive `source:geometry` and `source:geometry:date`. For overlays, the semicolon-separated dates follow source order. Photography uses the image date. The plan cannot supply a source or date. The checkbox controls feature tags only.
3. Bare way vertices are skipped. All vertices must be covered for a per-feature credit. Transparent pixels are excluded. Conflicting existing tags are preserved. Review those manually, or use the source buttons in **Edit sources** to replace a pair in the draft before applying it. Undo reverses the edit and its automatic credits.
4. Keep the same object when its identity continues. Do not create annual duplicates. The editor leaves `start_date`, `check_date` and `survey:date` alone. Review current position, dates and source permissions independently.

### Changeset fields

Enter your own **Changeset comment**. Successful edits add relevant visible sources to **Changeset source** and **Imagery used**. Opening a layer alone adds no credit. **Include visible imagery** adds credits even before the first edit and preserves manual entries. Repeated clicks do not duplicate credits. In overlay mode the toolbar shows which visible sources are already included.

Remove unused entries, including any sources obscured by imported imagery. Add evidence from separate photos manually. Keep private paths, credentials and tokens out of public tags. The feature-level checkbox does not disable changeset credits.

Uploads, Level0L and the accompanying `changeset.xml` use the same `created_by`, `comment`, `source` and optional `imagery_used`. The XML is the changeset creation document. `changes.osc` contains the object edits and editor generator. Keep these together. Other upload tools may overwrite changeset tags. Review the tags before submission. Fields are limited to 255 characters each. No silent truncation. Projects retain these fields and the selected background. Confirmed uploads start the next edit with fresh fields.

## Review and export

1. Apply any pending changes and choose **Validate edits**. Structural errors block export. Duplicate positions and some same-layer crossings produce warnings. Validation cannot detect every problem.
2. Check source permissions, dates, current positions, GNSS offsets, duplicates and parent relations. Review the changeset fields and confirm the review checkbox. Loading test imagery blocks export. After further edits, review again and create a fresh export.
3. Choose **Export Level0 bundle** to write local files or **OSM account / upload** for direct submission. The offline export makes no OSM API requests.

### Sign in on your phone

For direct upload, choose your server in **OSM account / upload**. The development server is the default. Development and live OSM use separate accounts and client IDs. Expand **First use** to register a public client ID, then choose **Sign in by QR**. Follow [account setup, upload and interrupted upload recovery](ONLINE.md). Live sign-in and upload still need end-to-end verification.

### Level0 handoff

Export creates a new directory with `baseline.osm`, `edited.l0l`, `edits.osm`, `changes.osc`, `changeset.xml`, `REVIEW.txt` and `DATA-RIGHTS.txt`. Existing objects keep their versions. New objects use negative local IDs.

1. Open <https://level0.osmz.ru/> in a separate browser, not inside Polar Mapper.
2. Sign in to access file import. In a fresh editor, load `baseline.osm` using its XML file input and replace the editor contents. For new-only data the empty baseline is unnecessary.
3. Replace the Level0 editor text with the complete `edited.l0l` contents. Do not append to another edit session. Level0 v1.3 sorts new relations by ID. Comments in the text identify any reassigned temporary relation IDs. References in the text use those same IDs. Project and XML IDs stay unchanged.
4. Validate, Check for conflicts, and inspect Show osmChange. Confirm only the intended changes, original versions and references occur. Review the companion `changes.osc` independently, but do not assume the `.osc` or edited XML is interchangeable with the paired Level0 baseline workflow. Resolve conflicts and upload manually in Level0.
5. After upload, start from a fresh extract. Never upload the same export twice.

Format reference: <https://wiki.openstreetmap.org/wiki/Level0L_(format)>.

## Licence and data rights

The editor uses the **Polar Mapper Community License 1.1**. Read the [licence](LICENSE) and [notice](NOTICE). Map output, OSM data, imagery and third-party components have separate terms. See [data rights](DATA-RIGHTS.txt) and [third-party notices](THIRD-PARTY.md).

ASMA 5 [Map 3](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf) and [Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf), 3 April 2017. © [Antarctic Treaty Secretariat](https://www.ats.aq/e/copyright.html). United States Antarctic Program and Environmental Research & Assessment. Polar Mapper renders the complete GeoPDF pages as PNGs at 480 dpi and places them in EPSG:3031. Under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) you may freely redistribute and adapt them with attribution, a licence link and an indication of changes. Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now.

## Build (Windows x64)

Install Python 3.11 or newer, [Rust via rustup](https://rustup.rs/) and the Visual Studio C++ Build Tools with MSVC x64 and the Windows SDK. Use a fresh checkout with no existing `dist` directory. Run this command in PowerShell from the repository root.

```powershell
.\build-windows-x64.ps1
```

The script checks licences, prepares and verifies fonts, installs the x64 MSVC target, runs the locked Rust tests and builds `dist\PolarMapper-x64.exe`. It checks the staged package against the source notices. The first build needs Internet access for dependencies. Run `python tools/prepare_fonts.py` before invoking Cargo directly.

See the [test report](TEST-REPORT.txt) for test coverage and known limitations.

## Additional project imagery and displacement

The built-in reference catalogue is independent of the following project layers. It is loaded by src/reference.rs.

`assets/embedded-imagery.json` is a **list** of v2-compatible georeferenced image packages. Its contents are included at compile time. Multiple images and acquisition dates per pole are supported. At runtime each image is decoded and divided into at most 2048px GPU textures in local memory. Source, license, date, original files and hashes are retained. The same individual JSON raster packages can also be opened after building the app. Layer opacity/visibility and X/Y displacement are separately adjustable. Nonzero offsets require documentary evidence. Offsets move imagery only, not OSM geometry.

The bundled NASA gallery photos work offline. To build an additional layer from a separate original GeoTIFF, verify permissions and registration, replace the permission placeholder and run the following from the source directory.

```powershell
python -m pip install -r tools/requirements.txt
python tools/bundle_imagery.py DMS_1781712_04440_20161026_19535363.tif --source "NASA IceBridge DMS V1 04440, doi:10.5067/OZ6VNOPMPRJ0" --date 2016-10-26 --radius 1500 --resolution 1 --license "REPLACE WITH VERIFIED PERMISSION" --out additional-layers.json --package south-pole-imagery.json
# To preserve earlier dates / add a second mosaic, include --append.
```

The builder requires native EPSG:3031 (or `--pole north` EPSG:3413), limits raster size, crops to the specified radius, retains masks and file hashes, and writes the embedded resource plus an optional standalone package. The quoted license above is an example, not a claim about an uninspected file. Retain source citation and verify the actual rights. A historical photograph is not proof that a structure survives today. Derive displacement from measured GNSS/survey data. Do not apply an assumed average shift. CC0 or properly cleared tracing-compatible imagery only.

## Architecture and source review

The native application uses Rust, egui, eframe and wgpu with DirectX 12. It requires a compatible Windows graphics driver. The optional portable authentication browser is a separate component.

`src/geometry.rs`: polar projection and metric geometry (derived from the v2 mathematics). `src/model.rs`: typed entities, shared references, atomic edit transactions, graph snapshots, undo/redo, validation. `src/osm_io.rs`: XML and paired Level0L handoff. `src/project.rs`: v2 migration, v3 persistence, local raster validation. `src/main.rs`: native UI, canvas, snapping, selection, texture management, diagnostics. `assets/`: embedded raster manifest and curated presets. `tools/`: acquisition and packaging tools. `reference/`: previous working HTML implementation for behavioral comparisons.

The editor uses iD-style typed identities and snapshots. The small datasets let it clone the entire graph for each transaction. Projected geometry, angle snapping and atomic operations draw on JOSM. Go Map!! informed the precondition checks. See [third-party notices](THIRD-PARTY.md).
