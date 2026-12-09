import sys, collections
instr_file, ops_file = sys.argv[1], sys.argv[2]
sys.argv = [sys.argv[0], instr_file]
src = open(__file__.replace("readers.py", "classify_instrs.py")).read()
exec(src.split("K = {")[0])
ops = [tuple(map(int, l.split("\t"))) for l in open(ops_file)]
K = {i: k for i, _, k, _ in rows}
# replay with operand-table reads
writer = {}; nread = collections.Counter(); readers = collections.defaultdict(list)
for i, dest, kind, f in rows:
    refs = []
    for fld, cls in FIELDS.get(kind, {}).items():
        if fld in f: refs.append((cls, f[fld]))
    if kind in ("AddScalar", "AddVector"):
        cls = {"AddScalar": 1, "AddVector": 2}[kind]
        refs += [(c, x) for c, x in ops[f["start"]:f["start"] + f["len"]]]
    if kind == "AddScaled":
        n = f["n_real"] + f["n_complex"]
        pairs = ops[f["start"]:f["start"] + 2 * n]
        refs += [(1, pairs[2 * j + 1][1]) for j in range(n)]
    for r in refs:
        p = writer[r]; nread[p] += 1; readers[p].append(i)
    if kind in OUT: writer[(OUT[kind], dest)] = i
def srcs(i):
    k = K[i]; f = rows[i][3]
    return tuple(sorted(K[prod[(i, fl)]] for fl in FIELDS.get(k, {}) if (i, fl) in prod))
tab = collections.Counter()
for i, _, k, f in rows:
    if k in ("MulScalarC", "MulScalarR"):
        rk = collections.Counter(K[j] for j in readers[i])
        tab[(k, srcs(i), min(nread[i], 3), tuple(sorted(rk)))] += 1
for key, n in tab.most_common(14): print(f"{n:7d}", key)
def mtype(m):
    s = srcs(m)
    return "p.J" if any(x.startswith("PMom") for x in s) else "J.J"
c = collections.Counter(); share = collections.Counter()
for i, _, k, f in rows:
    if k == "MulScalarC" and srcs(i) == ("Metric", "Metric"):
        a, b = prod[(i, "a")], prod[(i, "b")]
        c[tuple(sorted((mtype(a), mtype(b))))] += 1
        for m in (a, b): share[nread[m]] += 1
print("product operand types:", c)
print("readers of Metric feeding products (hist):", sorted(share.items())[:10])
mr = collections.Counter(min(nread[i], 9) for i, _, k, f in rows if k == "Metric")
print("Metric reader-count hist:", sorted(mr.items()))
