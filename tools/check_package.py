from pathlib import Path
import json, math, subprocess, sys, tempfile, tomllib
import numpy as np
import rasterio
from rasterio.transform import from_origin
from pyproj import Transformer

root = Path(__file__).resolve().parents[1]
with (root / "Cargo.toml").open("rb") as f:
    cfg = tomllib.load(f)
assert cfg["dependencies"]["eframe"]["version"] == "=0.31.1"
assert isinstance(json.loads((root / "assets/embedded-imagery.json").read_text()), list)
from PIL import Image
import hashlib, collections

ref = root / "assets/reference"
entries = json.loads((ref / "catalog.json").read_text())
assert collections.Counter(e["sensor"] for e in entries) == {
    "DMS L1B": 30,
    "DMS detail": 3,
    "DMS": 9,
    "CAMBOT": 12,
    "USGS TMA": 17,
    "NOAA-20 VIIRS": 1,
    "Terra MODIS": 1,
}
tr = Transformer.from_crs(4326, 3031, always_xy=True)
seen = set()
from datetime import date
for entry in entries:
    assert date.fromisoformat(entry["date"]).isoformat()==entry["date"]
    for k, a in enumerate(entry["files"]):
        f = ref / a["file"]
        assert f.parent == ref and f.name not in seen
        seen.add(f.name)
        from io import BytesIO
        data = f.read_bytes() if f.exists() else b"".join(Path(str(f)+ext).read_bytes() for ext in (".0",".1"))
        assert hashlib.sha256(data).hexdigest() == a["sha256"]
        with Image.open(BytesIO(data)) as im:
            assert list(im.size) == a["size"]
            im.verify()
        if entry["sensor"] in ("CAMBOT","USGS TMA"):
            assert "bounds" not in entry and "point" in entry
        elif entry["sensor"] == "DMS L1B":
            assert entry["registration"]=="L1B-flight-2016-v2"
            assert entry["check_count"]>=6 and entry["median_m"]<6
            assert entry["date"]==entry["time"][:10]
        elif entry["sensor"] == "DMS detail":
            q = np.array(entry["quad"])
            assert q.shape == (4, 2) and np.isfinite(q).all()
            assert np.allclose(q[0] + q[2], q[1] + q[3])
            assert np.linalg.det(np.array([q[1] - q[0], q[3] - q[0]])) < 0
            assert np.allclose(entry["bounds"], np.r_[q.min(0), q.max(0)])
            assert (
                abs(np.linalg.norm(q[1] - q[0]) / a["size"][0] - entry["scale"]) < 1e-6
            )
            assert entry["registration"] == "flight-2016-v2"
            assert 1 < entry["scale"] < 3.0
        elif entry["sensor"] == "DMS":
            v = list(map(float, entry["polygon"].split()))
            corners = [tr.transform(x, y) for x, y in zip(v[1::2], v[::2])]
            l, b, r, t = entry["catalog_bounds"]
            assert l < 0 < r and b < 0 < t
            for actual, expected in zip(
                corners, [(l, b), (r, b), (r, t), (l, t), (l, b)]
            ):
                assert math.dist(actual, expected) < 1
            assert abs((r - l) / (t - b) * a["size"][1] / a["size"][0] - 1) < 0.005
        else:
            assert a["url"].endswith(f"/{entry['date']}/250m/5/{31+k//2}/{31+k%2}.jpeg")
            assert entry["bounds"] == [-98304, -98304, 98304, 98304] and a["size"] == [
                512,
                512,
            ]
report = json.loads((ref / "registration.json").read_text())
assert report["ice_motion"] is False and report["flight_matches"] >= 30
assert report["station_max_pair_m"] < 12
assert len(report["layers"]) == 12
for e, rec in zip(entries[:12], report["layers"], strict=True):
    assert rec["id"] == e["id"] and rec["file"] == e["files"][0]["file"]
    assert e["registration"] == "flight-2016-v2"
    w, h = e["files"][0]["size"]
    q = np.array(e["quad"])
    assert np.isfinite(q).all() and q.shape == (4, 2)
    assert np.allclose(q[0] + q[2], q[1] + q[3])
    assert np.allclose(e["bounds"], np.r_[q.min(0), q.max(0)])
    assert np.linalg.det(np.array([q[1] - q[0], q[3] - q[0]])) < 0
    assert abs(np.linalg.norm(q[1] - q[0]) / w - e["scale"]) < 1e-6
    corners = np.array([[0, 0], [w, 0], [w, h], [0, h]]) - 0.5
    assert (
        np.max(
            abs(
                np.c_[corners, np.ones(4)] @ np.array(rec["transform_pixel_centres"]).T
                - q
            )
        )
        < 1e-6
    )
    if e["sensor"] == "DMS":
        assert rec["inliers"] >= 12 and rec["checks"] >= 2
    elif rec is report["layers"][0]:
        assert np.linalg.norm(np.array(rec["transform_pixel_centres"]) @ [*report["pole_detail_pixel"], 1]) < 1e-6
        assert report["flight_matches"] >= 40
    else:
        assert len(rec["check_grid_m"]) == 2 and max(rec["check_grid_m"]) < 12
