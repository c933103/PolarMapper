"""Register original IceBridge frames against flight-registered gallery layers without drift correction."""
import cv2 as cv, numpy as np, json, hashlib, sys, shutil
from pathlib import Path
from PIL import Image
cv.setNumThreads(3)
root=Path(__file__).resolve().parents[1]/'assets/reference'
bundled = sys.argv[1] == '--bundled'
src=Path(sys.argv[1]).resolve()
report=json.loads((root/'registration.json').read_text())
data=json.loads((root/'catalog.json').read_text())
def embed(name):
    path=root/name
    if path.suffix=='.tif' and path.stat().st_size>12_580_000:
        data=path.read_bytes()
        parts=[name+'.0',name+'.1']
        for part,content in zip(parts,[data[:10_000_000],data[10_000_000:]]):
            (root/part).write_bytes(content)
        path.unlink()
    else:
        parts=[name]
    chunks=', '.join(f'include_bytes!("{p}") as &[u8]' for p in parts)
    return f'    ("{name}", &[{chunks}]),\n'

def apply(a,p):
    return np.asarray(p)@a[:,:2].T+a[:,2]
def features(p,fine=False):
    with Image.open(p) as frame:
        original=np.array(frame.size)
        # Detect on overviews only, then convert centres to original pixels.
        im=np.asarray(frame.convert("L").resize(tuple((original*((.55 if fine else .38) if p.suffix==".tif" else (.90 if fine else .64))).astype(int)),Image.Resampling.LANCZOS))
    if im is None: raise ValueError(p)
    # A mild contrast boost helps resolve fine tracks in snow.
    im=cv.createCLAHE(clipLimit=3,tileGridSize=(32,32)).apply(im)
    key,desc=cv.SIFT_create(nfeatures=4500,contrastThreshold=.021).detectAndCompute(im,None)
    return (np.array([k.pt for k in key])+.5)*original/im.shape[::-1]-.5, desc
def match(u,v):
    a,x=u;b,y=v
    bf=cv.BFMatcher()
    back={m.queryIdx:m.trainIdx for m,n in bf.knnMatch(y,x,k=2) if m.distance<.83*n.distance}
    ij=[(m.queryIdx,m.trainIdx) for m,n in bf.knnMatch(x,y,k=2) if m.distance<.8*n.distance and back.get(m.trainIdx)==m.queryIdx]
    if not ij:return np.zeros((0,2)),np.zeros((0,2))
    i,j=zip(*ij);return a[list(i)],b[list(j)]
def fit(f,U,V,T):
    a,b=match(U,V); b=apply(T,b)
    if len(a)<8: return print(f,'too few',len(a))
    # Reserve disjoint 120 m grid squares for checks, before fitting.
    hold=((np.floor(b[:,0]/120)+2*np.floor(b[:,1]/120))%4)==0
    # Sparse footprints may leave too few checks in the first class.
    # Reserve whole additional cells before fitting, without looking at errors.
    cells = np.floor(b / 120).astype(int)
    for cell in np.unique(cells[~hold], axis=0):
        if hold.sum() >= 6: break
        hold |= (cells == cell).all(axis=1)
    cv.setRNGSeed(41)
    A,mask=cv.estimateAffine2D(a[~hold],b[~hold],ransacReprojThreshold=7,maxIters=8000,confidence=.999,refineIters=15)
    if A is None:return
    m=mask.flatten().astype(bool)
    inside=b[~hold][m]
    err=np.linalg.norm(apply(A,a)-b,axis=1)
    print(f,len(a),len(inside),hold.sum(),np.round(np.percentile(err[hold],[25,50,75]),1) if hold.any() else '-',(err[hold]<12).sum(),np.round(np.ptp(inside,axis=0)),A.round(3).flatten(),flush=True)
    return a,b,hold,A,m
ties=Path(__file__).resolve().parent/'matches'
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def asset(p):
    with Image.open(p) as im:
        return dict(file=p.name,size=list(im.size),sha256=sha(p))
