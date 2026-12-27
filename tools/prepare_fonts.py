"""Verify and stage additional unmodified SIL OFL 1.1 fonts before Cargo builds."""
from pathlib import Path
import hashlib
from urllib.request import urlopen
import time

ROOT = Path(__file__).resolve().parents[1] / 'assets' / 'type'
FONTS = {
    "NotoSansEgyptianHieroglyphs.ttf": "04108b2f009bcb917df82f6aa59eea4baf02af28cd5f07e7fffb6c162454c87b",
    "unifont.otf": "0ff8da810d395c4211187c4a2dcb5e0daf93a97e175ffc68f1a96d99d622a8e7",
    "unifont_upper.otf": "3d2b61b5f5b30cd161932f5d0dd6c66a65bcb8e3a25d2430aebe21f2f875140d",
    "NotoSans.ttf": "b85c38ecea8a7cfb39c24e395a4007474fa5a4fc864f6ee33309eb4948d232d5",
    "NotoSansArabic.ttf": "ceea25b464a656dc3b26849bab9356740401af62aedf1bfa8b7f0d9b75925b1b",
    "NotoSansHebrew.ttf": "a7fa16fffb27bedb060a0866267c29e9859aeb9c21cc33f5b3aaf6eb062eca85",
    "TC.otf": "dce08bd4fd91aa8aa76ed8fea4b694c2dfb8550f67871e326843212ddbeb88b4",
}
ROOT.mkdir(exist_ok=True)
for name, digest in FONTS.items():
    path = ROOT / name
    if path.exists() and hashlib.sha256(path.read_bytes()).hexdigest() == digest:
        continue
    font = path.stem
    rel = ("noto-cjk/main/Sans/OTF/TraditionalChinese/NotoSansCJKtc-Regular.otf"
           if name == "TC.otf" else f"noto-fonts/main/hinted/ttf/{font}/{font}-Regular.ttf")
    url = "https://raw.githubusercontent.com/notofonts/" + rel
    if font.startswith("unifont"):
        url = f"https://unifoundry.com/pub/unifont/unifont-18.0.02/font-builds/{font}-18.0.02.otf"
    for attempt in range(3):
        try:
            with urlopen(url, timeout=90) as response:
                data = response.read(18000000)
            break
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2)
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected font digest: " + name)
    path.write_bytes(data)
