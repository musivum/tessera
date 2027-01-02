#!/usr/bin/env python3
"""The share of a query's samples inside the crate's iterator over batches,
ParquetRecordBatchReader::next, with all that it calls: base, end, and the
difference in per cent of the base's cycles. Arguments: two samples and
the query's end/base in cycles."""
import re, sys

def inside(path):
    text = open(path).read()
    text = text[text.index("Call graph:"):text.index("Total number in stack")]
    total = held = 0
    depth = None  # of the iterator's frame the walk is inside of
    for line in text.splitlines():
        m = re.match(r"^([\s+!:|]*)(\d+) (.+?)  \(in", line)
        if not m:
            continue
        here, count = len(m[1]), int(m[2])
        total = max(total, count)
        if depth is not None and here <= depth:
            depth = None
        if depth is None and "24ParquetRecordBatchReader" in m[3] and m[3].endswith("8Iterator4next"):
            depth, held = here, held + count
    return held, total

(b, tb), (e, te) = inside(sys.argv[1]), inside(sys.argv[2])
k = float(sys.argv[3])
print(f"inside the crate's iterator: {100*b/tb:.2f} {k*100*e/te:.2f} {k*100*e/te-100*b/tb:+.2f}, of {100*(k-1):+.1f} in all")
