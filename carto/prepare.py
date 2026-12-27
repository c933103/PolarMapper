"""Compile upstream CartoCSS in each metre-based polar CRS."""
from pathlib import Path
import subprocess
import re
from xml.etree import ElementTree as ET

source = Path("project.mml").read_text()
flex = Path("openstreetmap-carto-flex.lua").read_text()
for epsg, proj in [
    (3031, "+proj=stere +lat_0=-90 +lat_ts=-71 +lon_0=0"),
    (3413, "+proj=stere +lat_0=90 +lat_ts=70 +lon_0=-45"),
]:
    srs = proj + " +datum=WGS84 +units=m +no_defs"
    mml = re.sub(r'&srs "[^"]+"', f'&srs "{srs}"', source).replace("3857", str(epsg))
    lua = flex.replace("type = definition.geometry_type,", f"type = definition.geometry_type, projection = {epsg},")
    lua = lua.replace("transform(3857)", f"transform({epsg})")
    assert "3857" not in lua and f"projection = {epsg}" in lua
    Path(f"{epsg}.lua").write_text(lua)
    Path(f"{epsg}.mml").write_text(mml)
    xml = subprocess.check_output(["carto", "-a", "3.0.22", f"{epsg}.mml"])
    root = ET.fromstring(xml)
    assert root.get("srs") == srs and len(root.findall("Layer")) > 40
    assert all(layer.get("srs") == srs for layer in root.findall("Layer"))
    assert b"3857" not in xml and b"+proj=merc" not in xml
    Path(f"{epsg}.xml").write_bytes(xml)
