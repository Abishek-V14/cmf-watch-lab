"""Emulator-only OTA test: stock virtual watch receives the patched image, reboots, host model installs it, then it is booted."""
import os,shutil,subprocess,sys,time
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
U, S = ROOT / "third_party/cmf-watch-utils", ROOT / "third_party/cmf-watch-sdk"
MSYS = os.environ.get("CMF_MSYS", "C:/msys64")
OUT = ROOT / "out"; OUT.mkdir(exist_ok=True)
o = OUT / 'ota'
shutil.rmtree(o,ignore_errors=True); o.mkdir(parents=True)
cli=str(U/'.venv/Scripts/cmf-watch-utils.exe'); rt=MSYS + '/ucrt64/bin'
com=['--fixtures','fixtures','--qemu','runtime/qemu-system-arm.exe','--rom','runtime/compat.bin','--runtime-dir',rt]
H,Q='17396','17397'; env=dict(os.environ,PATH=os.environ['PATH']+os.pathsep+rt.replace('/','\\'))
def start(name,args): return subprocess.Popen(args,cwd=U,env=env,stdout=open(o/f'{name}.log','w'),stderr=subprocess.STDOUT)
ps=[]; t=time.time(); say=lambda *a: print(f'{time.time()-t:6.0f}s',*a,flush=True)
try:
    net=start('netsim',[os.environ['WP2_NETSIMD'],'--instance','96','--hci-port',H,'--no-cli-ui','--no-web-ui']); ps.append(net); time.sleep(3)
    ps.append(start('stage',[cli,'emu','run',*com,'--nor',str(S/'runs/e2e/paired-nor.bin'),'--headless','--allow-reboot','--ota-snapshot','--hci-port',H,'--qmp-port',Q,'--seconds','3000','--output',str(o/'stage')])); time.sleep(8)
    rec=start('recover',[cli,'emu','recover',*com,'--reader','runtime','--gdb',rt+'/gdb-multiarch.exe','--qmp-port',Q,'--pending-nand',str(o/'stage/nand-staged.bin'),'--reset-timeout','3000','--output',str(o/'install')]); ps.append(rec); time.sleep(2)
    say('transfer start')
    ota=start('ota',[cli,'emu','ota','--protocol','stock','--hci-port',H,'--image',str(S/'target/fw-wp2-temp.bin'),'--transfer','--timeout','2400','--output',str(o/'transfer.json')]); ps.append(ota)
    say('transfer exit',ota.wait(2500)); say('install exit',rec.wait(300))
finally:
    if (o/'stage/uart0.log').is_file(): shutil.copy(o/'stage/uart0.log',OUT/'uart_ota.log')
    for p in ps:
        if p.poll() is None: subprocess.run(['taskkill','/T','/F','/PID',str(p.pid)],capture_output=True)
for n in ('ota','recover','stage'): print('---',n); print((o/f'{n}.log').read_text(errors='replace')[-1800:])
nor=o/'install/nor.bin'
if nor.is_file():
    data=nor.read_bytes(); app=(S/'target/app-wp2.bin').read_bytes(); say('installed app identical to ours:',app in data)
    r=subprocess.run([cli,'emu','run',*com,'--nor',str(nor),'--headless','--seconds','75','--output',str(o/'boot')],cwd=U,env=env,capture_output=True,text=True); say('boot exit',r.returncode,r.stderr[-400:])
    if (o/'boot/uart0.log').is_file(): shutil.copy(o/'boot/uart0.log',OUT/'uart_after_ota.log'); say('launcher reached:','launcher enter' in (o/'boot/uart0.log').read_text(errors='replace'))
