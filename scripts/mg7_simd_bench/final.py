import json, math, os
R = os.environ["MG7_BENCH_ROOT"] + "/"
def load(f):
    d={}
    for l in open(R+f):
        r=json.loads(l); d.setdefault(r['key'],{})[r['variant']]=r['ns_median']
    return d
r1,r2,ex=load("results_run1.jsonl"),load("results_main_run2.jsonl"),load("results.jsonl")
vg=json.load(open(R+"vg/vg_mean.json"))
order=[l.split("|")[0] for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "procs.txt"))]
mg={}
for k in order:
    mg[k]={v:math.sqrt(r1[k][v]*r2[k][v]) for v in r2[k]}
    for v in ex[k]:
        if v.startswith(("fhr","plain")): mg[k][v]=ex[k][v]
BAD={("uux_to_ccx_emmm_qcd0","fhrpaper"),("uux_to_ccx_emmm_qcd0","fhrhsw")}
def g(k,v):
    if (k,v) in BAD: return float('nan')
    return mg[k][v]
gm=lambda xs:math.exp(sum(math.log(x) for x in xs if x==x)/len([x for x in xs if x==x]))
out=[]
def table(title, cols, fn, fmt):
    out.append(f"\n### {title}\n")
    out.append("| process | "+" | ".join(c[0] for c in cols)+" |")
    out.append("|---|"+"--:|"*len(cols))
    vals={c[0]:[] for c in cols}
    for k in order:
        row=[]
        for name,f in cols:
            x=f(k); vals[name].append(x); row.append(fmt(x))
        out.append(f"| `{k}` | "+" | ".join(row)+" |")
    if fn: out.append("| **geomean** | "+" | ".join(fmt(gm(vals[c[0]])) for c in cols)+" |")
ns=lambda x: "—" if x!=x else (f"{x/1000:.1f} µs" if x>=10000 else f"{x:.0f}")
rt=lambda x: "—" if x!=x else f"{x:.2f}×"
table("ns per matrix element (helicity-summed |M|², f64 unless noted; one core)",[
 ("F `-O0`",lambda k:g(k,"fO0")),("F `-O`",lambda k:g(k,"fO1")),("F paper",lambda k:g(k,"fpaper")),
 ("F paper+recyc",lambda k:g(k,"fhrpaper")),("C++ scalar plain",lambda k:g(k,"plainscalar_d")),
 ("C++ scalar",lambda k:g(k,"scalar_d")),("C++ scalar+FMA",lambda k:g(k,"scalarfma_d")),
 ("C++ avx2",lambda k:g(k,"simd256_d")),("C++ 512z",lambda k:g(k,"simd512_d")),
 ("vg scalar v3",lambda k:vg[k]["v3_forward"]),("vg lanes4 v3",lambda k:vg[k]["v3_lanes4"]),("vg lanes8 v4",lambda k:vg[k]["v4_lanes8"])],False,ns)
table("SIMD over the same code's own scalar build",[
 ("MG avx2 / scalar",lambda k:g(k,"scalar_d")/g(k,"simd256_d")),
 ("MG avx2 / scalar+FMA",lambda k:g(k,"scalarfma_d")/g(k,"simd256_d")),
 ("MG 512y / scalar",lambda k:g(k,"scalar_d")/g(k,"avx512y_d")),
 ("MG 512z / scalar",lambda k:g(k,"scalar_d")/g(k,"simd512_d")),
 ("MG avx2 plain / scalar plain",lambda k:g(k,"plainscalar_d")/g(k,"plainsimd256_d")),
 ("vg lanes4 / scalar (v3)",lambda k:vg[k]["v3_forward"]/vg[k]["v3_lanes4"]),
 ("vg lanes8 / scalar (v4)",lambda k:vg[k]["v4_forward"]/vg[k]["v4_lanes8"]),
 ("vg lanes4 / scalar (x86-64)",lambda k:vg[k]["base_forward"]/vg[k]["base_lanes4"])],True,rt)
table("Paper-style: C++ SIMD over Fortran `-O3 -ffast-math -fbounds-check`, and where it comes from",[
 ("avx2 d / F",lambda k:g(k,"fpaper")/g(k,"simd256_d")),
 ("avx2 mixed / F",lambda k:g(k,"fpaper")/g(k,"simd256_m")),
 ("= F recycling",lambda k:g(k,"fpaper")/g(k,"fhrpaper")),
 ("× F→C++ (both recycled)",lambda k:g(k,"fhrpaper")/g(k,"scalar_d")),
 ("× FMA",lambda k:g(k,"scalar_d")/g(k,"scalarfma_d")),
 ("× lanes",lambda k:g(k,"scalarfma_d")/g(k,"simd256_d")),
 ("F: bounds-check cost",lambda k:g(k,"fpaper")/g(k,"fO3fm")),
 ("F: -march=haswell",lambda k:g(k,"fO3fm")/g(k,"fhsw")),
 ("F: -O3 over -O",lambda k:g(k,"fO1")/g(k,"fpaper"))],True,rt)
table("vibegraph against MG7 madmatrix at matched ISA (>1: vibegraph faster)",[
 ("scalar: MG scalar+FMA / vg v3",lambda k:g(k,"scalarfma_d")/vg[k]["v3_forward"]),
 ("4 lanes: MG avx2 / vg lanes4",lambda k:g(k,"simd256_d")/vg[k]["v3_lanes4"]),
 ("8 lanes: MG 512z / vg lanes8",lambda k:g(k,"simd512_d")/vg[k]["v4_lanes8"]),
 ("scalar, MG not recycled: MG plain / vg base",lambda k:g(k,"plainscalar_d")/vg[k]["base_forward"]),
 ("vg v3 scalar vs F paper",lambda k:g(k,"fpaper")/vg[k]["v3_forward"])],True,rt)
open(R+"final_tables.md","w").write("\n".join(out)+"\n")
print("\n".join(out))
out.clear()
table("Papers' setup (neither side recycled): C++ over Fortran `-O3 -ffast-math -fbounds-check`",[
 ("avx2 / F",lambda k:g(k,"fpaper")/g(k,"plainsimd256_d")),
 ("512z / F",lambda k:g(k,"fpaper")/g(k,"plainsimd512_d")),
 ("= F→C++ scalar",lambda k:g(k,"fpaper")/g(k,"plainscalar_d")),
 ("× avx2 lanes+FMA",lambda k:g(k,"plainscalar_d")/g(k,"plainsimd256_d")),
 ("C++ avx2 recycled / plain",lambda k:g(k,"plainsimd256_d")/g(k,"simd256_d")),
 ("C++ scalar recycled / plain",lambda k:g(k,"plainscalar_d")/g(k,"scalar_d"))],True,rt)
open(R+"final_tables.md","a").write("\n".join(out)+"\n")
print("\n".join(out))