def main():
    records=json.loads((root/'archive-manifest.json').read_text())
    refs={}
    layers=[]
    archive=[]
    for row in records:
        name=row['filename']
        if Path(name).name!=name or '/' in name or '\\' in name:raise ValueError('Bad archive name')
        if bundled and not name.endswith('.tif'):
            continue
        p=src/name
        if bundled:
            p=root/name
            if not p.exists():
                p=work/name
                p.write_bytes(b''.join((root/(name+ext)).read_bytes() for ext in ('.0','.1')))
        if sha(p)!=row['sha256']:raise ValueError('Archive mismatch '+name)
        if p.suffix=='.JPG':
            item=next(e for e in data[:23] if e['original']==row['url'])
            shutil.copyfile(p,root/name)
            nav=p.with_suffix('.txt').read_text().splitlines()[1].split()
            item.setdefault('catalog_time',item['time'])
            item.update(files=[asset(root/name)],time=nav[1],camera=dict(lat=float(nav[3]),lon=float(nav[4]),altitude_m=float(nav[5]),roll=float(nav[8]),pitch=float(nav[9]),heading=float(nav[10])))
        if p.suffix!='.tif':continue
        f=name[12:17]
        fine=f in ('00329','00330','01207','04309')
        i={'2010':1,'2014':2,'2016':0}[name[18:22]]
        if '--rematch' in sys.argv:
            if (i,fine) not in refs:refs[i,fine]=features(root/data[i]['files'][0]['file'],fine)
            fit_out=fit(f,features(p,fine),refs[i,fine],np.array(report['layers'][i]['transform_pixel_centres']))
            if not fit_out: raise ValueError('Unmatched image '+name)
            a,b,hold,A,m=fit_out
            np.savez(ties/(f+'.npz'),a=a,b=b,hold=hold,A=A,m=m,reference='flight-2016-v2')
        with np.load(ties/(f+'.npz'),allow_pickle=False) as matches:
            if str(matches['reference']) != 'flight-2016-v2': raise ValueError('Stale ties, use --rematch')
            a,b,hold,A,m=(matches[k] for k in ['a','b','hold','A','m'])
        checks=np.linalg.norm(apply(A,a[hold])-b[hold],axis=1)
        inside=b[~hold][m]
        if (np.linalg.det(A[:,:2])>=0 or not np.isfinite(A).all() or len(inside)<18 or
            np.ptp(inside,axis=0).min()<400 or len(checks)<6 or np.median(checks)>6 or (checks<12).mean()<.60):
            raise ValueError('Insufficient registration support '+name)
        with Image.open(p) as im:
            sx,sy,_=im.tag_v2[33550]
            px,py,_,x0,y0,_=im.tag_v2[33922]
            if px or py or sx!=sy or im.tag_v2[34736][:2]!=(-71.,0.):raise ValueError('Unexpected source grid')
            native=np.array([[sx,0,x0+sx/2],[0,-sy,y0-sy/2]])
            native_err=np.linalg.norm(apply(native,a[~hold][m])-inside,axis=1)
            # Keep the complete source raster and fit the original outer pixel edges.
            w,h=im.size
            if min(w,h)<100 or max(w,h)>8192 or w*h>45000000: raise ValueError('Invalid full frame')
            start=np.array([0,0])
            stop=np.array([w,h])
            dest=root/name
            if not bundled and dest.resolve()==p.resolve(): raise ValueError("Keep the source archive separate from assets")
            if not bundled: shutil.copyfile(p,dest)
            q=apply(A,np.array([[0,0],[w,0],[w,h],[0,h]])-.5)
            rec=dict(id='L1B-'+row['cmr'],sensor='DMS L1B',
                     time=name[27:29]+':'+name[29:31]+':'+name[31:33]+'.'+name[33:35],frame=f,original=row['url'],files=[asset(p)],
                     registration='L1B-flight-2016-v2',scale=float(np.linalg.norm(A[:,0])),quad=q.tolist(),
                     bounds=np.r_[q.min(0),q.max(0)].tolist(),median_m=float(np.median(checks)),check_count=len(checks))
            rec['date']=name[18:22]+'-'+name[22:24]+'-'+name[24:26]
            rec['time']=rec['date']+'T'+rec['time']+'Z'
            layers.append(rec)
            archive.append(dict(id=rec['id'],file=name,grid='EPSG:3031',target=data[i]['id'],original_size=list(im.size),
              embedded_transform=native.tolist(),fitted_transform=A.tolist(),crop_start=start.tolist(),crop_stop=stop.tolist(),
              source_pixel_spacing=sx,source_grid_median_difference_m=float(np.median(native_err)),inliers=len(inside),
              checks=len(checks),median_relative_m=rec['median_m'],within_12_m=int((checks<12).sum()),max_relative_m=float(max(checks)),
              check_residuals_m=checks.tolist(),ice_motion=False))
            print(f,'source disagreement',round(np.median(native_err),1),'relative checks',len(checks),round(np.median(checks),2),flush=True)
    if len(layers)!=30: raise ValueError('Incomplete archive')
    final=data[:23]+sorted(layers,key=lambda e:(e['date'],e['time']),reverse=True)+json.loads((root/'extra-photos.json').read_text())
    files=[a['file'] for e in final for a in e['files']]
    if not bundled: (root/'bytes.rs').write_text('&[\n'+''.join(map(embed,files))+']\n')
    for name,obj in [('catalog',final),('archive-registration',archive)]:
        (root/(name+'.json')).write_text(json.dumps(obj,indent=2)+'\n')
if __name__=='__main__':
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        main()
