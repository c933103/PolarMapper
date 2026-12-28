"""Rebuild Polar Mapper station imagery without using previously fitted map coordinates.
Inputs are original image pixels, aircraft positions and the NASA 04440 georeference.
Run without arguments for verification. --write regenerates the two JSON files.
"""

import hashlib, argparse, pyproj
import numpy as np, cv2 as cv, json, pathlib

cv.setNumThreads(1)
cv.setRNGSeed(42)
here = pathlib.Path(__file__).resolve().parent
root = here.parent / "assets/reference"
params = json.loads((here / "registration-inputs.json").read_text())
seeds = params["seeds"]
db = json.loads((root / "catalog.json").read_text(encoding="utf8"))


def pixels(i):
    return cv.imread(str(root / db[i]["files"][0]["file"]), 0)


def coord(i):
    return np.array(seeds[db[i]["files"][0]["file"]])[:, :2]


def xy(m, pt):
    return np.asarray(pt) @ m[:2, :2].T + m[:2, 2]


def sim(a, b, scale=None):
    u, v = a[1] - a[0]
    x, y = b[1] - b[0]
    q = (x + 1j * y) / (u + 1j * v)
    if scale is not None:
        q = q / abs(q) * scale
    R = np.array([[q.real, -q.imag], [q.imag, q.real]])
    return np.column_stack((R, b.mean(0) - R @ a.mean(0)))


def h(m):
    return np.vstack((m, [0.0, 0.0, 1.0]))


# Test the same spatial blocks at every iteration, including the first.
def match(a, b, x, y, d, radius, minscore):
    z = d + radius
    if min(x, y, a.shape[0] - y - 1, a.shape[1] - x - 1) < z:
        return
    ref = a[y - d : y + d + 1, x - d : x + d + 1]
    reg = b[y - z : y + z + 1, x - z : x + z + 1]
    if ref.min() < 4 or ref.std() < 5 or reg.min() < 4:
        return
    cc = cv.matchTemplate(reg, ref, cv.TM_CCOEFF_NORMED)
    _, score, _, (i, j) = cv.minMaxLoc(cc)
    if score < minscore or min(i, j) == 0 or max(i, j) == 2 * radius:
        return

    def delta(c, k):
        return (float(c[k - 1]) - c[k + 1]) / (
            2 * (float(c[k - 1]) - 2 * c[k] + c[k + 1]) + 1e-10
        )

    return (
        np.array([i + delta(cc[j, :], i) - radius, j + delta(cc[:, i], j) - radius]),
        score,
    )


