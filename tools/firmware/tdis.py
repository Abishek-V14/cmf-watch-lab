"""Thumb disassembler with literals. Usage: tdis.py <app.bin> <address> <bytes> [base, default 10000000]"""
import sys,struct
from pathlib import Path
from capstone import *
b=Path(sys.argv[1]).read_bytes(); BASE=0x10000000 if len(sys.argv)<5 else int(sys.argv[4],16)
a=int(sys.argv[2],16); n=int(sys.argv[3])
md=Cs(CS_ARCH_ARM,CS_MODE_THUMB|CS_MODE_MCLASS)
for i in md.disasm(b[a-BASE:a-BASE+n],a):
    x=''
    if i.mnemonic.startswith('ldr') and '[pc' in i.op_str:
        o=int(i.op_str.split('#')[1].rstrip(']'),16) if '#' in i.op_str else 0; p=((i.address+4)&~3)+o
        x='=%#x'%struct.unpack_from('<I',b,p-BASE)[0]
    print(f'{i.address:#x} {i.mnemonic} {i.op_str} {x}')
