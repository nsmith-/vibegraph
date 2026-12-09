"""Classify a vibegraph instruction dump (idx, dest, Debug) by operand producer kinds."""
import re, sys, collections
OUT = {}
for k in "RealConst".split(): OUT[k] = 0
for k in "ComplexConst ExternalScalar PropagateScalar AddScalar AddScaled MulScalarC MulScalarR Bilinear Pseudoscalar Metric EpsilonAmp".split(): OUT[k] = 1
for k in "ExternalVector PropagateVector AddVector ScaleVecC ScaleVecR GammaVout FfvVout MetricVout EpsilonVout PMom PMomOut SigmaVout".split(): OUT[k] = 2
for k in "ExternalFin PropagateFin AddFin ScaleFinC ScaleFinR GammaFin FfvFin ProjFin Gamma5Fin".split(): OUT[k] = 4
for k in "ExternalFout PropagateFout AddFout ScaleFoutC ScaleFoutR GammaFout FfvFout ProjFout Gamma5Fout".split(): OUT[k] = 5
FIELDS = {  # field -> arena class
 "MulScalarC": {"a": 1, "b": 1}, "MulScalarR": {"s": 1, "r": 0},
 "Metric": {"a": 2, "b": 2}, "MetricVout": {"v": 2},
 "ScaleVecC": {"v": 2, "scale": 1}, "ScaleVecR": {"v": 2, "scale": 0},
 "ScaleFinC": {"f": 4, "scale": 1}, "ScaleFinR": {"f": 4, "scale": 0},
 "ScaleFoutC": {"f": 5, "scale": 1}, "ScaleFoutR": {"f": 5, "scale": 0},
 "FfvFin": {"v": 2, "f": 4, "gl": 1, "gr": 1}, "FfvFout": {"v": 2, "f": 5, "gl": 1, "gr": 1},
 "FfvVout": {"bra": 5, "ket": 4, "gl": 1, "gr": 1}, "GammaVout": {"bra": 5, "ket": 4},
 "GammaFin": {"v": 2, "f": 4}, "GammaFout": {"v": 2, "f": 5}, "Bilinear": {"bra": 5, "ket": 4},
 "PropagateVector": {"input": 2}, "PropagateFin": {"input": 4}, "PropagateFout": {"input": 5}, "PropagateScalar": {"input": 1},
}
rows = []
for line in open(sys.argv[1]):
    i, dest, dbg = line.rstrip("\n").split("\t")
    kind = dbg.split()[0]
    fields = dict((k, int(v)) for k, v in re.findall(r"(\w+): (\d+)", dbg))
    rows.append((int(i), int(dest), kind, fields))
writer = {}; prod = {}; consumers = collections.defaultdict(list)
for i, dest, kind, f in rows:
    for fld, cls in FIELDS.get(kind, {}).items():
        if fld in f:
            p = writer[(cls, f[fld])]; prod[(i, fld)] = p; consumers[p].append(i)
    if kind in OUT: writer[(OUT[kind], dest)] = i
K = {i: k for i, _, k, _ in rows}
hist = collections.Counter(k for _, _, k, _ in rows)
print("total", len(rows)); print(hist.most_common(12))
def pk(i, fld): return K[prod[(i, fld)]]
for kind in ["MulScalarC", "MulScalarR", "Metric", "ScaleVecC", "ScaleVecR"]:
    c = collections.Counter()
    for i, _, k, f in rows:
        if k == kind:
            c[tuple(sorted(pk(i, fld) for fld in FIELDS[kind] if fld in f))] += 1
    print(f"\n{kind} operand producers:")
    for key, n in c.most_common(10): print(f"  {n:7d}  {key}")
# who consumes MulScalarC results
c = collections.Counter()
for i, _, k, f in rows:
    if k == "MulScalarC":
        for j in consumers.get(i, []) or [-1]: c[K.get(j, "ROOT/operand-table")] += 1
print("\nMulScalarC consumers:", c.most_common(8))
# distinct const operands of MulScalarC
cc = collections.Counter()
for i, _, k, f in rows:
    if k == "MulScalarC":
        for fld in ("a", "b"):
            if pk(i, fld) == "ComplexConst": cc[prod[(i, fld)]] += 1
print("MulScalarC const-operand uses:", sum(cc.values()), "distinct consts:", len(cc))
