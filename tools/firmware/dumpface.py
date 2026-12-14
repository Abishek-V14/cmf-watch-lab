"""Prints the structure of .wfc watch faces (needs fwkit from cmf-watch-utils/tooling). Usage: dumpface.py <face>..."""
import sys
from fwkit import wfdl
def show(n,d=1):
    kids=n.children and n.ref is None and n.tag not in wfdl.LEAF
    print('  '*d+hex(n.tag),n.name,'' if kids else bytes(n.value).hex(' ')[:170], ('ref %#x n=%d first=%d'%(n.ref.kind,len(n.ref.images),n.ref.images[0])) if n.ref else '')
    if kids:
        for c in n.children: show(c,d+1)
for f in sys.argv[1:]:
    b=open(f,'rb').read(); w=wfdl.parse(b)
    print('=====',f[-12:],w.name,len(b),[(r.w,r.h,r.cf) for r in w.resources][:60])
    for n in w.tree: show(n)