print("12 station transforms agree with pixel edges and report. Ice correction off.")
assert len(seen) == 79
archive = json.loads((ref/"archive-registration.json").read_text())
assert len(archive)==30
originals={v["filename"]:v["sha256"] for v in json.loads((ref/"archive-manifest.json").read_text())}
for record in archive:
    e,=[row for row in entries if row["id"]==record["id"]]
    assert record["file"] in e["original"] and record["ice_motion"] is False
    w,h=e["files"][0]["size"]
    assert record["crop_start"]==[0,0] and [w,h]==record["original_size"]
    assert e["files"][0]["file"]==record["file"]
    assert e["files"][0]["sha256"]==originals[record["file"]]
    assert np.array_equal(np.array(record["crop_stop"])-record["crop_start"],[w,h])
    a=np.array(record["fitted_transform"])
    pixels = np.array([[0,0],[w,0],[w,h],[0,h]])+record["crop_start"]-.5
    q=pixels@a[:,:2].T+a[:,2]
    assert np.linalg.det(a[:,:2])<0 and np.max(abs(q-e["quad"]))<1e-6
    assert np.allclose(np.r_[q.min(0),q.max(0)],e["bounds"])
    assert abs(np.linalg.norm(a[:,0])-e["scale"])<1e-6
    assert record["inliers"]>=18 and np.isclose(np.median(record["check_residuals_m"]),e["median_m"])
print("30 full-frame transforms, source file identity, check statistics and edge placement passed.")
print(
    "Offline references: 73 entries, 79 images, hashes, dimensions, DMS corners, CAMBOT separation and EPSG:3031 tile order passed."
)
assert len(json.loads((root / "assets/presets.json").read_text())) >= 20
cases = json.loads((root / "tests/proj-reference.json").read_text())
# Independent Python transcription of the Rust forward/inverse equations; not execution of Rust.
e2 = 0.0066943799901413165
e = math.sqrt(e2)
A = 6378137
T = lambda p: math.tan((math.pi / 2 - p) / 2) / (
    (1 - e * math.sin(p)) / (1 + e * math.sin(p))
) ** (e / 2)
maxerr = 0
maxround = 0
for c in cases:
    s, lon0, lat0 = (-1, 0, 71) if c["pole"] == "south" else (1, -45, 70)
    p = math.radians(lat0)
    k = A * math.cos(p) / math.sqrt(1 - e2 * math.sin(p) ** 2) / T(p)
    lat, lon = c["ll"]
    r = k * T(math.radians(s * lat))
    l = math.radians(lon - lon0)
    x = r * math.sin(l)
    y = -s * r * math.cos(l)
    maxerr = max(maxerr, math.hypot(x - c["xy"][0], y - c["xy"][1]))
    if r < 1e-9:
        continue
    v = r / k
    q = math.pi / 2 - 2 * math.atan(v)
    for _ in range(12):
        q = math.pi / 2 - 2 * math.atan(
            v * ((1 - e * math.sin(q)) / (1 + e * math.sin(q))) ** (e / 2)
        )
    rr = k * T(q)
    maxround = max(maxround, abs(rr - r))
assert maxerr < 1e-6 and maxround < 1e-6
print(
    f"Python transcription / PROJ: {len(cases)} cases; maximum forward error {maxerr:.3g} m; inverse radial round-trip {maxround:.3g} m"
)
with tempfile.TemporaryDirectory() as d:
    p = Path(d)
    tif = p / "fixture.tif"
    out = p / "embedded.json"
    package = p / "image.json"
    with rasterio.open(
        tif,
        "w",
        driver="GTiff",
        height=32,
        width=32,
        count=3,
        dtype="uint8",
        crs="EPSG:3031",
        transform=from_origin(-16, 16, 1, 1),
    ) as f:
        f.write(np.full((3, 32, 32), 127, np.uint8))
    args = [
        sys.executable,
        str(root / "tools/bundle_imagery.py"),
        str(tif),
        "--test",
        "--radius",
        "20",
        "--resolution",
        "1",
        "--out",
        str(out),
        "--package",
        str(package),
    ]
    subprocess.run(args, check=True)
    a = json.loads(out.read_text())
    b = json.loads(package.read_text())
    assert (
        a == [b]
        and b["test"]
        and b["bounds"] == [-16, -16, 16, 16]
        and b["crs"] == "EPSG:3031"
    )
    subprocess.run(args + ["--append"], check=True)
    assert len(json.loads(out.read_text())) == 2
print(
    "Native imagery resource builder: crop, CRS, package, and append verified. No test imagery retained."
)

# The optional gallery is separate. Check its public metadata against the index.
import csv
with (root / "source-index.csv").open(encoding="utf-8-sig", newline="") as fp:
    rows = list(csv.reader(fp))[1:]
expected = {
    "offline-" + row[2]: row[6] if row[0] == "USGS TMA" else row[8]
    for row in rows
    if (row[0] == "USGS TMA" and row[6])
    or (row[0] in ("IODMS1B v1", "IOCAM1B v1") and row[4] == "Catalogue only")
}
photos = json.loads((root / "assets/reference/supplement.json").read_text())
assert len(photos) == len(expected) == 122
assert {item["id"]: item["original"] for item in photos} == expected
assert len({item["files"][0]["file"].lower() for item in photos}) == 122
for item in photos:
    entry, = item["files"]
    assert entry["file"] == item["original"].rsplit("/", 1)[1]
    assert 0 < entry["bytes"] <= 16 * 1024 * 1024
    assert len(bytes.fromhex(entry["sha256"])) == 32
    assert "bounds" not in item and "quad" not in item
print("All 122 optional gallery entries match the source index.")
