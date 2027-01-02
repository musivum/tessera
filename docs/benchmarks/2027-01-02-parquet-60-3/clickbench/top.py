"""Self time of two samples by function, as shares of all: base, end."""
import re,sys
from collections import Counter
def read(path):
    text=open(path).read()
    i=text.index("Sort by top of stack"); out=Counter()
    for line in text[i:].splitlines()[1:]:
        m=re.match(r"\s+(.+?)\s+\(in ([^)]+)\)\s+.*?(\d+)$",line) or re.match(r"\s+(.+?)\s{2,}(\d+)$",line)
        if not m:
            if out: break
            continue
        f=re.sub(r'Cs[0-9A-Za-z]+_(?=\d)','',m[1]); f=re.sub(r'B[0-9a-zA-Z]{1,3}_','',f); out[f]+=int(m[m.lastindex])
    return out
b,e=(read(p) for p in sys.argv[1:3]); k=float(sys.argv[3]) if len(sys.argv)>3 else 1.0
tb,te=sum(b.values()),sum(e.values()); print("samples",tb,te)
rows=sorted(set(b)|set(e),key=lambda f:-abs(e[f]/te*k-b[f]/tb))
for f in rows[:28]: print(f"{100*b[f]/tb:7.2f} {100*k*e[f]/te:7.2f} {100*(k*e[f]/te-b[f]/tb):+7.2f}  {f[:120]}")
