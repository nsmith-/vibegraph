"""Pinned ME-throughput runs for every built variant of the given process keys.

C++ (madmatrix check_sa.exe perf): EvtsPerSec[MatrixElems] over 64x256-event
grids; Fortran (patched check_sa.f): SMATRIX ns/call over a 256-point pool.
Each variant: one calibration run, then REPS timed runs sized to ~TARGET s of
ME time; reports median ns/ME and the min-max spread. Appends JSON lines.
"""
import glob, json, math, os, re, statistics, subprocess, sys, time

ROOT = os.environ["MG7_BENCH_ROOT"]
CORE = os.environ.get("BENCH_CORE", "2")
REPS = int(os.environ.get("BENCH_REPS", "3"))
TARGET = float(os.environ.get("BENCH_TARGET", "0.6"))
SQRTS = "500"
ONLY = re.compile(os.environ.get("BENCH_ONLY", "."))
NEVT = 64 * 256

def run(cmd, cwd):
    out = subprocess.run(["taskset", "-c", CORE] + cmd, cwd=cwd, capture_output=True, text=True, timeout=1800)
    if out.returncode != 0:
        raise RuntimeError(f"{cmd} rc={out.returncode}: {out.stdout[-500:]} {out.stderr[-500:]}")
    return out.stdout

def cpp_once(exe, niter):
    out = run([exe, "perf", "--energy", SQRTS, "64", "256", str(niter)], os.path.dirname(exe))
    rate = float(re.search(r"EvtsPerSec\[MatrixElems\] \(3\) = \( *([0-9.eE+-]+)", out).group(1))
    mean = float(re.search(r"MeanMatrixElemValue\s+= \( *([0-9.eE+-]+)", out).group(1))
    return 1e9 / rate, mean

def f_once(pdir, ntry):
    out = run(["./check", SQRTS, str(ntry)], pdir)
    ns = float(re.search(r"FORTRAN_NS_PER_ME\s+([0-9.eE+-]+)", out).group(1))
    mean = float(re.search(r"FORTRAN_MEAN_ME\s+([0-9.eE+-]+)", out).group(1))
    return ns, mean

def bench(key, out):
    B = f"{ROOT}/build/{key}"
    jobs = []
    for exe in sorted(glob.glob(f"{B}/cpp_*.exe")):
        name = os.path.basename(exe)[4:-4]
        if not ONLY.search(name): continue
        exe = os.path.realpath(exe)
        ns0, _ = cpp_once(exe, 2)
        n = max(3, min(5000, math.ceil(TARGET / (ns0 * 1e-9 * NEVT))))
        jobs.append(("cpp", name, lambda exe=exe, n=n: cpp_once(exe, n), n * NEVT))
    for fdir in sorted(glob.glob(f"{B}/f*/")):
        name = os.path.basename(fdir.rstrip("/"))
        if not ONLY.search(name): continue
        pdir = glob.glob(f"{fdir}SubProcesses/P*/")[0]
        ns0, _ = f_once(pdir, 200)
        n = max(200, math.ceil(TARGET / (ns0 * 1e-9)))
        jobs.append(("fortran", name, lambda pdir=pdir, n=n: f_once(pdir, n), n))
    res = {j[1]: [] for j in jobs}
    for _ in range(REPS):  # interleaved: drift spreads over all variants
        for side, name, fn, n in jobs:
            res[name].append(fn())
    for side, name, fn, n in jobs:
        rec(out, key, side, name, [r[0] for r in res[name]], res[name][0][1], n)

def rec(out, key, side, name, ns, mean, n):
    r = {"key": key, "side": side, "variant": name, "ns_median": statistics.median(ns),
         "ns_min": min(ns), "ns_max": max(ns), "mean_me": mean, "calls": n, "t": time.time()}
    print(json.dumps(r), file=out, flush=True)
    print(f"{key:24s} {side:7s} {name:12s} {r['ns_median']:12.1f} ns  [{r['ns_min']:.1f},{r['ns_max']:.1f}]", flush=True)

if __name__ == "__main__":
    with open(f"{ROOT}/results.jsonl", "a") as out:
        for key in sys.argv[1:]:
            bench(key, out)
