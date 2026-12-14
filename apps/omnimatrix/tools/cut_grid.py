"""Example: cuts one picture with many characters on white into one transparent PNG each, for pack.py.
Usage: cut_grid.py <grid picture> <output folder>. The cell positions and names below fit one particular 640x852 picture:
change them for yours. The picture itself is not in this repository (see docs/pictures-and-sounds.md)."""
import re,sys
from collections import deque
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageOps
cells=[]
for r in range(5):
    for c in range(8): cells.append((80*c,[0,87,172,258,344][r],80*c+80,[87,172,258,344,428][r]))
for r,(a,b) in enumerate([(428,535),(535,644),(644,752),(752,852)]):
    for c in range(2): cells.append((0 if c==0 else 160,a,160 if c==0 else 320,b))
for a,b in [(425,511),(511,597),(597,683),(683,768),(768,852)]:
    for c in range(4): cells.append((320+80*c,a,400+80*c,b))
im=Image.open(sys.argv[1]); out=Path(sys.argv[2]); im=im.convert('RGB'); W,H=im.size; px=im.load()
M={0:'Pesky Dust',1:'Bullfrag',2:'Kickin Hawk',3:'Walkatrout',4:'Chromastone',5:'Eatle',6:'Humungousaur',7:'Clockwork',8:'Crashhopper',9:'ChamAlien',10:'Toepick',11:'Bloxx',12:'NRG',13:'AmpFibian',14:'Jetray',15:'Armodrillo',16:'Ball Weevil',17:'Atomix',18:'Gutrot',19:'Gravattack',20:'Goop',21:'Echo Echo',22:'Alien X',23:'Spidermonkey',24:'Whampire',25:'Feedback',26:'The Worst',27:'Astrodactyl',28:'Swampfire',29:'Arctiguana',30:'Water Hazard',31:'Terraspin',32:'Mole-Stache',33:'Jury Rigg',35:'Fasttrack',36:'Lodestar',37:'Rath',38:'Brainstorm',39:'Big Chill',40:'Way Big',42:'Nanomech',46:'Shocksquatch',48:'Heatblast',49:'Stinkfly',50:'Four Arms',51:'XLR8',52:'Ghostfreak',53:'Ripjaws',54:'Frankenstrike',55:'Wildmutt',56:'Diamondhead',57:'Grey Matter',58:'Buzzshock',59:'Upchuck',60:'Ditto',61:'Spitter',62:'Upgrade',63:'Cannonbolt',64:'Eye Guy',65:'Snare-oh',66:'Wildvine',67:'Blitzwolfer'}
SOLID={'Echo Echo','Atomix','Cannonbolt','Way Big','Alien X','Gutrot'}   # white bodies: never punch holes
GAPS={'Four Arms','Bloxx','Water Hazard','Gravattack','Terraspin','Jetray','Clockwork','NRG','Swampfire','Astrodactyl','Crashhopper','Ball Weevil','Eye Guy','Goop','Wildvine','Jury Rigg','Armodrillo','Way Big','Brainstorm'}
def comps(ok):
    seen=bytearray(W*H); r=[]
    for s in range(W*H):
        if seen[s] or not ok[s]: continue
        seen[s]=1; q=deque([s]); c=[]
        while q:
            p=q.popleft(); c.append(p); x,y=p%W,p//W
            for n,g in ((p-1,x>0),(p+1,x<W-1),(p-W,y>0),(p+W,y<H-1)):
                if g and not seen[n] and ok[n]: seen[n]=1; q.append(n)
        r.append(c)
    return r
light=bytearray(min(px[i%W,i//W])>226 for i in range(W*H))
cells=[(a-(4 if a%320 else 0),b,c-(4 if c<640 and c%320 else 0),e) for a,b,c,e in cells]
cell=lambda x,y: next((i for i,(a,b,c,e) in enumerate(cells) if a<=x<c and b<=y<e),None)
fg=bytearray(b'\1'*(W*H)); big=max(comps(light),key=len)
for p in big: fg[p]=0
for c in comps(light):
    if c is big or len(c)==len(big): continue
    x=sum(p%W for p in c)/len(c); y=sum(p//W for p in c)/len(c); n=M.get(cell(x,y))
    mean=sum(min(px[p%W,p//W]) for p in c)/len(c)
    if (n in GAPS and len(c)>9 and mean>234) or (len(c)>14 and mean>243 and n not in SOLID):
        for p in c: fg[p]=0
by={}
for c in comps(fg):
    if len(c)<12: continue
    k=cell(sum(p%W for p in c)/len(c),sum(p//W for p in c)/len(c)); 
    a,b,e,f=cells[k]; xs=[p%W for p in c]; ys=[p//W for p in c]
    if min(xs)<a-7 or max(xs)>e+7 or min(ys)<b-7 or max(ys)>f+7:
        for p in c: by.setdefault(cell(p%W,p//W),[]).append(p)
    else: by.setdefault(k,[]).extend(c)
src=open(Path(__file__).resolve().parents[1]/'src/scene.rs',encoding='utf-8').read(); names=re.findall(r'"([^"]+)"',src[src.index('NAMES:'):src.index('];',src.index('NAMES:'))])
assert sorted(M.values())==sorted(names),set(names)^set(M.values())
inv={v:k for k,v in M.items()}
for j,n in enumerate(names):
    cs=by[inv[n]]; m=Image.new('L',(W,H)); q=m.load()
    for p in cs: q[p%W,p//W]=255
    # drop specks left by a neighbour
    keep=bytearray(W*H)
    for p in cs: keep[p]=1
    parts=comps(keep); top=max(map(len,parts))
    for c in parts:
        if len(c)<top*.012+8:
            for p in c: q[p%W,p//W]=0
    box=m.getbbox(); k=5
    up=lambda z: ImageOps.expand(z.crop(box),2).resize(((box[2]-box[0]+4)*k,(box[3]-box[1]+4)*k),Image.LANCZOS)
    a=up(m).filter(ImageFilter.GaussianBlur(1.8)).point(lambda v:max(0,min(255,(v-160)*4+128)))
    o=up(im.filter(ImageFilter.UnsharpMask(1.2,120,0))).convert('RGB'); o.putalpha(a); o=o.crop(a.getbbox()); o.save(out/(n.lower().replace(' ','-')+'.png'))