def register(i, base, base_id=0):
    """Fit the preview to a detailed image using reciprocal patch matches.

    Seed pairs only initialize the search. Fix the spatial test blocks before
    fitting and exclude their centres from every RANSAC iteration.
    """
    raw = pixels(i)
    m = sim(coord(i), coord(base_id))
    step = 6 if base_id == 1 else 8
    ratio = abs(np.linalg.det(m[:, :2])) ** 0.5
    W, H = base.shape[1] // step, base.shape[0] // step
    scale = np.diag([1 / step, 1 / step, 1])
    a = cv.warpAffine(
        cv.GaussianBlur(base, (0, 0), max(step * 0.48, ratio * 0.48)), scale[:2], (W, H)
    )
    b0 = cv.GaussianBlur(raw, (0, 0), max(0.25, step / ratio * 0.48))
    for lp in range(4):
        b = cv.warpAffine(b0, (scale @ h(m))[:2], (W, H))
        d = 12
        radius = 14 if lp == 0 else 7
        pts = []
        chk = []
        for y in range(d + 15, H - d - radius - 1, d):
            for x in range(d + 15, W - d - radius - 1, d):
                result = match(a, b, x, y, d, radius, 0.52 if i in (6, 11) else 0.61)
                if result is None:
                    continue
                dv, score = result
                nx, ny = np.round([x, y] + dv).astype(int)
                rev = match(b, a, nx, ny, d, radius, 0.45)
                if rev is None or np.linalg.norm(rev[0] + dv) > 1.2:
                    continue
                src = xy(np.linalg.inv(scale @ h(m)), np.array([x, y]) + dv)
                dst = np.array([x, y]) * step
                row = (*src, *dst, score)
                (chk if (x // (2 * d) + 2 * (y // (2 * d))) % 5 == 0 else pts).append(
                    row
                )
        p = np.array(pts)
        if len(p) <= 5:
            raise ValueError("Insufficient matches")
        M, inlier = cv.estimateAffine2D(
            p[:, :2].copy(),
            p[:, 2:4].copy(),
            ransacReprojThreshold=step * 1.6,
            confidence=0.999,
            maxIters=6000,
        )
        if M is None:
            raise ValueError("Affine fit failed")
        m = M
        keep = p[inlier.ravel() > 0]

    if len(keep) < 12 or len(chk) < 2 or min(np.ptp(keep[:, 2:4], axis=0)) < 600:
        raise ValueError(f"Insufficient spatial support for frame {i}")
    z = np.array(chk)
    if np.linalg.det(m[:, :2]) <= 0:
        raise ValueError("Mirrored frame")
    return m, keep, z


def template(a, b, x, y, d=9, radius=10, approx=None):
    ex, ey = (x, y) if approx is None else approx
    x, y, ex, ey = map(round, [x, y, ex, ey])
    z = d + radius
    w = b[ey - z : ey + z + 1, ex - z : ex + z + 1]
    v = a[y - d : y + d + 1, x - d : x + d + 1]
    if (
        w.shape != (2 * z + 1, 2 * z + 1)
        or v.shape != (2 * d + 1, 2 * d + 1)
        or v.min() < 4
        or v.std() < 6
    ):
        return None
    C = cv.matchTemplate(w, v, cv.TM_CCOEFF_NORMED)
    _, s, _, (i, j) = cv.minMaxLoc(C)
    if s < 0.55 or min(i, j) <= 0 or max(i, j) >= 2 * radius:
        return None

    def delta(c, k):
        return (float(c[k - 1]) - c[k + 1]) / (
            2 * (float(c[k - 1]) - 2 * c[k] + c[k + 1]) + 1e-10
        )

    return (
        np.array(
            [ex + i + delta(C[j, :], i) - radius, ey + j + delta(C[:, i], j) - radius],
            float,
        ),
        s,
    )


def spac(j):
    l, b, x, t = db[j].get("catalog_bounds", db[j]["bounds"])
    w, h = db[j]["files"][0]["size"]
    return np.array([(x - l) / w, (b - t) / h])


def scalecheck(c):
    """Measure opposing image motion for NASA frames 04439 and 04441."""
    d7, d8 = pixels(7), pixels(8)
    points = []
    for x in range(140, 270, 11):
        for y in range(130, 430, 11):
            # motion in image coordinates; discard ambiguous matches
            out = template(d7, d8, x, y, 11, 15, [x + 319, y + 127])
            if out is None:
                continue
            p2, score = out
            rev = template(d8, d7, *p2, 11, 15, [x, y])
            if rev is None or np.linalg.norm(rev[0] - [x, y]) > 1.5:
                continue
            A = ([x, y] - np.array(d7.shape[::-1]) / 2 + 0.5) * spac(7)
            B = (p2 - np.array(d8.shape[::-1]) / 2 + 0.5) * spac(8)
            points.append(
                [x, y, *p2, score, np.linalg.norm(c[1] - c[0]) / np.linalg.norm(B - A)]
            )
    return np.array(points)


def main(write):
    for e in db[:12]:
        f = e["files"][0]
        if hashlib.sha256((root / f["file"]).read_bytes()).hexdigest() != f["sha256"]:
            raise ValueError("Image differs from calibration input")
    if [db[i]["files"][0]["file"].split("_")[2] for i in (7, 3, 8)] != [
        "04439",
        "04440",
        "04441",
    ]:
        raise ValueError("Unexpected flight frames")
    photos = np.array(params["photo_points"])
    mats = {}
    stats = {}
    for j in range(3, 12):
        base = 1 if j in (5, 6, 10, 11) else 0
        M, accepted, checks = register(j, pixels(base), base)
        mats[j] = (base, M, accepted, checks)
    # Use flight track distance and the median image motion. Differences of
    # centre-relative pixel offsets cancel the unknown ground origin. Convert
    # both preview pixel grids to the central frame's sampling before computing
    # displacement in the full-size photo. The catalogue centres are never used.
    tr = pyproj.Transformer.from_crs(4326, 3031, always_xy=True)
    C = np.array(
        [
            tr.transform(*params["frame_markers"]["2016_10_26_" + n][:2])
            for n in ("04439", "04441")
        ]
    )
    motion = scalecheck(C)
    if len(motion) < 30:
        raise ValueError("Too few flight ties")

    def delta(j, p):
        return (p - (np.array(db[j]["files"][0]["size"]) - 1) / 2) * spac(j)

    dif = (delta(7, motion[:, :2]) - delta(8, motion[:, 2:4])) / spac(3)
    length = np.linalg.norm(C[1] - C[0])
    sample = length / np.linalg.norm(dif @ mats[3][1][:, :2].T, axis=1)
    scale = float(np.median(sample))
    if not (1 < scale < 1.3 and np.ptp(np.percentile(sample, [10, 90])) < 0.07):
        raise ValueError("Unstable flight scale")
    # Use the flight direction to orient the detailed photo, with the
    # median scale from matched motion. Camera positions are not ground points.
    direction = np.median(dif @ mats[3][1][:, :2].T, axis=0)
    flip = np.diag([1.0, -1.0, 1.0])
    master = sim(np.array([[0., 0.], direction * [1, -1]]), C, scale) @ flip
    # The browse image has the same extent as NASA's north-up frame 04440.
    # Locate the geographic pole on that frame, independently of either plan.
    left, bottom, right, top = db[3]["catalog_bounds"]
    size = np.array(db[3]["files"][0]["size"])
    pole_pixel = size * [-left / (right-left), top / (top-bottom)] - 0.5
    anchor = xy(mats[3][1], pole_pixel)
    master[:, 2] = -master[:, :2] @ anchor
    transforms = [master]
    # Common image features transfer the reference plane across photographic
    # campaigns. No plan features or OSM positions enter the transforms.
    for j in [1, 2]:
        ids = [0, 1, 3]
        A = np.column_stack([photos[j, ids], np.ones(3)])
        transforms.append(master @ h(np.linalg.solve(A, photos[0, ids]).T))
    for j in range(3, 12):
        b, M, accepted, z = mats[j]
        T = transforms[b] @ h(M)
        transforms.append(T)
        residual = np.linalg.norm(
            xy(T, z[:, :2]) - xy(transforms[b], z[:, 2:4]), axis=1
        )
        if np.median(residual) > 18 or max(residual) > 38:
            raise ValueError(f"Unstable preview {j}")
        stats[j] = dict(
            target=db[b]["id"],
            inliers=len(accepted),
            checks=len(z),
            median_relative_m=float(np.median(residual)),
            max_relative_m=float(max(residual)),
        )
    report = dict(
        method="Flight baseline and image overlap, NASA pole anchor",
        reference="NASA IceBridge DMS 04440, 2016-10-26",
        grid="EPSG:3031",
        ice_motion=False,
        baseline_grid_m=length,
        flight_matches=len(sample),
        scale_grid_m_per_pixel=scale,
        scale_p10_p90=np.percentile(sample, [10, 90]).tolist(),
        pole_preview_pixel=pole_pixel.tolist(),
        pole_detail_pixel=anchor.tolist(),
        layers=[],
    )
    for j, T in enumerate(transforms):
        e = db[j]
        w, ht = e["files"][0]["size"]
        q = xy(T, np.array([[0, 0], [w, 0], [w, ht], [0, ht]]) - 0.5)
        bounds = np.r_[q.min(0), q.max(0)]
        if not np.isfinite(q).all() or np.linalg.det(T[:, :2]) >= 0:
            raise ValueError("Invalid orientation")
        if not write and not np.allclose(e["quad"], q, rtol=0, atol=0.05):
            raise ValueError("Rerun calibration and review changes")
        if j >= 3:
            e.setdefault("catalog_bounds", e["bounds"])
        e.pop("control", None)
        e.update(
            quad=q.tolist(),
            bounds=bounds.tolist(),
            scale=float(np.linalg.norm(T[:, 0])),
            registration="flight-2016-v2",
        )
        if j < 3:
            # Image-to-image consistency only. No absolute survey is implied.
            check = [2, 4] if j else []
            error = np.linalg.norm(xy(T, photos[j][check]) - xy(master, photos[0][check]), axis=1)
            if np.any(error > 25):
                raise ValueError("Failed photograph checks")
            stats[j] = dict(check_grid_m=error.tolist())
        rec = dict(
            id=e["id"],
            file=e["files"][0]["file"],
            transform_pixel_centres=T.tolist(),
            **stats[j],
        )
        report["layers"].append(rec)
        print(j, stats[j])
    # Independent visual picks from the earlier 3.4 investigation. Pixel centres
    # are approximate and may be several pixels apart on the same building.
    at = np.array(
        [
            xy(transforms[j], v)
            for j, v in [(7, [214, 249]), (3, [373, 310]), (8, [533, 376])]
        ]
    )
    report["station_manual_grid"] = at.tolist()
    report["station_max_pair_m"] = float(
        np.max(np.linalg.norm(at[None, :, :] - at[:, None, :], axis=-1))
    )
    print(
        "Flight",
        length,
        len(sample),
        scale,
        "station manual spread",
        report["station_max_pair_m"],
    )
    if report["station_max_pair_m"] >= 12:
        raise ValueError("Station check failed")
    if write:
        for name, data in [("catalog", db), ("registration", report)]:
            (root / (name + ".json")).write_text(
                json.dumps(data, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
                encoding="utf8",
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    main(parser.parse_args().write)
