# Polar Mapper 3.6 • OpenStreetMap sign-in and upload

Use **OSM account / upload**. QR sign-in uses your phone browser and the Windows editor. No browser is included or required on the PC. The app makes no requests to Discord. The phone camera scans an OpenStreetMap URL generated on your PC. This is not a Discord login QR. Offline mapping and Level0 export remain available without sign-in.

## 1. First use

Development is the default. Choose **LIVE OpenStreetMap** for a real account. The two servers have separate accounts and application IDs. This build comes without a pre-registered client ID. If you already have a public client ID, make sure its registration accepts the phone redirect below.

1. Expand **First use** and scan the setup QR on your own PC. You can also go to the [development registration page](https://master.apis.dev.openstreetmap.org/oauth2/applications/new) or [live registration page](https://www.openstreetmap.org/oauth2/applications/new).
2. Sign in to the selected OSM site. Register Polar Mapper, leave **Confidential** unchecked, and enable only `read_prefs` and `write_api`. Set the redirect URI to `urn:ietf:wg:oauth:2.0:oob`. If you also use the optional portable browser, add its loopback redirect on a separate line.
3. Copy the **public client ID** into the editor. Keep the client secret private. You can close the setup section. Distributors with their own registrations can supply public client IDs at build time using `POLAR_OSM_DEV_CLIENT_ID` and `POLAR_OSM_CLIENT_ID`.

## 2. Sign in by QR

1. Click **Sign in by QR**. Scan this new QR with your phone camera. Check the exact site shown on your PC before entering any credentials. Approve the permissions on OSM and copy the short-lived **application code** that OSM displays.
2. **On your phone**, send only that application code to your own private Discord server. You must be the sole member. Use a channel with no bots, apps or logging integrations. Never post your password, MFA code, client secret, bearer token, sign-in link or QR screenshot.
3. **On your PC**, copy the message text from Discord, return to Polar Mapper and press **Ctrl+V** or click **Paste code**. As soon as you see **Code received**, **delete the Discord message immediately**. Do this even if you cancel or the code expires.
4. Click **Finish sign-in**. Clear the clipboard and any clipboard history on both devices. Check the server and account displayed in Polar Mapper. Signing in never uploads edits.

Discord is a third-party transfer service. Deletion cannot recall copies already made. You can use a trusted local clipboard transfer instead. Only scan a QR generated in your own Polar Mapper session. Never send the code to anyone, including support staff. See [Discord's retention guidance](https://support.discord.com/hc/en-us/articles/5431812448791).

**Timeout and retry.** The local QR session expires after five minutes. OSM may expire the code sooner. Escape or Cancel discards the pending session. A failed exchange needs a fresh QR. If the redirect is rejected, check the registered URI and the selected server. A registration for the earlier loopback flow alone cannot receive a phone code.

**How it works.** Each attempt creates a new S256 PKCE verifier on this PC. Only the challenge goes into the public QR URL. The typed response contains no callback state, so the exchange uses the verifier from this exact attempt and never falls back to an unprotected grant. The code is kept separate from project data and the credential vault. Polar Mapper checks the returned account and map permissions. Use **Save encrypted session** with a separate passphrase to store an optional local encrypted session, or keep the token in memory only. Local logout does not revoke access on OSM. See [OSM OAuth](https://wiki.openstreetmap.org/wiki/OAuth) and [RFC 7636](https://www.rfc-editor.org/rfc/rfc7636).

### Optional portable browser for previous installations

If you prefer the separate LibreWolf companion, register `http://127.0.0.1:38765/oauth/callback` on the same non-confidential app. Close other instances of this portable browser, then open **Optional portable browser** and select **Sign in via LibreWolf**. This option appears only when the companion is present. No PC browser setup is needed for the QR option.

From the source folder in Windows PowerShell after installing Rust and the MSVC x64 build tools:

```powershell
.\build-windows-x64.ps1 -BundleBrowser
```

The script first runs the Rust tests, then compiles the native executable. It obtains the currently published official LibreWolf x64 portable ZIP, checks the official release SHA-256 and the documented OSSign publisher signature of the browser engine, and stages the unmodified browser package under `dist\auth-browser\`. If official checksum discovery or signature validation fails, it fails closed rather than substituting an unverified binary. If needed, use a fresh official release ZIP and its independently verified published SHA-256:

```powershell
.\build-windows-x64.ps1 -BrowserZip 'C:\Downloads\librewolf-VERSION-windows-x86_64-portable.zip' -BrowserSha256 'REPLACE_WITH_OFFICIAL_64_HEX_DIGEST'
```

The original script without browser arguments builds an editor that can be used offline. For a build with browser support the distribution must contain both `PolarMapper-x64.exe` and the complete `auth-browser` directory. Do not distribute a previously used browser profile. Run the editor from a writable directory. The browser vendor's launcher and updater remain independent software; keep them current before signing in. Obtain portable releases only from <https://librewolf.net/installation/windows/>. Release archives and checksum/signature assets: <https://librewolf.dev/librewolf/bsys6/releases>. The source is <https://librewolf.dev/librewolf>; the separate launcher source is <https://librewolf.dev/librewolf/portable>. An actual redistributed binary bundle must include the original licenses and appropriate source availability/compliance information (see THIRD-PARTY.md). Do not overwrite an existing portable browser directory that contains profile data.

No default browser or WebView2 is invoked. Polar Mapper launches the companion in its own normal browser window with a dedicated `PolarMapperAuth` profile. It never reads or edits that profile or its cookies, passwords, page contents, or browser preferences. The browser's own user-agent is used for browser requests; the Rust API client has its own user-agent. The same OS user can in principle access both processes' files; this design is not a proven sandbox or a guarantee of RFC 8252 isolation. Close the portable browser when authorization is finished; the application does not force-close or automate it. The upstream launcher accepts a URL only when that portable instance is not already running, so close its previous windows before starting another login.

## 3. Upload workflow

1. The bundled OSM snapshot is for the production server. Check newer objects and versions before real edits. To test on the development server, import a current development extract. Never upload test objects to the public map.
2. Enter the source and your own comment. Review the automatically recorded imagery list. Make any corrections, check current positions and source permissions, then confirm review. The upload journal stores the exact changeset creation document in `changeset.xml` and the object diff separately in `request.osc`.
3. Sign in and choose **Review and upload changes**. Confirm the account, server, counts, editor version, source, imagery and comment. Save the project snapshot before network writes. The test server is selected by default. Live writes require explicit selection and confirmation.
4. Preflight retrieves current copies of changed existing objects and positive-ID dependencies, compares both version and content, and checks parent ways/relations for changed objects. Missing/stale referrers stop upload. These checks do not detect all duplicate nearby objects or eliminate server-side race conditions. The server's optimistic locking and strict transactional diff upload remain decisive.
5. The client creates a changeset, generates a direct-upload XML document with correct `changeset` attributes and dependency ordering, posts it once, validates the full `diffResult`, remaps IDs and versions across node/way/relation references, closes the changeset, and saves a clean baseline. Old undo history is cleared. The offline Level0 export is separate and unchanged.

The upload is limited to small polar tasks (at most 1000 changed/dependency objects for preflight). Preflight fetches up to 100 objects per type per request. Parent checks still require separate calls for each changed existing object. Conflicts are not automatically merged. Do not blindly refresh a baseline and retry; inspect and reapply the edit against current data. The source implementation does not include an interactive remote conflict merge or live region downloader.

### Service limits and retry behaviour

Each HTTPS request identifies PolarMapper with its package version and project URL. The editor serializes OSM requests at least one second apart and Overpass requests at least five seconds apart. These are client settings. The smaller fallback checks capabilities before the 30 map sectors. It requires explicit selection after an Overpass error.

Before upload, the selected server must advertise writable API 0.6 and database status, sufficient changeset, way and relation limits, and a usable imagery policy. Offline import and export use the shipped production policy snapshot. Filtering known source URLs cannot identify every source or establish tracing permission.

Reads can retry twice on temporary connection errors or HTTP 429, 502–504 or 509. Delays grow from 15 seconds for throttling or from two seconds (OSM) and five seconds (Overpass) for other transient failures, up to five minutes. A longer Retry-After in seconds or HTTP date takes priority. Waits over 30 seconds return control with a cooldown retained in this process. OAuth exchange and changeset creation, upload and close are never replayed automatically. A 429 upload is recorded as rejected. Check the journal and close the changeset after the cooldown. An ambiguous transport failure still requires checking the server.

## 4. Interrupted upload recovery

A single pending upload journal is created beneath the application's local data folder (on Windows normally `%LOCALAPPDATA%\PolarMapper\pending-upload`). It stores account/server identity, exact pre-upload project and saved path, changeset ID if known, the submitted XML, attempt markers, and the response when available. It contains no access token. The editor temporarily locks editing and all exports while a write is in flight or the journal is unresolved. After success it rebases the graph and saves both project and recovery files before archiving the receipt. Archives retain the snapshots for inspection. They may contain unsent map edits; handle them accordingly.

- **Confirmed response:** apply the saved diffResult. The saved project must still match the pre-upload graph or the reconciled graph. Other changes are never silently overwritten. If the changeset is already closed, archive the receipt; otherwise retry closing only.
- **Definite rejection:** inspect `rejection.txt`, close the changeset if needed and archive. Refresh the extract before retrying. A known HTTP rejection is distinct from a lost response.
- **Unknown commit:** never resubmit automatically. Independently inspect the recorded changeset. If it did not commit any edit, the journal can be archived after explicit confirmation. If it committed but the response is missing or invalid, obtain a complete fresh current extract, verify the entire edited area and dependencies, and use the manual recovery option to replace the stale graph. The before-state remains in the archive. Do not guess assigned OSM IDs.

Closing the changeset does not undo its edits. A crash during changeset creation can leave an empty changeset with unknown ID, but no map data can have been submitted without a durable `post-attempted` marker. A separate application instance or manual modification of the journal is outside the normal workflow; do not reuse an old pre-upload backup as a new unsent edit after a successful upload.

## 5. Verification required before live use

The source includes offline Rust tests for callback state/host validation, OAuth URL parameters, credential-vault encryption, create and delete ordering, changeset attributes, typed-ID reconciliation, invalid responses, unknown-outcome archive protection, project recovery and the original projection/topology tests. The offline Rust tests passed on Linux. PowerShell and Windows runtime behavior remain unverified. The Windows CI workflow runs them before packaging. Before live edits, test the selected sign-in method with an actual public development-server OAuth registration, create/modify/delete test objects on the development server, verify parent-context checks and version conflicts, close the changeset, reopen the saved project, and simulate an interrupted POST. Live browser/OAuth compatibility, updater behavior, browser archive packaging and direct upload remain unverified.

References: [OSM OAuth documentation](https://wiki.openstreetmap.org/wiki/OAuth), [OSM API 0.6](https://wiki.openstreetmap.org/wiki/API_v0.6), [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252.html), [LibreWolf portable launcher](https://github.com/ltguillaume/librewolf-portable).

The local upload journal also includes DATA-RIGHTS.txt. That notice stays local. Object provenance tags are included in the edits and changeset fields are reviewed separately.
