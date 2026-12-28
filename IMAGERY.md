# South Pole imagery • Polar Mapper 3.6

## Skiway coverage

The 26 October 2016 station frame #04440 stops before the far end of the Jack F. Paulus Skiway. The **Skiway** shortcut selects the complete 26 October 2014 NASA IceBridge DMS L1B #04311 frame in the existing catalogue. Its optional **Snow contrast** display stretches brightness around the median green channel of nontransparent pixels. The original TIFF, transparency mask and image registration remain unchanged. Frame #01211 from 10 November 2010 offers a second historical view of the strip.

In **2017 plan**, **Skiway** selects Map 3 alone. Switch to **Imagery** to work with photos or edit OSM. The plan stays separate from photos, imported rasters, Carto and all editable features.

## South Pole ASMA 5 management plan

Both sheets are dated 3 April 2017 and accompany [Measure 8 (2017)](https://www.ats.aq/devAS/Meetings/Measure/651). © [Antarctic Treaty Secretariat](https://www.ats.aq/e/copyright.html). Credits on the sheets identify the United States Antarctic Program and Environmental Research & Assessment, ASC CAD Survey 2016/17 and ERA (February 2017).

Polar Mapper distributes the full-page PNG renderings under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) based on the Secretariat’s general notice. Redistribution and adaptation are free with attribution, a licence link and a statement of changes. See [DATA-RIGHTS.txt](DATA-RIGHTS.txt). **Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now.** Both sheets are read-only and cannot be aligned manually, overlaid or credited automatically.

| Original GeoPDF | Map ID | Full PNG | Original PDF SHA-256 |
|---|---|---|---|
| [Map 3 • Operations Zone](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf) | 10069.013.12 | 4080 × 5280 | `145a51896236474aeb2dbbc7e7acf546a030d1f2abd0895923e2539ae44d077e` |
| [Map 4 • Amundsen–Scott South Pole Station](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf) | 10069.014.15 | 5280 × 4080 | `9ca1fd969eacf0a43c1e36a4aed7872bc60e07bb5988503587ff23d993fa3e86` |

Poppler rendered the complete pages at 480 dpi with `pdftoppm -r 480 -png -singlefile`, retaining legends, scales and credits. The application verifies each PNG before display. The original PDFs are only needed for offline verification with `python tools/check_plans.py PATH_TO_PDFS` after installing `tools/requirements.txt`.

For each page, the four GeoPDF viewport corners are projected into EPSG:3031. Averaging opposite edge positions gives an axis-aligned scale and origin, extended to the page edges. The printed geographic South Pole cross and scale bar independently check this placement. The ceremonial pole, buildings, photos and OSM features do not enter the calculation.

| Sheet | Largest corner residual | Distance of printed cross from (0, 0) | Printed bar | Scale difference after projection correction |
|---|---:|---:|---:|---:|
| Map 3 | 0.131 m | 1.566 m | 1,000 m | +0.117% |
| Map 4 | 0.287 m | 1.593 m | 500 m | +0.110% |

These figures measure internal agreement on the sheets. They do not establish ground accuracy or current positions.

## Manual imagery alignment

Offsets translate a reference photo or imported raster in the local grid. They affect display, fitting and source coverage. Rotating the view leaves the saved offset fixed relative to the ground. Verify offsets against reliable controls, especially when opening a project saved under an earlier calibration. A translation cannot correct rotation, scale or ice motion. Old plan offsets and opacity settings are ignored.

## Offline images

Alongside the two plan sheets, the app embeds 73 image views. They open offline without a NASA account. The default station image is the complete DMS L1B frame 04440 from 26 October 2016.

