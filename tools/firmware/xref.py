"""Finds where addresses are stored in app.bin. Usage: xref.py <app.bin> <address>..."""
import struct,sys
b=open(sys.argv[1],'rb').read();B=0x10000000
for a in sys.argv[2:]:
    v=int(a,16); n=struct.pack('<I',v); i=-1; r=[]
    while (i:=b.find(n,i+1))>=0: r.append(hex(B+i))
    # movw/movt pairs are not searched
    print(a,r[:12])
