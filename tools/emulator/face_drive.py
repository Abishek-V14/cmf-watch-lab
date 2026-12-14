"""Runs a face in the stock-firmware emulator and drives it.
face_drive.py <run name> <face file, or - to go on with that run> <head|gui> <step>...
Steps: w2 (wait)  tap:x,y  hold:x,y  drag:x,y,x,y  r80 (crown click)  crown (press)  shot  keep (leave it running)
Shots land in out/sheet.png. APP=<app.bin> tries a patched firmware, in the emulator only."""
import os,subprocess,sys,time,shutil
from pathlib import Path
from PIL import Image
ROOT = Path(__file__).resolve().parents[2]
U, S = ROOT / "third_party/cmf-watch-utils", ROOT / "third_party/cmf-watch-sdk"
MSYS = os.environ.get("CMF_MSYS", "C:/msys64")
OUT = ROOT / "out"; OUT.mkdir(exist_ok=True)
R = U/'runs'/sys.argv[1]; face,mode=sys.argv[2:4]
def kill(n): subprocess.run(['powershell','-NoProfile','-Command',f"Get-CimInstance Win32_Process | ? {{$_.CommandLine -match 'runs.{n}' -and $_.Name -match 'qemu|cmf-watch'}} | % {{Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue}}"],capture_output=True)
if face!='-':
    kill(sys.argv[1]); time.sleep(1); shutil.rmtree(R,ignore_errors=True)
    c=[str(U/'.venv/Scripts/cmf-watch-utils.exe'),'emu','run','--fixtures','fixtures','--qemu','runtime/qemu-system-arm.exe','--rom','runtime/compat.bin','--runtime-dir',MSYS + '/ucrt64/bin','--watch-face',face,'--seconds','7200','--qmp-port','45999','--output',f'runs/{sys.argv[1]}']+(['--headless'] if mode=='head' else [])
    if os.environ.get('APP'): c+=['--app',os.environ['APP']]
    subprocess.Popen(c,cwd=U,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=0x208)
    t=time.time()
    while time.time()-t<100:
        try:
            if 'launcher enter' in (R/'uart0.log').read_text(errors='ignore'): break
        except OSError: pass
        time.sleep(1)
    time.sleep(3)
    import socket,json
    for _ in range(6):
        q=socket.create_connection(('127.0.0.1',45999),5); f=q.makefile('rw'); f.readline()
        def cmd(n,**a):
            f.write(json.dumps({'execute':n,'arguments':a})+'\n'); f.flush()
            while True:
                r=json.loads(f.readline())
                if 'return' in r or 'error' in r: return r
        cmd('qmp_capabilities'); cmd('human-monitor-command',**{'command-line':'gdbserver tcp::45998'})
        g=OUT/'awake.gdb'; g.write_text('set architecture armv7e-m\ntarget remote :45998\nset $c = *(unsigned *)0x38037D14\nif $c >= 0x38000000 && $c < 0x38800000\n set *(unsigned *)$c = 0xffffffff\n printf "awake ok\\n"\nend\ndetach\n')
        o=subprocess.run([MSYS + '/ucrt64/bin/gdb-multiarch.exe','-batch','-x',str(g)],capture_output=True,text=True,timeout=60)
        cmd('human-monitor-command',**{'command-line':'gdbserver none'}); q.close()
        if 'awake ok' in o.stdout: print('awake ok'); break
        print(o.stdout[-200:],o.stderr[-300:]); time.sleep(2)
def snd(*l):
    with open(R/'input.txt','a',newline='\n') as f: f.write(''.join(x+'\n' for x in l))
shots=[]
for s in sys.argv[4:]:
    k,_,a=s.partition(':'); v=[int(x) for x in a.split(',')] if a and k!='shot' else []
    if k=='tap': snd(f't 1 {v[0]} {v[1]}'); time.sleep(.15); snd(f't 0 {v[0]} {v[1]}'); time.sleep(1.5)
    elif k=='hold': snd(f't 1 {v[0]} {v[1]}'); time.sleep(1.5); snd(f't 0 {v[0]} {v[1]}'); time.sleep(2)
    elif k=='drag':
        for i in range(13): snd(f't 1 {v[0]+(v[2]-v[0])*i//12} {v[1]+(v[3]-v[1])*i//12}'); time.sleep(.04)
        snd(f't 0 {v[2]} {v[3]}'); time.sleep(2)
    elif k=='crown': snd('c 1'); time.sleep(.1); snd('c 0'); time.sleep(3)
    elif k=='shot':
        for _ in range(20):
            try: im=Image.open(R/'frame.ppm').convert('RGB'); im.load(); break
            except Exception: time.sleep(.05)
        shots.append(im.resize((298,298)))
    elif k[0]=='w': time.sleep(float(k[1:]))
    elif k[0]=='r': snd('r '+k[1:]); time.sleep(.7)
if not shots: sys.exit()
c=Image.new('RGB',(1200,300*((len(shots)+3)//4)))
for i,m in enumerate(shots): c.paste(m,(i%4*300,i//4*300))
c.save(OUT/'sheet.png')
if mode=='head' and 'keep' not in sys.argv: kill(sys.argv[1])
