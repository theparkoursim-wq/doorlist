"""Chooses the threshold on one group of people and scores it on the other."""
import sys,numpy as np,random,collections
R=[l.split() for l in open(sys.argv[1])]
P=collections.defaultdict(list); none=collections.Counter(); tot=collections.Counter()
for r in R:
    h,l,k,px=int(r[0]),r[1],r[2],int(r[3]); tot[h,k,px]+=1
    if r[-1]=='none': none[h,k,px]+=1; continue
    P[h,k,px].append((l,np.array([float(x) for x in r[-1].split(',')]),float(r[5])))
def scores(h,px,mode,fam=5,seed=3):
    e=collections.defaultdict(list); [e[l].append(v) for l,v,_ in P[h,'enrol',92]]
    ids=sorted(e); random.Random(seed).shuffle(ids); homes=[ids[i:i+fam] for i in range(0,len(ids),fam)]
    def s(v,l):
        a=np.array(e[l])@v; 
        if mode=='max': return a.max()
        m=np.mean(e[l],0); return float(m@v/np.linalg.norm(m))
    gen=[];wrong=[];imp=[]
    for l,v,_ in P[h,'known',px]:
        for H in homes:
            c=[(s(v,x),x) for x in H]; b=max(c)
            if l in H: (gen if b[1]==l else wrong).append(b[0])
            else: imp.append(b[0])
    for l,v,_ in P[h,'stranger',px]:
        for H in homes: imp.append(max(s(v,x) for x in H))
    return map(np.array,(gen,wrong,imp))
for mode in('max','mean'):
    print(mode)
    pool=np.sort(np.concatenate([list(scores(0,px,mode))[2] for px in(32,48,64)]))
    for fp in(.01,.001,.0003):
        T=pool[int(len(pool)*(1-fp))]; row=[]
        for px in(24,32,48,64):
            g,w,i=scores(1,px,mode); n=tot[1,'known',px]
            row.append(f'{px}px: stranger named {np.mean(i>T)*100:.2f}% wrong name {np.sum(w>T)/n*100:.1f}% missed {100-np.sum(g>T)/n*100:.0f}% noface {none[1,"known",px]/n*100:.0f}%')
        print(f' T={T:.3f}  '+' | '.join(row))
print('chosen: a name from 0.44, a stranger below 0.30')
for px in (32,48,64):
    g,w,i=scores(1,px,'max'); n=len(g)+len(w)
    print(f'{px}px: {len(i)} checks, strangers given a name {(i>=.44).sum()}, known people missed {(1-(g>=.44).sum()/n)*100:.1f}%, called strangers {((g<.3).sum()+(w<.3).sum())/n*100:.1f}%')

def visits(h,px,same=.44,other=.30,fam=5,seed=3):
    """The program's own rule: all looks at one person, judged together."""
    e=collections.defaultdict(list); [e[l].append(v) for l,v,_ in P[h,'enrol',92]]
    ids=sorted(e); random.Random(seed).shuffle(ids); homes=[ids[i:i+fam] for i in range(0,len(ids),fam)]
    like=lambda v,x: float((np.array(e[x])@v).max())
    def rule(looks,H):
        how,who=max((np.mean([like(v,x) for v in looks]),x) for x in H)
        agree=sum(max((like(v,x),x) for x in H)[1]==who and like(v,who)>=other for v in looks)
        return who if how>=same and agree*3>=len(looks)*2 else ('stranger' if how<other else 'cannot tell')
    c=collections.Counter()
    for half in (0,1):
        by=collections.defaultdict(list); [by[l].append(v) for l,v,_ in P[half,'known',px]]
        for l,looks in by.items():
            if len(looks)<3: continue
            for H in homes:
                r=rule(looks,H); r='name' if r not in ('stranger','cannot tell') and r!=l else 'right' if r==l else r
                c['known' if l in H else 'other',r]+=1
    return c
for px in (32,48,64):
    for h in (0,1):
        print('visits, group',h,f'{px}px',dict(sorted(visits(h,px).items())))
