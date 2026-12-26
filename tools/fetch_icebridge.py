#!/usr/bin/env python3
"""Maintainer-only, one-time NASA Earthdata Cloud search/download. No OSM connections.
Use a normal Earthdata Login for the data. The editor itself never connects to any server.
"""
import argparse,json,math
from pathlib import Path

def main():
 p=argparse.ArgumentParser(description=__doc__)
 p.add_argument('--date',default='2018-11-03');p.add_argument('--pole',choices=['south','north'],default='south')
 p.add_argument('--collection',choices=['CAMBOT','DMS'],default='CAMBOT')
 p.add_argument('--radius-km',type=float,default=3.6,help='Polar search radius; 3.6 km covers corners of 5 km square')
 p.add_argument('--directory',type=Path,default=Path('icebridge-frames'))
 p.add_argument('--limit',type=int,default=150,help='Abort if candidate count exceeds limit')
 p.add_argument('--download',action='store_true',help='List only unless explicitly asked to download')
 p.add_argument('--manifest',type=Path,default=Path('icebridge-granules.json'))
 p.add_argument('--only',action='append',help='Repeat with exact concept ID or granule name to limit download')
 a=p.parse_args()
 if not 0<a.radius_km<=20 or a.limit<1:p.error('Invalid radius or limit')
 try:import earthaccess
 except ImportError:raise SystemExit('Install earthaccess: python -m pip install earthaccess')
 short,version=('IOCAM1B','002') if a.collection=='CAMBOT' else ('IODMS1B','001')
 # Use overlapping sectors so the exact pole/antimeridian does not need a single degenerate polygon.
 # CMR geometries at the pole can omit candidates; verify footprints and source coverage in Earthdata Search.
 span=a.radius_km/110.0; south,north=(-90,-90+span) if a.pole=='south' else (90-span,90)
 found={}
 for west in (-180,-90,0,90):
  results=earthaccess.search_data(short_name=short,version=version,temporal=(a.date+'T00:00:00Z',a.date+'T23:59:59Z'),bounding_box=(west,south,west+90,north),count=a.limit+1)
  for g in results:
   meta=g.get('meta',{});umm=g.get('umm',{});key=meta.get('concept-id') or umm.get('GranuleUR')
   if key:found[key]=g
 if not found:raise SystemExit('No matching candidates; check actual flight coverage and search by date/flight in Earthdata Search. No imagery was downloaded.')
 if len(found)>a.limit:raise SystemExit(f'{len(found)} candidates exceeds --limit. Narrow radius/date or inspect granules first.')
 records=[]
 for key,g in sorted(found.items()):
  umm=g.get('umm',{});name=umm.get('GranuleUR','');links=g.data_links(access='external');record={'concept_id':key,'granule':name,'links':links,'spatial_extent':umm.get('SpatialExtent'),'temporal_extent':umm.get('TemporalExtent')};records.append(record);print(key,name,*links,sep='\n  ')
 a.manifest.write_text(json.dumps({'collection':short,'version':version,'date':a.date,'pole':a.pole,'search_radius_km':a.radius_km,'granules':records},indent=2,default=str))
 print(f'{len(found)} candidate granules; manifest: {a.manifest}')
 if a.download:
  selected=[g for key,g in found.items() if not a.only or key in a.only or g.get('umm',{}).get('GranuleUR') in a.only]
  if not selected:raise SystemExit('No selected granules match --only')
  earthaccess.login(strategy='interactive',persist=False);a.directory.mkdir(parents=True,exist_ok=True)
  files=earthaccess.download(selected,str(a.directory));print(f'Downloaded {len(files)} files; inspect CRS, footprint, actual date and rights before bundling.')
if __name__=='__main__':main()