| Instrument | Dates | Views | Display |
|---|---|---:|---|
| DMS L1B v1 | 4 and 10 Nov 2010, 26 Oct 2014, 26 Oct and 15 Nov 2016 | 30 | Complete original GeoTIFFs, 8 + 10 + 5 + 5 + 2 frames |
| NASA DMS detail | 4 November 2010, 26 October 2014, 26 October 2016 | 3 | Native JPEGs shown on rotated map overlays at approximately 1.46, 2.71 and 1.13 grid metres per pixel respectively |
| IceBridge DMS | 4 and 10 November 2010, 26 October and 15 November 2016 | 9 | Approximate map overlays from 800-pixel-wide browse JPEGs, roughly 9.5 to 14.7 grid m per pixel |
| IceBridge CAMBOT v1 | 4 and 10 November 2010 | 9 | Original JPEGs and sidecar camera records |
| IceBridge CAMBOT L0 | 3 November 2018 | 3 | Original JPEGs, unregistered |
| USGS TMA via PGC | 5 Dec 1957, 9 Feb 1980, 11 Jan 1989 | 17 | Vertical previews, unregistered |
| Terra MODIS | 15 December 2025 | 1 | Regional true color, 256 grid m per pixel |
| NOAA-20 VIIRS | 10 December 2026 | 1 | Regional true color, 256 grid m per pixel |

## Compare two dates

1. Choose a map image from **Reference**. Use **Full frame** or **Fit reference** for an overview and **Station** for station detail. The same photo transform extends out to the edges. Accuracy near the edges is unverified. The map stays at the same position and scale when you change sources.
2. Select another image and click **Swap** to alternate. Use **Opacity** to adjust the background. Your project layers draw over this background and have their own opacity sliders under **Imagery layers**.
3. Open **CAMBOT / USGS photos** to compare another camera alongside the map. L1B CAMBOT times are taken from the camera records, which specify separate GPS time offsets. Raw CAMBOT uses catalogue times. USGS dates are from the index. These photos have no map transform.
4. Select **Off** to hide the background. Projects retain the reference and opacity. Switching to the North Pole clears the background.

## What the imagery can establish

The photos are historical. Ice drift, snow accumulation and construction can change positions. Check independent contemporary control before tracing. The editor records displayed imagery for changeset review. This does not establish permissions, positional accuracy or current existence.

The **Source** menu gives image credits and links. The app embeds the complete original GeoTIFFs. Nine large files have two source parts (.tif.0 and .tif.1). The editor joins those bytes in order and checks the original SHA-256 before decoding. No manual assembly is required. Pure black padding is transparent. Map tiles are at most 2048 pixels on each side. The separate photo viewer reduces display textures to the smaller of 2048 pixels and the GPU limit, retaining the aspect ratio. The source package includes the JPEGs.

## Registration of 30 original frames

The GeoTIFF placement and the flight-based fit disagree. Across frames, median differences at matched positions range from 181 to 502 grid metres for 2010, 2,473 to 5,367 for 2014 and 85 to 387 for 2016. The 2014 files report about 0.098 grid metres per pixel while matching suggests about 1.72. These are differences between two placements. Neither establishes ground truth.

The working placement is a per-frame affine fit to the corresponding year's gallery photo using bidirectionally matched SIFT features. One of four 120 m grid cell classes is reserved before fitting. If there are fewer than six checks, whole additional cells are reserved in coordinate order before fitting. RANSAC uses a 7 m threshold. Each fit needs 18 inliers spanning 400 m in both axes, at least six withheld matches, a median residual at most 6 m and at least 60% under 12 m. No OSM geometry is used.

Across 1,110 withheld matches, the pooled median difference is 1.37 grid metres and 1,016 are below 12 m. Frame medians range from 0.31 to 3.48 m. Large outliers remain, including a 7.55 km mismatch. The measurements include false feature matches, correlated patches and changes between dates. They assess local agreement with the gallery reference only. Absolute accuracy is limited by the other errors described below. Do not project a current position from this fit.

See archive-registration.json for the original and fitted transforms, zero crop offsets and individual residuals, and archive-manifest.json for the companion data files. The camera reports and flight lines are supplied for review. No new camera model or differential navigation solution is claimed.

## Calibration and evidence

