# Polar Mapper 3.6 | South Pole source register

Checked 26 December 2026. [source-index.csv](source-index.csv) lists 360 records. Each row identifies its provider, original record, date, file status and available links. The SHA-256 column refers to the named local file, including the original TIFF for a full frame and the JPEG for a USGS preview. A catalogue result alone cannot establish coverage of the station or permission to trace.

| Collection | Records | Files obtained for this release | Where to look |
|---|---:|---|---|
| [DMS L1B v1](https://nsidc.org/data/iodms1b/versions/1) | 94 | 30 GeoTIFFs including the first nine | Full frames in the Reference menu and originals ZIP |
| [CAMBOT L1B v1](https://nsidc.org/data/iocam1b/versions/1) | 50 | 9 original JPEGs and 9 navigation records | Photo viewer and originals ZIP |
| [CAMBOT L0 v1](https://nsidc.org/data/iocam0/versions/1) | 181 | 3 raw JPEGs showing the station on 3 November 2018 | Photo viewer and source ZIP |
| [Flight lines](https://nsidc.org/data/ipflt1b/versions/1) | 8 | 8 text tracks | Originals ZIP |
| [DMS camera calibration](https://nsidc.org/data/iodcc0/versions/1) | 6 | 6 relevant campaigns/cameras selected from 36 reports | Originals ZIP |
| [USGS Antarctic Single Frames](https://www.usgs.gov/centers/eros/science/usgs-eros-archive-aerial-photography-antarctic-single-frame-records) | 21 | 17 vertical JPEG previews | Photo viewer and source ZIP |

The first four rows use [NASA CMR](https://cmr.earthdata.nasa.gov/search/granules.umm_json?short_name=IODMS1B&page_size=500&bounding_box=-180,-90,180,-89.90) for 89.90°S to the pole, all longitudes. Counts reflect catalogue polygons, tracks or aircraft positions. DMS camera calibration reports were selected separately for the 2010, 2014 and 2016 Antarctic campaigns. The 73 acquired records include 59 photographic records, eight tracks and six reports. Nine additional navigation files accompany those records. There are 283 unacquired NASA image records and four USGS records without file links. Some corresponding browse images appear as separate legacy layers. These numbers count original products, not unique views of buildings.

NASA protected originals require Earthdata Login. The app works offline using the bundled files and has no Earthdata download workflow. No login session or private download credentials are shipped. The originals ZIP is a separate research archive. It is optional and excluded from the application and source distributions. The file list, hashes and NASA links for its 62 files are in archive-manifest.json, under assets/reference in the source tree. The 2018 JPEGs and USGS previews are in the source package under assets/reference. All 20 additional photos are embedded in the executable.

## Verification and limitations

- For IceBridge, SHA-256 was compared with the NASA catalogue. For CAMBOT L1B JPEGs the catalogue checksum describes the text sidecar, so JPEG lengths and MD5 were checked against the archive metadata and SHA-256 was recorded locally. Keep the [NSIDC citations](https://nsidc.org/about/data-use-and-copyright) in DATA-RIGHTS.txt. The collection terms allow reuse with citation. Do not infer CC0 or blanket OSM tracing clearance.
- The [PGC photo-centre index](https://data.pgc.umn.edu/aerial/usgs/tma/index/USGS_TMA_Index_Photo_Centers.zip) contains 116,732 points. Twenty-one are within 1 km of the pole in EPSG:3031. PGC supplied 4 previews for 1957, 7 for 1980 and 6 for 1989. The 1957 frames 15–18 have no linked files in the index. The CSV gives medium and high resolution candidates separately. High-resolution link separators were normalized. Only the previews were downloaded, decoded and hashed. Check the [archive description](https://data.pgc.umn.edu/aerial/usgs/tma/readme.pdf) and [USGS credit guidance](https://www.usgs.gov/centers/eros/data-citation/) for provenance. Credit USGS via the Polar Geospatial Center. The wider archive includes other providers.
- The catalogue query for CAMBOT L1B v2 returned no matches even out to 89.8°S. The 89.90°S search also returned zero for IODMS0, IODMS3, IODIM3, IODEM3, ILATM1B and ILVIS2. These are search results, not proof of absence. [MOA2014](https://nsidc.org/data/nsidc-0730/versions/1) is a regional product. The [Landsat mosaic](https://lima.usgs.gov/) stops at 82.5°S.
- The two existing NASA GIBS backgrounds, three gallery photographs and nine browse layers are documented separately in IMAGERY.md and catalog.json. The OSM extracts have separate rights in DATA-RIGHTS.txt. See the [OSMF guidance on imagery permissions](https://osmfoundation.org/wiki/Licence/Waiver_and_Permission_Templates) before contributing from third-party sources.


## OSM imagery check, 28 December 2026

None of the 636 distinct HTTP(S) links checked in the source index, reference metadata and imagery documentation matched the seven URL patterns in [OSM’s published server configuration](https://github.com/openstreetmap/chef/blob/cc5f761cdec62c4f8f3e4677dc48939cf720d434/cookbooks/web/recipes/rails.rb). This check covers the recorded addresses only. Recheck [the current policy](https://api.openstreetmap.org/api/0.6/capabilities) when adding online backgrounds.

**Tracing permission remains unconfirmed for the 2017 plans and positions derived from them.** [Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf) credits the US Antarctic Program and Environmental Research & Assessment and identifies the ASC survey. The [Secretariat’s copyright page](https://www.ats.aq/e/copyright.html) describes CC BY 4.0 for its own material. The [older imprint](https://www.ats.aq/e/imprint.html) gives narrower terms. Neither establishes permission from all contributors for OSM use. See [OSMF’s CC BY 4.0 guidance](https://osmfoundation.org/wiki/Licence/Waiver_and_Permission_Templates/Cover_letter_and_waiver_template_for_CC_BY_4.0).

Use the plans for historical comparison. Before contributing geometry from a photo, check the original image rights and the source of its placement separately. For photos placed using the station plan, use independent, permitted ground control or obtain the relevant permissions first.
