# Polar Mapper 2.0

**Licensing:** This historical prototype's first-party code and documentation are offered under [Polar Mapper Community License 1.1](../LICENSE); see [NOTICE](../NOTICE). Imported imagery and OpenStreetMap data retain their separate rights.

A small, offline polar OSM editor. It edits a shared graph of OSM nodes and ways in EPSG:3031 (South Pole) or EPSG:3413 (North Pole), and exports WGS84 data for review and upload in Level0. It does not authenticate to, query, or upload to OSM. No web tiles, external dependencies at runtime, or browser extension.

**Release limitation:** Real South Pole imagery is not bundled. The actual NASA GeoTIFF download is still blocked. Do not trace the projected grid or substitute a photograph with guessed geographic coordinates.

## Start and edit

Open `polar-mapper.html` in a desktop browser. Select the pole and load a *current, unedited* local OSM XML extract containing complete way nodes and relevant parent ways/relations. Obtain that extract separately, using a tool that can supply metadata (`out meta` in Overpass). No network access is performed by this editor. For example, a query to run in an external Overpass tool (not the editor) for the South Pole could begin with:

```overpass
[out:xml][timeout:60];
nwr(-90,-180,-89.96,180)->.local;
(.local; <;)->.parents;
(.local;.parents;>;);
out meta;
```

Review results and dependencies; this is not a guarantee of complete parent context. If an extract is too broad, obtain a smaller one with relevant dependencies using IDs. Nodes outside the 100 km editing domain are skipped; incomplete ways remain dependency records, not drawable geometry. Missing version metadata blocks modification and export of existing objects. Do not treat an old extract as current. The editor has no server-side conflict detection.

- Select a node or way on the map or in the object list. Drag a selected node or vertex to move that node. Drag a selected way's interior or edge away from a vertex to translate the entire way. Connected ways follow their shared nodes. A confirmation is shown for shared or relation-member node movements.
- Draw a line or area by clicking nodes/positions and pressing Enter or Finish. A blue ring shows a snap candidate. Clicking an imported or newly created node reuses its ID, not a coincident duplicate. Hold Alt or disable snapping to avoid reusing it. To attach at a position between existing way vertices, select the way, use Insert vertex (I), click a segment, then draw the new way from that node. This edits the original way's node references. Point mode also selects an existing node when snapped. Rectangles may depart slightly from right angles when snapped to existing vertices.
- Set or update tags in the inspector and click Apply tags before changing selection. Undo/redo restores the graph, including shared-node geometry and deletions. Deleting a known referenced node or relation member is blocked; unseen parent references may still exist. New untagged orphan vertices are cleaned up when their new way is removed. Existing untagged nodes are never silently removed when deleting a way.
- Save project JSON to retain imagery, graph, baseline versions, offsets, and source. A v1 project can migrate new drawings, but its old read-only references did not contain adequate version metadata; those references are not migrated. Start a fresh v2 workspace with current OSM data for existing-object edits.

Purple = unchanged imported; teal = new; orange = modified or selected. All ordinary nodes, including untagged way vertices, are available for snapping. A changed node can move a way without changing the way's own node-reference list or version; such a way does not need an unnecessary modification record.

## Level0 handoff

