# Polar Mapper 3.6.0-alpha.5

Windows x64 development preview. Extract **PolarMapper-3.6.0-alpha.5-Windows-x64.zip** into a new folder and run **PolarMapper-x64.exe**. Keep the carto folder beside the executable.

## Changes since alpha.4

- **2017 plan** opens the South Pole station plan from the ASMA 5 Management Plan. The first use downloads and verifies the PDF. Fit the full plan or blend it with photography. Historical alignment has no ice drift correction. Check present positions and permission to trace independently.
- **OSM Carto** shows the current download or unedited baseline in the active polar projection. The built-in preview uses a subset of the style. For the full upstream stylesheet, follow the included carto/README.md and use **Render with Mapnik** with local Docker. Neither mode uses ordinary Mercator tiles.
- **Refresh OSM** checks for data on startup, on pole change and on demand. Editing works offline from the bundled extracts or cached data. Projects, edits and tag drafts keep their baseline. A partial South Pole response is available for comparison without replacing the full workspace.
- **Names** lists additional name:* keys found in the data. Map labels and tag previews use installed Windows fonts, advanced shaping and offline Noto and Unifont fallback. Editing preserves the original text.

## Limits

Windows display of the plan, the external Mapnik container, live uploads and physical touch input have not been verified end to end. An OSM application client ID is required for account sign-in and upload. Public refresh works without one.

The project uses Polar Mapper Community License 1.1, including its eligibility and territorial conditions. See LICENSE and DATA-RIGHTS.txt in the package for separate software, OSM data, imagery and third-party terms.
