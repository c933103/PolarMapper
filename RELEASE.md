# Polar Mapper 3.6.0-alpha.10

Windows x64 development preview. Extract **PolarMapper-3.6.0-alpha.10-Windows-x64.zip** into a new folder and run **PolarMapper-x64.exe**. Keep the carto folder beside the executable.

## Retry timing in alpha.10

Overpass now waits at least five seconds even after transient server or connection errors. Consecutive failures double the wait. The optional photo packs prepared for alpha.9 work with this build.

## Changes since alpha.8

- OSM API 0.6 requests use a versioned User-Agent, shared pacing, adaptive backoff and Retry-After. Upload preflight reads server limits, checks imagery policy and batches object reads. Only read operations retry. A smaller editing API extract now requires a separate choice after Overpass fails.
- **Find orders** compares connected route sequences, preserving repeated occurrences and stop rows. The editor checks roundabout progression, common conditional expressions and superroute memberships. Separate outer rings can share a node. A new aerodrome perimeter template and checks for disconnecting incidental crossings help with airport edits.
- An optional offline photo folder adds 64 NASA DMS and 41 CAMBOT browse images and 17 USGS scans. The release includes the expected filenames and hashes in supplement.json. The additional photos and full-resolution archives are separate from this download.

- At startup, review the local OSM timestamp and choose **Refresh** or **Cancel**.
- Both 2017 ASMA 5 sheets open alone, with a red tracing warning. Editing, overlays, manual plan alignment and automatic plan credits are disabled. **Skiway** opens Map 3 in plan view or frame #04311 in Imagery.
- Photo alignment now uses NASA flight and photo data. The 2016 detail moved about 137 grid metres and rotated 2.48° near the pole. Check saved photo offsets and previous edits. Existing OSM coordinates are unchanged.

ASMA 5 [Map 3](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf) and [Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf), 3 April 2017. © [Antarctic Treaty Secretariat](https://www.ats.aq/e/copyright.html). United States Antarctic Program and Environmental Research & Assessment. Polar Mapper renders the complete GeoPDF pages as PNGs at 480 dpi and places them in EPSG:3031. Under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) you may freely redistribute and adapt them with attribution, a licence link and an indication of changes. Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now.

The photographs and plans show historical conditions. Check present positions and permissions independently.

## Limits

Review complex routes, closed ways, touching rings, transport rules and legal conditions manually. Parent lists only reflect loaded data. Live member downloads, the signed-in hosted Level0 workflow and physical Windows input still need verification.

Windows display of the plan, the external Mapnik container, live uploads and physical touch input have not been verified end to end. An OSM application client ID is required for account sign-in and upload. Public refresh works without one.

The project uses Polar Mapper Community License 1.1. See LICENSE and DATA-RIGHTS.txt in the package for separate software, OSM data, imagery and third-party terms.
