# Source and licensing notes

Polar Mapper 3.6 uses Polar Mapper Community License 1.1. See NOTICE for scope. The native code is an independent implementation based on the earlier Polar Mapper v2 prototype and inspection of editor source code. No JOSM GPL source is incorporated. The following projects were consulted for behavior, not copied wholesale:

- JOSM, GPL-2.0-or-later: <https://github.com/JOSM/josm>, especially `DrawAction.java`, `MoveCommand.java`, `SequenceCommand.java` and `CrossingWays.java`.
- iD, ISC: <https://github.com/openstreetmap/iD>, `actions/add_midpoint.ts`, `actions/connect.ts`, `actions/split.ts`, `core/difference.ts`, `osm/way.ts`, `ARCHITECTURE.md`.
- Go Map!!, ISC: <https://github.com/bryceco/GoMap>, `OsmMapData+Edit.swift`, `OsmXmlGenerator.swift`, `MapTransform.swift`.
- PROJ, MIT: <https://proj.org/> — independent reference coordinates generated with pyproj.

Cargo dependencies have their own licenses, including egui/eframe, wgpu, serde, serde_json, quick-xml, image, base64, and rfd. DEPENDENCIES.txt lists the cross-build dependency graph, crate source links, declared licenses and available crate notices. No external iD preset database is bundled; the small tag list is curated locally. Imagery packages have separate rights and require source/date/licensing verification. See IMAGERY.md and catalog.json for embedded reference imagery credits.

## Optional browser and online dependencies (3.6)

The source archive includes **no browser executable**. LibreWolf is a separately distributed browser under MPL 2.0; its portable launcher is GPL-3.0 (see <https://librewolf.net/license-disclaimers/> and <https://github.com/ltguillaume/librewolf-portable>). The official portable package also includes its own updater and component licenses. The build script optionally retrieves an unmodified upstream ZIP; it never changes the browser settings or bundles a user's profile. The browser is a separate process rather than linked code. A distributor must retain original license notices and provide the required corresponding source availability for the exact upstream browser/launcher/updater versions, including applicable MPL/GPL terms, and verify branding/distribution terms. The provenance file records the selected upstream archive and SHA-256. Do not treat the Polar Mapper code licence as the license of the browser package. The independent browser's ordinary Windows launcher is part of that portable distribution; the Rust OAuth/API and encrypted-vault code is not based on a Windows-specific authentication service.

New Rust dependencies include reqwest/rustls, url, sha2, getrandom, argon2, chacha20poly1305, zeroize, tempfile and dirs. Their resolved dependency versions and license obligations must be checked when a binary is built; the source ZIP includes the resolved Cargo.lock.

The qrcode crate 0.14.1 generates matrices locally with default features disabled. The included notices cover both MIT and Apache-2.0 licenses. This package includes no Discord client or bot.

## Embedded geographic data

Map data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). XML extracts are included. The editor code license does not cover the geographic database. See IMAGERY.md for NASA DMS, NSIDC DAAC and GIBS credits, direct links and placement details.

The 3.6 photo files, thumbnails, derived crops, match caches, calibration observations and transforms retain applicable source terms. Keep DATA-RIGHTS.txt and SOURCES.md alongside them. The DMS calibration uses NASA data and image matches.

ASMA 5 [Map 3](https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf) and [Map 4](https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf), 3 April 2017. © [Antarctic Treaty Secretariat](https://www.ats.aq/e/copyright.html). United States Antarctic Program and Environmental Research & Assessment. Polar Mapper renders the complete GeoPDF pages as PNGs at 480 dpi and places them in EPSG:3031. Under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) you may freely redistribute and adapt them with attribution, a licence link and an indication of changes. Compatibility with OpenStreetMap’s licence remains unconfirmed. Please do not trace from either plan for now. See [data rights](DATA-RIGHTS.txt) for credits and separate rights.

## Japanese font

Noto Sans JP is distributed separately under SIL Open Font License 1.1. See assets/fonts/NotoSansJP-OFL.txt in source or NotoSansJP-OFL.txt in the Windows package. The regular font is a static weight 400 instance made with fontTools from the [Google Fonts variable font](https://github.com/google/fonts/tree/main/ofl/notosansjp). The input SHA-256 is `c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f`.

### Additional unmodified fonts
Noto Sans, Noto Sans Arabic and Noto Sans Hebrew — Copyright 2015-2021 Google LLC. All Rights Reserved.
Noto Sans CJK TC — © 2014-2021 Adobe (http://www.adobe.com/).
Noto Sans Egyptian Hieroglyphs — Copyright 2017 Google Inc. All Rights Reserved.

[GNU Unifont and Unifont Upper 18.0.02](https://unifoundry.com/pub/unifont/unifont-18.0.02/font-builds/) — Copyright © 1998-2026 Roman Czyborra, Paul Hardy, Qianqian Fang, Andrew Miller, Johnnie Weaver, David Corbett, Ælla Chiana Moskopp, Rebecca Bettencourt, Ho-Seok Ee, et al. Distributed under the SIL Open Font License option.

SIL Open Font License 1.1 applies to these fonts. Full terms accompany this distribution
in NotoSansJP-OFL.txt (assets/fonts in source). The source includes the two unmodified Unifont files under assets/type. The build verifies both files and downloads the additional Noto fonts using the pinned hashes in tools/prepare_fonts.py.
OSM Carto design by Andy Allan and contributors, based on work by Steve Chilton and others, CC0 1.0.
