# Polar Mapper 3.6.0-alpha.8

Windows x64 development preview. Extract **PolarMapper-3.6.0-alpha.8-Windows-x64.zip** into a new folder and run **PolarMapper-x64.exe**. Keep the carto folder beside the executable.

## Current source build after alpha.8

- At startup, review the local OSM timestamp and choose **Refresh** or **Cancel**.
- Both 2017 ASMA 5 sheets open alone, with a red tracing warning. Editing, overlays, manual plan alignment and automatic plan credits are disabled. **Skiway** opens Map 3 in plan view or frame #04311 in Imagery.
- Photo alignment now uses NASA flight and photo data. Check saved photo offsets and previous edits. Existing OSM coordinates are unchanged.

ASMA 5 [Map 3](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf) and [Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf), 3 April 2017. © [Antarctic Treaty Secretariat](https://www.ats.aq/e/copyright.html). United States Antarctic Program and Environmental Research & Assessment. Polar Mapper renders the complete GeoPDF pages as PNGs at 480 dpi and places them in EPSG:3031. Under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) you may freely redistribute and adapt them with attribution, a licence link and an indication of changes. Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now.

## Published alpha.8 changes since alpha.7

- Right-drag horizontally to rotate the map. Double-click the meridian dial beside Zoom to return to 0° longitude up. Middle-drag or Space + left-drag pans.
- Click **Skiway** for the full 2014 strip in NASA DMS #04311. Use **Snow contrast** for visibility. The station startup frame from 2016 does not cover the entire strip.
- Open **2017 plan** for **Map 3 • Full skiway** or **Map 4 • Station**. The published alpha.8 allowed plan overlays. Avoid tracing from that version.
- Click **Align imagery** to drag, nudge, enter projected offsets or reset one layer. Save the project to retain alignment, rotation and overlay settings.
- **Include visible imagery** now works before editing. The overlay toolbar lists visible and included credits. Repeated clicks do not duplicate credits.

The photographs and plans show historical conditions. Check present positions and permissions independently.

## Limits

Review complex routes, closed ways, touching rings, transport rules and legal conditions manually. Parent lists only reflect loaded data. Live member downloads, the signed-in hosted Level0 workflow and physical Windows input still need verification.

Windows display of the plan, the external Mapnik container, live uploads and physical touch input have not been verified end to end. An OSM application client ID is required for account sign-in and upload. Public refresh works without one.

The project uses Polar Mapper Community License 1.1. See LICENSE and DATA-RIGHTS.txt in the package for separate software, OSM data, imagery and third-party terms.
