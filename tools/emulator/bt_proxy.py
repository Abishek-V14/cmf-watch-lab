"""Sits between the emulated watch and netsim's Bluetooth port and answers the radio maker's own command 0xfc8b.
The watch sends it about 465 s after start; netsim never answers, and the firmware then restarts itself 10 s later."""
import socket, threading
OWN = (0xfc8b,)
def size(b):
    """length of the H4 packet at the start of b, 0 if not all there yet"""
    need = {1: 4, 2: 5, 3: 4, 4: 3, 5: 5}.get(b[0]) if b else None
    if b and need is None: raise ValueError(f"packet type {b[0]}")
    if not b or len(b) < need: return 0
    n = need + {1: lambda: b[3], 2: lambda: b[3] | b[4] << 8, 3: lambda: b[3], 4: lambda: b[2], 5: lambda: (b[3] | b[4] << 8) & 0x3fff}[b[0]]()
    return n if len(b) >= n else 0
def start(port):
    """returns the port for the watch to connect to"""
    srv = socket.create_server(("127.0.0.1", 0)); lock = threading.Lock()
    def serve():
        while True:
            watch, _ = srv.accept(); radio = socket.create_connection(("127.0.0.1", port))
            for s in (watch, radio): s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            def pump(a, b, look):
                buf = b""
                try:
                    while d := a.recv(65536):
                        buf += d
                        while n := size(buf):
                            p, buf = buf[:n], buf[n:]; op = p[1] | p[2] << 8 if look and p[0] == 1 else 0
                            if op in OWN:
                                print(f"answered {op:#06x} {p[4:].hex()}", flush=True)
                                with lock: a.sendall(bytes([4, 0x0e, 4, 1, p[1], p[2], 0]))
                            elif look: b.sendall(p)
                            else:
                                with lock: b.sendall(p)
                except (OSError, ValueError) as e: print("bluetooth link:", e, flush=True)
                for s in (a, b):
                    try: s.close()
                    except OSError: pass
            threading.Thread(target=pump, args=(watch, radio, True), daemon=True).start()
            threading.Thread(target=pump, args=(radio, watch, False), daemon=True).start()
    threading.Thread(target=serve, daemon=True).start(); return srv.getsockname()[1]
