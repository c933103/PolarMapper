# Polar Mapper 3.6.0-alpha.7

Windows x64 development preview. Extract **PolarMapper-3.6.0-alpha.7-Windows-x64.zip** into a new folder and run **PolarMapper-x64.exe**. Keep the carto folder beside the executable.

## Changes since alpha.6

- **2017 plan** opens offline with a full-page 5,280 × 4,080 rendering of the official PDF. Use **Fit plan** to see the entire page.
- Enable **Overlay** to combine imagery, the plan and Carto. Toggle views and adjust their opacity without losing your map position. Carto alone remains read-only.
- An edit adds the covering sources to **Changeset source** and **Imagery used**. The 2017 plan is credited by name and date. Review public credits before uploading or exporting.
- Feature source and date tags are enabled by default, including for tag edits. Geometry edits also record the geometry source and date. Existing conflicting values are preserved. To opt out, clear **Attach source and date to edited features** under **Edit sources**.
- A source tag alone cannot qualify a new standalone point or way for export.

## Limits

Review complex routes, closed ways, touching rings, transport rules and legal conditions manually. Parent lists only reflect loaded data. Live member downloads, the signed-in hosted Level0 workflow and physical Windows input still need verification.

Windows display of the plan, the external Mapnik container, live uploads and physical touch input have not been verified end to end. An OSM application client ID is required for account sign-in and upload. Public refresh works without one.

The project uses Polar Mapper Community License 1.1. See LICENSE and DATA-RIGHTS.txt in the package for separate software, OSM data, imagery and third-party terms.
