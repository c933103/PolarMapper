#!/usr/bin/env python3
"""Prepare a native Polar Mapper raster resource from locally acquired GeoTIFFs.
No network requests. Input must be properly georeferenced and licensed for OSM tracing.
"""
import argparse, base64, hashlib, io, json, math, re
from pathlib import Path
import numpy as np
from PIL import Image
import rasterio
from rasterio.crs import CRS
from rasterio.transform import from_origin, array_bounds
from rasterio.warp import reproject, Resampling, transform_bounds
from rasterio.windows import from_bounds

ROOT=Path(__file__).resolve().parent
DEFAULT_SOURCE=''

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('files',nargs='+',type=Path,help='Local orthorectified RGB GeoTIFFs')
    ap.add_argument('--pole',choices=['south','north'],default='south')
    ap.add_argument('--radius',type=float,default=2500,help='Half-width of square crop in projected metres (default 2500)')
    ap.add_argument('--resolution',type=float,default=.75,help='Projected metres/pixel (default 0.75)')
    ap.add_argument('--date',default='',help='Acquisition date, not download date')
    ap.add_argument('--source',default=DEFAULT_SOURCE,help='Attribution and dataset identifier (<=255 characters)')
    ap.add_argument('--license',default='',help='Specific license or explicit tracing permission, mandatory')
    ap.add_argument('--out',type=Path,default=ROOT.parent/'assets'/'embedded-imagery.json',help='Native embedded raster list')
    ap.add_argument('--append',action='store_true',help='Keep prior embedded rasters')
    ap.add_argument('--package',type=Path,help='Also write portable imagery JSON')
    ap.add_argument('--test',action='store_true',help='Mark as non-geographic test imagery; exports are blocked')
    args=ap.parse_args()
    if args.test:
        args.date=args.date or 'test'
        args.source=args.source or 'Synthetic test only'
    if not args.test and not args.license.strip(): ap.error('Specify verified licensing/permission using --license')
    if not 0<args.radius<=100000 or not 0<args.resolution<=1000: ap.error('Invalid crop or resolution')
    if not args.source.strip() or len(args.source)>255 or not args.date.strip(): ap.error('Valid source and date required')
    crs=CRS.from_epsg(3031 if args.pole=='south' else 3413)
    # Find only the source-covered portion of the requested square, before allocation.
    good=[]; bbox=[]; r=args.radius
    for f in args.files:
        with rasterio.open(f) as src:
            if not src.crs or src.count not in (3,4) or any(x!='uint8' for x in src.dtypes): raise ValueError(f'{f}: expected georeferenced 8-bit RGB/RGBA GeoTIFF')
            if src.crs != crs: raise ValueError(f'{f}: expected native {crs}; reproject/orthorectify separately before using this tool')
            b=src.bounds; q=(max(-r,b.left),max(-r,b.bottom),min(r,b.right),min(r,b.top))
            if q[0]<q[2] and q[1]<q[3]: good.append(f); bbox.append(q)
    if not good: raise ValueError('No source frames intersect the requested polar area')
    res=args.resolution
    x0=math.floor(min(b[0] for b in bbox)/res)*res; y0=math.floor(min(b[1] for b in bbox)/res)*res
    x1=math.ceil(max(b[2] for b in bbox)/res)*res; y1=math.ceil(max(b[3] for b in bbox)/res)*res
    w=round((x1-x0)/res); h=round((y1-y0)/res)
    if w*h>60_000_000 or max(w,h)>12000: raise ValueError(f'{w}×{h} exceeds the native mosaic limit; use a smaller crop or coarser resolution')
    tr=from_origin(x0,y1,res,res); rgb=np.zeros((h,w,4),dtype=np.uint8); metadata=[]
    for f in good:
        print('Reading',f.name,flush=True)
        with rasterio.open(f) as src:
            # Reproject only native projected imagery; no web tiles. Warp valid-data mask as well.
            mask=np.zeros((h,w),dtype=np.uint8)
            sm=src.dataset_mask()
            # NASA frames may contain black padding without nodata metadata. Preserve valid black
            # pixels if the source includes an explicit mask; otherwise leave imagery untouched.
            reproject(sm,mask,src_transform=src.transform,src_crs=src.crs,dst_transform=tr,dst_crs=crs,resampling=Resampling.nearest,src_nodata=0,dst_nodata=0)
            valid=mask>0
            if not valid.any(): continue
            for band in range(3):
                dest=np.zeros((h,w),dtype=np.uint8)
                reproject(rasterio.band(src,band+1),dest,src_transform=src.transform,src_crs=src.crs,dst_transform=tr,dst_crs=crs,resampling=Resampling.bilinear)
                rgb[:,:,band][valid]=dest[valid]
            rgb[:,:,3][valid]=255
            digest=hashlib.sha256()
            with f.open('rb') as fp:
                for chunk in iter(lambda:fp.read(1024*1024),b''): digest.update(chunk)
            metadata.append({'file':f.name,'sha256':digest.hexdigest()})
    if not np.any(rgb[:,:,3]): raise ValueError('No valid pixels in mosaic')
    buf=io.BytesIO(); Image.fromarray(rgb,'RGBA').save(buf,format='PNG',optimize=False,compress_level=6)
    package={'crs':str(crs),'bounds':[x0,y0,x1,y1],'date':args.date,'resolution':res,'source':args.source,'license':args.license,'files':metadata,'test':args.test,'data':'data:image/png;base64,'+base64.b64encode(buf.getvalue()).decode('ascii')}
    entries=json.loads(args.out.read_text(encoding='utf8')) if args.append and args.out.exists() else []
    if not isinstance(entries,list): raise ValueError('Embedded resource must be a JSON list')
    entries.append(package)
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(entries,separators=(',',':')),encoding='utf8')
    if args.package: args.package.write_text(json.dumps(package,separators=(',',':')),encoding='utf8')
    print(f'{args.out}: {w}×{h} pixels, {len(metadata)} frames, {len(buf.getvalue())/1e6:.2f} MB PNG, {100*np.mean(rgb[:,:,3]>0):.1f}% coverage of mosaic bounding box')

if __name__=='__main__': main()
