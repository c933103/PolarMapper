# SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
"""Check the shipped extents against both original ATS GeoPDFs and printed marks."""
from hashlib import sha256
from pathlib import Path
import re
import sys

import numpy as np
from pypdf import PdfReader
from pyproj import Proj, Transformer

SOURCE = (Path(__file__).resolve().parents[1] / "src/plan.rs").read_text()
PROJECT = Transformer.from_crs(4326, 3031, always_xy=True)
K = Proj("EPSG:3031").get_factors(0, -89.999).meridional_scale


def check(folder, n, key, digest, pixel_size, cross, bar, metres):
    path = folder / f"ATCM40_att0{n}_e.pdf"
    if not path.exists():
        path = folder / f"{n}.pdf"
    assert sha256(path.read_bytes()).hexdigest() == digest, path
    page = PdfReader(path).pages[0]
    w, h = map(float, page.mediabox[2:])
    assert np.allclose([w, h], np.array(pixel_size) * 72 / 480)
    view = page["/VP"][0].get_object()
    l, t, r, b = map(float, view["/BBox"])
    measure = view["/Measure"]
    assert list(measure["/LPTS"]) == [0, 1, 0, 0, 1, 0, 1, 1] and t > b
    ll = np.array(measure["/GPTS"], dtype=float).reshape(4, 2)
    corners = np.array(PROJECT.transform(ll[:, 1], ll[:, 0])).T
    pdf = np.array([[l, b], [l, t], [r, t], [r, b]])
    scale = np.array([(corners[2:, 0].mean() - corners[:2, 0].mean()) / (r-l),
                      (corners[1:3, 1].mean() - corners[[0, 3], 1].mean()) / (t-b)])
    origin = corners.mean(0) - scale * pdf.mean(0)
    bounds = np.r_[origin, origin + scale * [w, h]]
    literal = re.search(rf"const {key}_BOUNDS: .*?=\s*\[([^\]]+)\]", SOURCE).group(1)
    assert np.allclose(bounds, np.fromstring(literal, sep=","), rtol=0, atol=0.0001)
    error = max(np.linalg.norm(corners - (origin + scale * pdf), axis=1))
    pole = np.linalg.norm(origin + scale * [cross[0] * .15, h - cross[1] * .15])
    ratio = bar * .15 * scale[0] / (metres * K)
    print(f"{path.name}: max corner {error:.3f} m, pole {pole:.3f} m, bar {ratio-1:+.3%}")
    assert error < .3 and pole < 2 and abs(ratio - 1) < .002


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    # Pixel readings on the full 480 dpi sheets, origin at the top left.
    check(folder, 15, "OPS", "145a51896236474aeb2dbbc7e7acf546a030d1f2abd0895923e2539ae44d077e",
          (4080, 5280), (2006, 1608), 901, 1000)
    check(folder, 16, "STATION", "9ca1fd969eacf0a43c1e36a4aed7872bc60e07bb5988503587ff23d993fa3e86",
          (5280, 4080), (3262, 2367), 946, 500)