All 42 DMS overhead layers use one fixed historical frame around Amundsen–Scott. **Ice movement is excluded**. Comparing layers helps identify corresponding features. It cannot show the actual displacement of the station. No OSM objects were used for calibration. Their coordinates and the input images are unchanged.

### What the flight itself tells us

NASA publishes the [26 October 2016 flight summary](https://asapdata.arc.nasa.gov/dms/flight_html/1781712.html) and [frame markers](https://asapdata.arc.nasa.gov/dms/kml/1781712_DMS_Frame_IDs.kmz). Frames 04439 and 04441 are 16 seconds apart. The projected distance between their aircraft markers is 3,301.37 grid metres. Fifty overlapping image patches passed forward and reverse matching. The median ratio of flight distance to image displacement gives an estimated 1.128 grid metres per pixel in the detailed 2016 JPEG. The 10th and 90th percentiles are 1.122 and 1.146. These are sample statistics from partly overlapping patches. They are not a confidence interval.

This scale estimate assumes sufficiently similar viewing directions over the short pass and a locally flat surface. The calculation uses the relative sampling of the preview rasters and a fitted transformation to the detailed photo. It does not place the JPEGs at the centres of catalogue rectangles. Camera attitude, perspective, changing height and terrain can still introduce error. Aircraft markers give aircraft positions. The [IceBridge processing guide](https://nsidc.org/sites/default/files/iodms1b-v001-userguide_1.pdf) explains the additional data needed for rigorous geolocation. The gallery registration predates the separate TIFF fit.

### Absolute orientation and position

The direction of motion between 04439 and 04441 orients the 2016 photograph. The geographic South Pole is located in preview 04440 using its NASA catalogue bounds. Its approximate pixel centre (401.89, 313.97) transfers to (1270.52, 2150.69) in the detailed photograph. The transform places this point at grid origin. This method assumes the preview spans its reported north-up footprint. It provides no independent absolute ground check.

The `flight-2016-v2` calibration replaces the former plan-based fit. Near the pole, the detailed 2016 photo shifts by about 137 grid metres and rotates by about 2.48° relative to that fit. This is a change of calibration. It does not measure ice motion. Existing project geometry and recorded sources are preserved. Recheck previously adjusted imagery and edits before upload.

### Other images

The 2010 and 2014 detailed JPEGs use an affine transformation through three common photographic features in the 2016 image. Two further photographic checks differ by 8.0 and 3.0 grid metres in 2010 and 10.4 and 6.1 in 2014. The nine preview layers use a separate affine fit per frame to the corresponding year's detailed photo. The algorithm rejects weak matches and inconsistent reverse matches, then fits with RANSAC. The final fits include 472 inlier matches across the nine frames. Another 132 patch centres were set aside for checking. Neighbouring image windows may overlap. These are relative checks, not additional survey measurements.

The largest separation among three manual picks on the station in frames 04439, 04440 and 04441 is 8.3 grid metres. This is a repeatability check on those images. It does not establish absolute ground accuracy.

### Reproduce the result

The Windows binary embeds 79 image files for 73 views. The catalogue records their dimensions, SHA-256 hashes and URLs. In catalog.json the aligned corners are in quad, ordered top left, top right, bottom right, bottom left in original pixel order. Each corner is on a pixel edge. The transforms in registration.json instead accept zero-based pixel centres. The former NASA footprint rectangles for previews remain in catalog_bounds for auditing. Coverage outside the cluster of matches is extrapolated.

The source includes the NASA flight marker coordinates, photo observations, reference hashes and initial pixel matches in tools/registration-inputs.json. From the source root, install tools/requirements.txt in a separate Python environment, then run `python tools/register_gallery.py` and `python tools/check_package.py`. The first repeats calibration and compares it with the shipped corners. The optional `--write` switch regenerates the two JSON files. To rebuild the 30 frame transforms from the bundled TIFFs, run `python tools/archive.py --bundled` with the shipped ties or add `--rematch` to regenerate matches from the images. Repeat `python tools/check_package.py` and rebuild the program to incorporate changes.

[2016 NASA DMS gallery](https://asapdata.arc.nasa.gov/dms/missions.html) · [2010 NASA DMS gallery](https://asapdata.arc.nasa.gov/dms/campaigns/oib_2010_antarctica_home.html) · [2014 NASA DMS image](https://espo.nasa.gov/oib/image/Figure_2_Obligatory_DMS_image_from_32000_ft_MSL_of_Scott-Amundsen_Station_at_South_Pole_Credit).

The GIBS EPSG:3031 WMTS uses the 250m tile matrix set, matrix 5, top left (−4194304, 4194304), 512 by 512 pixel tiles. Rows 31–32 and columns 31–32 form each mosaic. The viewer takes the inner 384 by 384 pixels from each quadrant. The displayed square spans ±98,304 grid metres. Tiles are stored locally. No Web Mercator reprojection or online tile requests occur.

## Credits

Additional archive files retrieved 26 December 2026 include DMS L1B originals, CAMBOT L1B photographs, [CAMBOT L0](https://doi.org/10.5067/IOJH8A5F48J5) and [USGS Antarctic Single Frame previews via PGC](https://data.pgc.umn.edu/aerial/usgs/tma/). See DATA-RIGHTS.txt and SOURCES.md for the complete register.

- Dominguez, R. (2010). [IceBridge DMS L1B Geolocated and Orthorectified Images, Version 1](https://doi.org/10.5067/OZ6VNOPMPRJ0). NASA NSIDC DAAC, Boulder, Colorado. South Pole browse images from 2010 and 2016, accessed 14 December 2026.
- Studinger, M. (2010, updated 2017). [IceBridge CAMBOT L1B Geolocated Images, Version 1](https://doi.org/10.5067/FC93UWYQA1D8). NASA NSIDC DAAC, Boulder, Colorado. South Pole JPEGs from November 2010, accessed 26 December 2026.
- NASA Worldview. We acknowledge the use of imagery from the NASA Global Imagery Browse Services (GIBS), part of NASA EOSDIS. Terra MODIS and NOAA-20 VIIRS Corrected Reflectance True Color. [WMTS capabilities](https://gibs.earthdata.nasa.gov/wmts/epsg3031/best/1.0.0/WMTSCapabilities.xml). Accessed 14 December 2026.
- [NASA NSIDC DAAC citation guidance](https://nsidc.org/data/data-programs/nsidc-daac/citing-nsidc-daac) and [Earthdata browser downloads](https://nsidc.org/data/user-resources/help-center/downloading-nsidc-daac-earthdata-cloud-data-using-web-browser). Keep the credits with the images. Polar Mapper's first-party editor code and documentation are governed by the [Polar Mapper Community License 1.1](LICENSE) (see [NOTICE](NOTICE)); this does not change imagery, source-data, OSM database or third-party rights.

## Separate South Pole photographs

The 28 December 2026 supplement covers all 105 remaining indexed NASA L1B browse frames (64 DMS and 41 CAMBOT) and all 17 USGS TMA frames with TIFF links in the centre index. The NASA files are previews. Earthdata authentication is required for the protected originals. The other four USGS centre records have no scan links in this index.

The gallery accepts the matching NASA previews and medium USGS TIFFs. Extract `polar-photos` beside the executable or choose the folder in **CAMBOT / USGS photos**. The [supplement manifest](assets/reference/supplement.json) records dates, archive URLs, sizes and SHA-256 digests. The Windows ZIP includes a copy as `supplement.json`. The original source index describes the bundled set. Additional photographs are supplied separately and never downloaded by the editor.

The full-resolution USGS scans for 1957, 1980 and 1989 are separate historical archives. Decompress each .tif.gz before opening it in a large-image viewer. No plan alignment, map registration or tracing credit is assigned to any of these additional photographs.