1. Review tags, source/date, current object existence, displacement, duplicates, parents and positions. Complete the review checkbox.
2. **For existing objects:** export `polar-<pole>-baseline.osm` and `polar-<pole>.l0l`. In a fresh [Level0](https://level0.osmz.ru/) session, use its XML file input and Replace data in editor to load the baseline. Replace the editor text with the complete exported Level0L text, retaining its versions. This gives Level0 the original state to compare against the modified state. Level0L distinguishes creations by negative IDs and deletions by minus-prefixed headers; the original version is included for existing objects. The source and changeset comment are in the Level0L output.
3. For new-only edits, a Level0L export can be pasted directly into a fresh editor; the XML export is another option. The `-edits.osm` export is standard JOSM-style OSM XML with version metadata and modify/delete actions. It includes unchanged node dependencies referenced by changed/new ways, but omits unrelated unchanged objects. For modifications prefer baseline+Level0L rather than assuming Level0 will correctly reconstruct the original state from edited XML alone.
4. Use Level0's Validate, Check for conflicts and Show osmChange before upload. Confirm that only intended objects and versions appear. Resolve all conflicts externally. If Level0 interprets a file differently, do not upload it. Live Level0 handoff has not been tested in this environment; exported file structure and Level0L syntax have been tested offline against the documented format.
5. Manually upload in Level0 only. Afterwards start from a fresh extract. Never re-upload the same export.

Existing relation records are used as dependency context only; relation creation/modification, editing complex multipolygons, relation geometry editing, splitting/merging ways, and server-side conflict resolution are outside the editor's narrow scope. Validation rejects degenerate or self-intersecting drawn areas. Some complex valid OSM geometries may need editing in Level0 instead.

## Imagery acquisition and embedding

Recommended source: [NASA IceBridge CAMBOT L1B Geolocated Images V2](https://nsidc.org/data/iocam1b/versions/2), DOI [10.5067/B0HL940D452L](https://doi.org/10.5067/B0HL940D452L). NSIDC describes orthorectified GeoTIFFs in native EPSG:3031 and EPSG:3413. NASA's [Science Data Licenses](https://science.data.nasa.gov/about/license) policy licenses unrestricted NASA-led mission data CC0 unless a file has specific restrictive notices. Retain source attribution and check the actual metadata/rights before distribution or tracing. NSIDC expressly requires a dataset citation. See [OSMF licence compatibility](https://osmfoundation.org/wiki/Licence/Licence_Compatibility).

NASA documents a direct overflight and photograph of Amundsen–Scott Station in its [5 November 2018 article](https://science.nasa.gov/blogs/earth-expeditions/2018/11/05/compasses-get-quite-unhappy-when-every-direction-is-north/). The public article's photograph is not the georeferenced file. Other NASA DMS flights include 26 October 2016 (flight 17-817-12) and 4 November 2010. The public photos have no verified geotransform and are not replacements for the archive products.

1. Install builder dependencies: `python -m pip install -r requirements.txt`. For acquisition install `earthaccess` separately.
2. `python fetch_icebridge.py` searches NASA CMR and writes a granule manifest; inspect the candidate footprints. `python fetch_icebridge.py --download` downloads via normal Earthdata Login. `--only` can restrict the download to selected exact granule IDs/names. The default search is the South Pole flight of 2018-11-03. For an alternative use `--collection DMS --date 2016-10-26` (check actual georeferenced coverage). For other dates/poles adjust flags. This script is not used by the runtime editor. Its live acquisition is untested. The official [NSIDC data access tool](https://nsidc.org/data/data-access-tool/IOCAM1B/versions/2) is another route. The old on-premises archive was retired on 11 September 2025; use the current Earthdata Cloud catalog, not legacy URLs.
3. Inspect the actual frames, rights and date. For a building-level mosaic choose the resolution that the imagery supports and a tightly cropped area. Example, once frames are available and rights checked:

```sh
python bundle_imagery.py icebridge-frames/*.tif --date 2018-11-03 --radius 1500 --resolution 0.5 --license "CC0; NASA-led mission data; source citation retained" --out polar-mapper-bundled.html --package south-pole-imagery.json
```

The builder mosaics native projected GeoTIFFs into a local PNG with geographic bounds, transparent uncovered areas, original file names and SHA-256 hashes. It embeds this raster directly in a single HTML file; no runtime network requests are necessary. Its default crop is 5 x 5 km, default resolution 0.75 projected m/px, and max size 60 megapixels. It rejects inputs with an unexpected CRS. Preserve separate acquisition dates as separate mosaics. For north use native EPSG:3413 files and `--pole north`, setting the corresponding date and source.

A source raster from 2018 is not a current map. Station infrastructure moves with the ice sheet. The geographic pole remains fixed at projected (0,0). Apply a measured horizontal image displacement using the X/Y offsets, based on dated GNSS or survey control. Record evidence, do not guess a displacement from average ice speed, and verify that each feature still exists. The offsets affect imagery only, not OSM geometry. Display lengths are projected metres, not ellipsoidal ground metres.

### Acquisition attempts in this release

- Direct HTTPS requests for NASA CMR granules, NSIDC data documentation and archive, PGC, Wikimedia, and the ASMA map failed DNS resolution in the build environment.
- CMR granule JSON could not be accessed through web retrieval, and the binary download tool could not retrieve it.
- Public NASA 2018 CAMBOT preview and 2010 DMS photograph were viewed through web retrieval, but binary download attempts failed. The previews would in any case require independent geographic registration.
- NSIDC confirms that accessing the proper CAMBOT GeoTIFFs requires a free Earthdata account. No authenticated download was completed. Neither actual footprints nor additional per-file restrictions have been verified.
- The original USAP and ASMA map/survey rights remain unverified for OSM tracing. Do not bundle them as a cleared basemap. No imagery bytes were acquired, and no synthetic or restricted imagery is shipped.

## Verification and source

`build_editor.py` reconstructs the single HTML file from `_html.txt`, `_base.js`, `_graph.js`, `_helpers.js`, `_draw.js`, and `_ui.js`. The project source is licensed under the [Polar Mapper Community License 1.1](../LICENSE) (imagery is governed by its own license). The editor itself needs no Python. `test_mapper.py` requires Playwright, Chromium, pyproj, rasterio, numpy and Pillow. It exercises 120 projection cases compared to PROJ, existing node reuse, shared node movement, whole-way movement, vertex insertion, existing tag edits, parent relation safeguards, undo/redo, baseline and edit XML, Level0L export, project round-trip and new object drawing. It creates a synthetic raster only in a temporary directory for testing the bundler and test-export guard. All tests passed without browser runtime errors or HTTP(S) requests. Live imagery acquisition and live Level0 import/upload have not been verified. No OSM data was uploaded.
