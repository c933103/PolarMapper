# Local OpenStreetMap Carto

The interactive preview implements a subset of the upstream rules directly.
For the full stylesheet, build the local Linux image once with Docker Desktop
from the source root or the directory containing PolarMapper-x64.exe.

```
docker build -t polar-carto:104dc51 carto
```

Choose **OSM Carto → Render with Mapnik**. Each render sends the current server
extract (or the unedited baseline if no refresh is available) through stdin to
the configured Docker engine. Use a local Docker context. No credentials,
changeset text, imagery or unsaved geometry are sent. The container runs with
networking disabled and is discarded after rendering. Changing the viewport
returns to the fast preview. Render again for another extent.

Upstream [OpenStreetMap Carto](https://github.com/openstreetmap-carto/openstreetmap-carto/tree/104dc51f8a98517010e3954109675559904db179)
is CC0. The renderer changes osm2pgsql output and Carto layer projections to
EPSG:3031/3413, disables Mercator seam filtering and supplies cap-wide ice/ocean
backgrounds. Only the immediate pole regions are supported. This is a local
render with the upstream stylesheet, its own fonts and extract, so labels and
placement can differ from the Standard website. Original name tags are used.
