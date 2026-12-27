FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git npm python3-mapnik postgresql-16-postgis-3 postgresql-16 osm2pgsql fonts-noto-core fonts-noto-cjk fonts-noto-extra fonts-dejavu-core && rm -rf /var/lib/apt/lists/*
RUN npm install -g carto@1.2.0
WORKDIR /style
RUN git init && git fetch --depth=1 https://github.com/openstreetmap-carto/openstreetmap-carto.git 104dc51f8a98517010e3954109675559904db179 && git checkout --detach FETCH_HEAD
COPY prepare.py render.py ./
RUN python3 prepare.py
ENV PATH="/usr/lib/postgresql/16/bin:$PATH" PGHOST=/tmp PGDATA=/tmp/gisdb
USER postgres
ENTRYPOINT ["python3","/style/render.py"]
