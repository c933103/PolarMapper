# Polar Mapper 3.6.0-alpha.4

Development preview for Windows x64. Extract the Windows ZIP into a new directory and run **PolarMapper-x64.exe**. The imagery and OSM snapshots open offline. No Earthdata account is needed to run the editor.

**Changes since alpha.3:** This is a licence-documentation and packaging correction. The earlier prototype and imagery documentation now consistently identify Polar Mapper Community License 1.1. Automated source, staging, executable-label and final archive checks block inconsistent releases. There are no changes to the licence terms, geographic source data, imagery, editor features or separate third-party and data rights. The following features carry over from alpha.3.

- View all 30 full-resolution IceBridge frames. The default frame now covers 6,849 × 5,881 pixels. Expect a larger download and higher memory use. Historical registration was checked near the station only.
- Use the zoom slider, plus/minus, wheel, or pinch. **Full frame** and **Station** switch between overview and detail.
- View local and Japanese names together, or prefer either. The editor includes an offline Japanese font.
- Select a feature and edit its keys and values in separate fields. Add, remove, apply, revert or undo tags. Raw editing remains available.
- Compare 42 historical DMS layers, two regional backgrounds and 29 unregistered photographs.
- Record the source and imagery date of moved or newly drawn features. Automatic geometry tagging requires an explicit choice for the active frame.
- Review the changeset comment, source, editor and imagery used before exporting Level0 and osmChange files or submitting through OSM.
- Check the source register, image registration report, licence and data rights included in the package.

**Limits.** The reference grid is historical and has no ice drift correction. Confirm present positions and source permissions independently. Native Windows GUI behavior, the external Level0 handoff and live OSM uploads remain unverified. The optional browser is distributed separately. Online use requires an OSM application client ID.

**Licence.** The project uses Polar Mapper Community License 1.1, including its eligibility and territorial conditions. OSM database rights, contributor terms, source imagery and third-party libraries remain separate. See `LICENSE` and `DATA-RIGHTS.txt` in the package.
