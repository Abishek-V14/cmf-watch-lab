"""Counts crown clicks lost in a face's Colour page: 48 clicks each way, 6 steps are perfect (the firmware moves every 8th click).
First: face_drive.py crown <face> head hold:233,233 tap:233,416 w3 shot keep"""
import sys,time,io
from pathlib import Path
from PIL import Image
R=Path(__file__).resolve().parents[2]/'third_party/cmf-watch-utils/runs/crown'; L=R/'uart0.log'
def frame():
    while True:
        try: im=Image.open(io.BytesIO((R/'frame.ppm').read_bytes())).convert('RGB'); im.load(); return im
        except Exception: time.sleep(.01)
pal=dict(orange=(177,41,12),blue=(44,53,166),grey=(64,64,68),white=(168,168,168),red=(144,14,23),yellow=(178,130,0),green=(16,120,55),cyan=(26,100,165),purple=(70,35,155),pink=(160,40,80))
def sel():
    px=frame().getpixel((434,233)); return min(pal,key=lambda k:sum((a-b)**2 for a,b in zip(pal[k],px)))
N=list(pal)

def snd(x):
    with open(R/'input.txt','a',newline='\n') as f: f.write(x+'\n')
def home():
    for _ in range(9):
        if sel()=='orange': return
        for k in range(13): snd(f't 1 430 {190+100*k//12}'); time.sleep(.04)
        snd('t 0 430 290'); time.sleep(1.2)
o=[]
for gap in (.03, .06, .12):
    home(); off=len(L.read_bytes())
    for _ in range(48): snd('r 80'); time.sleep(gap)
    time.sleep(1.5); s=N.index(sel())
    home(); 
    for _ in range(48): snd('r -80'); time.sleep(gap)
    time.sleep(1.5); o.append(f'{int(gap*1000)}ms {s}/{N.index(sel())}')
print('  '.join(o))
