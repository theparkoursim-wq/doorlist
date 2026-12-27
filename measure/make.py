"""Makes the test pictures: enrolled people, their other photos, and strangers.

    python measure/make.py <folder>

<folder>/data/lfw.parquet is the LFW face set (columns `label` and `image`).
Writes <folder>/probe and <folder>/list.txt. Then run
    cargo run --release --example prints <models> <folder>/list.txt <folder>/prints.txt
    python measure/score.py <folder>/prints.txt
"""
import sys,cv2,numpy as np,pyarrow.parquet as q,random,os,collections
root=sys.argv[1]; t=q.read_table(root+'/data/lfw.parquet'); random.seed(7); rng=np.random.default_rng(7)
lab=t['label'].to_pylist(); by=collections.defaultdict(list)
for i,l in enumerate(lab): by[l].append(i)
many=[l for l in by if len(by[l])>=7]; one=[l for l in by if len(by[l])==1]; random.shuffle(many); random.shuffle(one)
os.makedirs(root+'/probe',exist_ok=True); out=[]
def im(i):
    b=t['image'][i].as_py(); return cv2.imdecode(np.frombuffer(b['bytes'] if isinstance(b,dict) else b,np.uint8),1)
def bad(p,px):  # a face about px wide, seen by a cheap camera indoors
    s=px/92; p=cv2.resize(p,None,fx=s,fy=s,interpolation=cv2.INTER_AREA); p=cv2.GaussianBlur(p,(0,0),0.7)
    p=p.astype(np.float32)*rng.uniform(.45,.9)+rng.normal(0,5,p.shape); p=np.clip(p,0,255).astype(np.uint8)
    return cv2.imdecode(cv2.imencode('.jpg',p,[1,rng.integers(45,75).item()])[1],1)
def put(h,l,kind,px,k,p):
    f=f'{root}/probe/{h}_{l}_{kind}_{px}_{k}.png'; cv2.imwrite(f,p); out.append(f'{h} {l} {kind} {px} {f}')
for h in (0,1):
    for l in many[h*50:h*50+50]:
        ph=random.sample(by[l],7)
        for k in ph[:3]: put(h,l,'enrol',92,k,im(k))
        for k in ph[3:]:
            for px in (24,32,48,64): put(h,l,'known',px,k,bad(im(k),px))
    for l in one[h*250:h*250+250]:
        for px in (24,32,48,64): put(h,l,'stranger',px,by[l][0],bad(im(by[l][0]),px))
random.shuffle(out); open(root+'/list.txt','w').write('\n'.join(out)); print(len(many),len(one),len(out))
