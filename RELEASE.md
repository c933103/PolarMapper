# Polar Mapper 3.6.0-alpha.6

Windows x64 development preview. Extract **PolarMapper-3.6.0-alpha.6-Windows-x64.zip** into a new folder and run **PolarMapper-x64.exe**. Keep the carto folder beside the executable.

## Changes since alpha.5

- Create, edit and duplicate OSM relations. Add selected objects, search for members, edit roles, move rows, keep repeated references and undo changes.
- Review route gaps on a polar preview. Zoom to a gap, inspect possible connecting ways and sort a selected chain. Drag members, browse by role and insert before or after a range.
- Download missing members of an incomplete relation or a selected range. Imported context stays with the project through undo and redo.
- Navigate parents and nested members. Overpass refresh requests ancestor relations and their members. Local projects keep their editing baseline.
- Inspect multipolygons with multiple shells, holes and islands. Pick an area by clicking its interior.
- Split, join and reverse supported member ways with their relations. Ambiguous operations stop before changing the project.
- Review nested routes, one-way exceptions, PTv2 stops, route masters and turn restrictions. Validate conditional rule structure.
- Export nested creations and deletions in dependency order for osmChange. The Level0 handoff remaps temporary relation IDs for creation order.

See the README for [relation editing](https://github.com/c933103/PolarMapper/blob/v3.6.0-alpha.6/README.md#editing-osm-relations) and the acceptance checklist.

## Limits

Review complex routes, closed ways, touching rings, transport rules and legal conditions manually. Parent lists only reflect loaded data. Live member downloads, the signed-in hosted Level0 workflow and physical Windows input still need verification.

Windows display of the plan, the external Mapnik container, live uploads and physical touch input have not been verified end to end. An OSM application client ID is required for account sign-in and upload. Public refresh works without one.

The project uses Polar Mapper Community License 1.1, including its eligibility and territorial conditions. See LICENSE and DATA-RIGHTS.txt in the package for separate software, OSM data, imagery and third-party terms.
