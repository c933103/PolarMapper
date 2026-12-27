"""Render a single clean OSM extract in a disposable container without networking."""
import subprocess as sp
import sys
from pathlib import Path
import mapnik

srid, width, height, *bounds = sys.argv[1:]
assert srid in ("3031","3413") and len(bounds) == 4
assert 1 <= int(width) <= 8192 and 1 <= int(height) <= 8192
Path("/tmp/cap.osm").write_bytes(sys.stdin.buffer.read())

def run(*args):
    sp.run(args, stdout=sys.stderr, check=True)

run("initdb", "-A", "trust", "--no-locale", "--encoding=UTF8")
run("pg_ctl", "-l", "/tmp/server.log", "-o", "-k /tmp -c listen_addresses='' -c jit=off", "-w", "start")
run("createdb", "gis")
sql = ["psql", "-X", "-v", "ON_ERROR_STOP=1", "-d", "gis"]
run(*sql, "-c", "CREATE EXTENSION postgis; CREATE EXTENSION hstore")
run("osm2pgsql", "-O", "flex", "-S", f"{srid}.lua", "-d", "gis", "/tmp/cap.osm")
for name in ["functions","common-values","line-widths"]:
    run(*sql, "-f", name + ".sql")
# The two supported caps are entirely ice sheet and ocean respectively.
# Carto's upstream external shapefiles end at the Mercator latitude limit.
surface = "icesheet_polygons" if srid == "3031" else "water_polygons"
run(*sql, "-c", f"""
CREATE TABLE water_polygons (way geometry(Polygon,{srid}));
CREATE TABLE icesheet_polygons (LIKE water_polygons);
CREATE TABLE icesheet_outlines (way geometry(LineString,{srid}), ice_edge text);
INSERT INTO {surface} VALUES (ST_MakeEnvelope(-200000,-200000,200000,200000,{srid}));
CREATE VIEW simplified_water_polygons AS SELECT * FROM water_polygons;
CREATE OR REPLACE FUNCTION carto_filter_antimeridian(way geometry) RETURNS geometry
LANGUAGE SQL IMMUTABLE PARALLEL SAFE AS 'SELECT $1';
""")
mapnik.register_fonts("/usr/share/fonts", recurse=True)
m = mapnik.Map(int(width), int(height))
mapnik.load_map(m, f"{srid}.xml", False)
m.zoom_to_box(mapnik.Box2d(*map(float,bounds)))
img = mapnik.Image(m.width, m.height)
mapnik.render(m, img)
sys.stdout.buffer.write(img.tostring("png"))
