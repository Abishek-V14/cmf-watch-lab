"""Opens an app in a live emulator window until the window is closed (or 2 h). Usage: app_play.py <app name> [test]
WP2_NETSIMD must name netsimd.exe from the Android emulator. "test" runs the headless picture check of omnimatrix."""
import importlib.util, os, subprocess, sys, time
import bt_proxy  # without it the watch restarts after about 8 minutes
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
U, S = ROOT / "third_party/cmf-watch-utils", ROOT / "third_party/cmf-watch-sdk"
MSYS = os.environ.get("CMF_MSYS", "C:/msys64")
OUT = ROOT / "out"; OUT.mkdir(exist_ok=True)
APP = sys.argv[1]; TEST = 'test' in sys.argv[2:]; sys.argv = sys.argv[:1]
os.environ.setdefault('CMF_WATCH_UTILS', str(U)); os.environ.setdefault('WP2_MSYS2', MSYS)
if not TEST: os.environ['WP2_GUI'] = '1'
spec=importlib.util.spec_from_file_location('demo',S/'scripts/emu-demo-windows.py'); d=importlib.util.module_from_spec(spec); spec.loader.exec_module(d)
h=d.harness; nor=h.patched_paired_nor(); port=h.free_port()
net=subprocess.Popen([str(d.NETSIMD),'--instance','77','--hci-port',str(port),'--no-cli-ui','--no-web-ui'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
try:
    time.sleep(3); assert net.poll() is None
    emu=h.Emu('play2',nor=nor,hci_port=bt_proxy.start(port),seconds=7200); emu.__enter__()
    emu.wait_uart('launcher enter',240); emu.keep_awake(); print('booted',flush=True)
    for p in ('loader',APP):
        for k in range(4):
            if emu.vm.poll() is not None: raise SystemExit('WINDOW CLOSED during install')
            try: print(h.cli_out(['install',S/'target'/f'{p}.wp2app','--hci-port',port]).strip(),flush=True); break
            except Exception as x: print('retry',p,x,flush=True); time.sleep(4)
    h.ready(emu); d.open_app_retry(emu,0); emu.keep_awake(); emu.sleep(1)
    d.ppm_to_png(emu.run/'frame.ppm',OUT/f'{APP}.png'); print('READY slot',emu.peek(h.STUB_RAM+6,1)[0],flush=True)
    if TEST:
        shots=OUT/'shots'; shots.mkdir(exist_ok=True)
        def shot(n): d.ppm_to_png(emu.run/'frame.ppm',shots/f'{n}.png')
        slot=lambda: emu.peek(h.STUB_RAM+6,1)[0]
        def code(s):
            for c in s: emu.send('r -80' if c=='R' else 'r 80',pause=.35)
        def tap(p=1): emu.send('t 1 233 233','t 0 233 233',pause=p)
        def sw(a,b,p=.7):
            for k in range(6): emu.send(f't 1 {a+(b-a)*k//5} 233',pause=.03)
            emu.send(f't 0 {b} 233',pause=p)
        shot('0_start'); tap(); shot('1_select'); emu.send('r -80',pause=.6); emu.send('r -80',pause=.6); shot('2_two_on'); tap(2); shot('3_use')
        tap(.5); shot('4_red'); emu.sleep(5); shot('5_recharge'); emu.send('t 1 233 233','t 0 233 233',pause=.12); tap(1.2); shot('6_double')
        for c in 'RRLRRLRL': sw(100,360) if c=='R' else sw(360,100)
        emu.sleep(3); tap(1.5); emu.send('r -80',pause=1); emu.send('r -80',pause=1); shot('7_hologram'); emu.sleep(20)
        code('LRLRLLRR'); emu.sleep(1); shot('8_master'); emu.send('t 1 233 361','t 0 233 361',pause=1); shot('9_colour_on')
        emu.send('c 1','c 0',pause=1.5); print('slot after back',slot(),flush=True); tap(1.5); shot('10_colour_hologram'); emu.sleep(20)
        code('RRLLRRLL'); emu.sleep(3); emu.send('t 1 233 233',pause=1); emu.send('t 0 233 233',pause=1.5); shot('11_colour_wheel'); emu.sleep(20)
        emu.send('c 1','c 0',pause=2); print('slot after exit',slot(),flush=True); d.open_app_retry(emu,0); emu.sleep(1)
        code('LRLRLLRR'); emu.sleep(1); shot('12_remembered'); emu.send('t 1 233 361','t 0 233 361',pause=1)
        emu.send('t 1 233 233',pause=1); emu.send('t 0 233 233',pause=1.5); shot('13_wheel'); emu.sleep(20)
        code('LLRLLRLR'); emu.sleep(3); shot('14_prototype'); emu.keep_awake(); print('READY slot',slot(),flush=True)
        emu.vm.terminate()
    emu.vm.wait()
finally:
    net.terminate(); print('closed',flush=True)
